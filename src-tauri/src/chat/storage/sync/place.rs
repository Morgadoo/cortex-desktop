//! The data folder and the shared one, as sync reaches them: held open, each file from there and
//! never through a link (`support/folder.rs`).

use std::io::{self, Read as _, Write as _};
use std::path::Path;

use super::{sha256, MAX_FILE};
use crate::support::folder::Folder;

pub(super) struct Place(Folder);

impl Place {
    /// `dir` itself may be reached by a link: the person chose it.
    pub(super) fn open(dir: &Path) -> io::Result<Self> {
        Ok(Self(Folder::open(&dir.canonicalize()?)?))
    }

    pub(super) fn folder(&self) -> &Folder {
        &self.0
    }

    /// What the file at `path` holds.
    pub(super) fn read(&self, path: &str) -> io::Result<Vec<u8>> {
        let held = self.0.hold(Path::new(path))?;
        if !held.is_file() {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let mut bytes = Vec::new();
        held.read()?.read_to_end(&mut bytes)?;
        Ok(bytes)
    }

    /// Fails unless the file at `path` still holds what has the hash `expected`, or is still not
    /// there with `None`.
    pub(super) fn check(&self, path: &str, expected: Option<&str>) -> io::Result<()> {
        let changed = || io::Error::other("The local file changed during sync.");
        match (self.0.hold(Path::new(path)), expected) {
            (Err(e), None) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            (Err(e), _) => Err(e),
            (Ok(held), Some(hash))
                if held.metadata()?.len() <= MAX_FILE && sha256(&self.read(path)?) == hash =>
            {
                Ok(())
            }
            _ => Err(changed()),
        }
    }

    /// Puts `bytes` at `path` in one step, in place of what is there.
    pub(super) fn replace(&self, path: &str, bytes: &[u8]) -> io::Result<()> {
        let path = Path::new(path);
        let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
            return Err(io::ErrorKind::InvalidInput.into());
        };
        let parent = self.0.make_folders(parent)?;
        let tmp = format!(".sync-{:016x}.tmp", rand::random::<u64>());
        let mut file = parent.make_file(tmp.as_ref())?;
        let written = (|| {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt as _;
                file.set_permissions(std::fs::Permissions::from_mode(0o600))?;
            }
            file.write_all(bytes)
        })();
        drop(file);
        written
            .and_then(|()| parent.give_over(tmp.as_ref(), &parent, name))
            .inspect_err(|_| {
                let _ = parent.remove(tmp.as_ref());
            })
    }

    /// Removes the file at `path`.
    pub(super) fn remove(&self, path: &str) -> io::Result<()> {
        let path = Path::new(path);
        let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
            return Err(io::ErrorKind::InvalidInput.into());
        };
        self.0.hold(parent)?.remove(name)
    }
}

/// `path`, from the folder, as the items name it.
pub(super) fn named(path: &Path) -> String {
    let parts: Vec<_> = path
        .components()
        .map(|part| part.as_os_str().to_string_lossy())
        .collect();
    parts.join("/")
}
