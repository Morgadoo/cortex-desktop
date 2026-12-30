//! The contents a restore point keeps: each piece of a file once, named by a key of this
//! profile's, and sealed when the data on this computer is encrypted.
//!
//! The key is random, made with the first copy and kept beside the copies like any other file of
//! Cortex's data. So a name says nothing about what a file holds to someone who cannot read the
//! key, and turning encryption on or off changes no name.

use std::collections::HashSet;
use std::io::{self, Read, Write as _};
use std::path::{Path, PathBuf};

use hmac::{Hmac, Mac as _};
use serde::{Deserialize, Serialize};
use sha2::Sha256;

use super::moments::moment;
use crate::chat::at_rest;

/// A file is kept in pieces of this size, because sealing one needs a few times its size in memory.
const PIECE: usize = 4 * 1024 * 1024;

/// Why a file could not be kept.
#[derive(Debug, thiserror::Error)]
pub(super) enum NotKept {
    #[error("it changed while it was being read")]
    Changing,
    #[error("it could not be read: {0}")]
    Unreadable(io::Error),
    #[error("its copy could not be written: {0}")]
    NotWritten(io::Error),
}

/// What a kept file holds: its size and the names of its pieces, in order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Contents {
    pub size: u64,
    pub pieces: Vec<String>,
}

/// Names copies and folders by a key, so that a name tells nothing.
#[derive(Clone)]
pub(super) struct Names(Vec<u8>);

impl Names {
    /// With the key in `file`, which is made when there is none.
    pub(super) fn open(file: &Path) -> io::Result<Self> {
        match at_rest::read(file) {
            Ok(key) => Ok(Self(key)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                let mut key = [0u8; 32];
                rand::fill(&mut key);
                // The first one written stays, whoever writes it.
                publish(file, &key, Existing::Stays)?;
                at_rest::read(file).map(Self)
            }
            Err(e) => Err(e),
        }
    }

    pub(super) fn name(&self, of: &[u8]) -> io::Result<String> {
        let mut mac = Hmac::<Sha256>::new_from_slice(&self.0).map_err(io::Error::other)?;
        mac.update(of);
        let mac = mac.finalize().into_bytes();
        Ok(mac.iter().take(16).map(|b| format!("{b:02x}")).collect())
    }
}

/// The copies of one folder.
pub(super) struct Objects {
    dir: PathBuf,
    names: Names,
}

impl Objects {
    pub(super) fn new(dir: PathBuf, names: Names) -> Self {
        Self { dir, names }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir
            .join(name.get(..2).unwrap_or_default())
            .join(name.get(2..).unwrap_or_default())
    }

    /// Keeps what `from` gives.
    pub(super) fn keep(&self, from: impl Read) -> Result<Contents, NotKept> {
        self.each_piece(from, |name, piece| {
            publish(&self.path(name), piece, Existing::IsTheSame)
        })
    }

    /// What `from` gives, as [`Self::keep`] would say it, and nothing is kept.
    pub(super) fn read(&self, from: impl Read) -> Result<Contents, NotKept> {
        self.each_piece(from, |_, _| Ok(()))
    }

    fn each_piece(
        &self,
        mut from: impl Read,
        each: impl Fn(&str, &[u8]) -> io::Result<()>,
    ) -> Result<Contents, NotKept> {
        let mut contents = Contents {
            size: 0,
            pieces: Vec::new(),
        };
        let mut piece = Vec::new();
        loop {
            piece.clear();
            from.by_ref()
                .take(PIECE as u64)
                .read_to_end(&mut piece)
                .map_err(NotKept::Unreadable)?;
            if piece.is_empty() {
                return Ok(contents);
            }
            let name = self.names.name(&piece).map_err(NotKept::NotWritten)?;
            each(&name, &piece).map_err(NotKept::NotWritten)?;
            contents.size += piece.len() as u64;
            contents.pieces.push(name);
        }
    }

    /// Whether every piece of `contents` is there in its full length. What it holds is checked when
    /// it is read.
    pub(super) fn has(&self, contents: &Contents) -> bool {
        let mut left = contents.size;
        let whole = contents.pieces.iter().all(|name| {
            let size = left.min(PIECE as u64);
            left -= size;
            let there = std::fs::metadata(self.path(name)).map(|meta| meta.len());
            there.is_ok_and(|there| there == size || there == size + at_rest::SEALING as u64)
        });
        whole && left == 0
    }

    /// Removes the copies that `used` has not, and files a crash left unfinished.
    pub(super) fn remove_unused(&self, used: &HashSet<&str>) -> io::Result<()> {
        let shelves = match std::fs::read_dir(&self.dir) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
            other => other?,
        };
        for shelf in shelves {
            let shelf = shelf?;
            for copy in std::fs::read_dir(shelf.path())? {
                let copy = copy?;
                let name = [shelf.file_name(), copy.file_name()].map(|n| n.into_string());
                let used = matches!(&name, [Ok(shelf), Ok(rest)]
                    if used.contains(format!("{shelf}{rest}").as_str()));
                if !used {
                    std::fs::remove_file(copy.path())?;
                }
            }
        }
        Ok(())
    }

    /// Writes `contents` to `to`, each piece checked against its name.
    pub(super) fn write(&self, contents: &Contents, to: &mut impl io::Write) -> io::Result<()> {
        for name in &contents.pieces {
            let piece = at_rest::read(self.path(name))?;
            if self.names.name(&piece)? != *name {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "a copy in a restore point is damaged",
                ));
            }
            to.write_all(&piece)?;
        }
        Ok(())
    }
}

/// Makes `dir`, and the folders to it, for the person's account only.
pub(super) fn make_private(dir: &Path) -> io::Result<()> {
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt as _;
        builder.mode(0o700);
    }
    builder.create(dir)
}

/// What [`publish`] does with a file that is there.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Existing {
    Replaced,
    Stays,
    /// It holds the same, unless a crash of the computer cut it short.
    IsTheSame,
}

/// Writes `bytes` as the file at `path`, whole or not at all, sealed as the profile says.
pub(super) fn publish(path: &Path, bytes: &[u8], existing: Existing) -> io::Result<()> {
    at_rest::with_stored_bytes(path, bytes, |stored| {
        let there = |path: &Path| match (existing, std::fs::metadata(path)) {
            (Existing::Replaced, _) | (_, Err(_)) => false,
            (Existing::Stays, Ok(_)) => true,
            (Existing::IsTheSame, Ok(meta)) => meta.len() == stored.len() as u64,
        };
        if there(path) {
            return Ok(());
        }
        let folder = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
        let unfinished = folder.join(format!(".{:016x}.tmp", rand::random::<u64>()));
        let mut options = std::fs::File::options();
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt as _;
            options.mode(0o600);
        }
        options.write(true).create_new(true);
        let mut file = match options.open(&unfinished) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                make_private(folder)?;
                options.open(&unfinished)?
            }
            other => other?,
        };
        let written = file.write_all(stored).and_then(|()| {
            moment();
            std::fs::rename(&unfinished, path)
        });
        moment();
        written.inspect_err(|_| {
            let _ = std::fs::remove_file(&unfinished);
        })
    })
}
