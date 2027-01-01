//! The store's files, kept by checksum (design D5 of `trusted-packages`), under one folder that
//! the caller names and that no isolated command ever sees.
//!
//! ```text
//! <root>/files/sha256/<hash>   a file as published, mode 0444; its time is when it was last used
//! <root>/first/<hash of what it is>.json   the SHA-256 it had the first time
//! <root>/incoming/             files on their way in; one left by a crash goes after a day
//! <root>/meta/                 what registries answered ([`meta`])
//! ```
//!
//! A file is hashed each time it is served, from the opening that is then read. Several processes
//! may use the store at once: everything gets its name by a rename, whole.

use std::fs::{self, File};
use std::io::{self, Read as _, Seek as _, Write as _};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};

use chrono::{DateTime, TimeDelta, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use tempfile::NamedTempFile;

use crate::checksum::{hex, Checksum, Hashing};
use crate::name::Ecosystem;
use crate::request::AskedFile;

mod meta;

/// The largest file taken in. The largest packages of PyPI come close to it.
pub const LARGEST: u64 = 2 << 30;
/// A file on its way in for longer than this was left by a crash.
const ABANDONED: TimeDelta = TimeDelta::days(1);

/// Which published file it is. The same one always has the same bytes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileKey {
    ecosystem: Ecosystem,
    /// In its registry's one form.
    name: String,
    file: String,
}

impl FileKey {
    pub fn of(asked: &AskedFile) -> Self {
        let normal = asked.ecosystem.normal(&asked.name);
        let end = if asked.only_metadata { ".metadata" } else { "" };
        Self {
            ecosystem: asked.ecosystem,
            name: normal.unwrap_or_else(|| asked.name.clone()),
            file: format!("{}{end}", asked.file),
        }
    }

    /// A name for the file that says what was first seen: whatever is in the key, 64 digits.
    fn hashed(&self) -> String {
        let whole = serde_json::json!([self.ecosystem, self.name, self.file]);
        hex(&Sha256::digest(whole.to_string()))
    }
}

/// What was seen of a file the first time.
#[derive(Serialize, Deserialize)]
struct First {
    key: FileKey,
    sha256: String,
}

/// What the store has of a file.
#[derive(Debug)]
pub enum Kept {
    /// Open at its start, checked a moment ago.
    Whole {
        file: File,
        size: u64,
    },
    NotHere,
    /// It was changed on disk. The same one fetched again takes its place; it is not removed
    /// here, where another process may have just put the good one.
    Damaged,
    /// It is as it was the first time, and the registry announces other bytes now.
    NotAsAnnounced,
}

/// Why a file was not kept. Nothing of it stays.
#[derive(Debug, thiserror::Error)]
pub enum NotKept {
    #[error("the file is not the one the registry announced")]
    NotAsAnnounced,
    #[error("the file is not the one this version had the first time")]
    ChangedSinceFirst,
    #[error("the file is larger than is taken in")]
    TooLarge,
    #[error("the store is full")]
    Full,
    /// The disk is full, for example.
    #[error(transparent)]
    Disk(#[from] io::Error),
}

pub struct Files {
    root: PathBuf,
    /// Bytes that the registries' answers may take; the oldest go first.
    most_answers: u64,
    /// Bytes that the packages may take, those on their way in among them.
    pub most: u64,
    /// What they take, counted once and then as this process adds to it.
    used: OnceLock<Arc<AtomicU64>>,
}

impl Files {
    /// The store in `root`, which is made when the first file comes.
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            most_answers: 1 << 30,
            most: 4 << 30,
            used: OnceLock::new(),
        }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Takes in a file as its bytes come: `checksum` is what the registry announced for it.
    pub fn receive(
        &self,
        key: FileKey,
        checksum: Checksum,
        now: DateTime<Utc>,
    ) -> Result<Incoming, NotKept> {
        let folder = self.folder(&["incoming"])?;
        let files = self.folder(&["files", "sha256"])?;
        forget_abandoned(&folder, now);
        let used = self.used.get_or_init(|| {
            let all = [&folder, &files].map(|folder| fs::read_dir(folder).ok());
            let all = all.into_iter().flatten().flatten().flatten();
            let sizes = all.filter_map(|entry| Some(entry.metadata().ok()?.len()));
            Arc::new(AtomicU64::new(sizes.sum()))
        });
        if used.load(Ordering::Relaxed) >= self.most {
            return Err(NotKept::Full);
        }
        Ok(Incoming {
            file: NamedTempFile::new_in(&folder)?,
            hashing: Hashing::new(checksum),
            place: Place(used.clone(), 0),
            most: self.most,
            files,
            first: self.folder(&["first"])?.join(key.hashed() + ".json"),
            key,
            now,
        })
    }

    /// The file, when it is here and still what it was; `checksum` is what the registry announces
    /// for it now. Its last use becomes `now`. It ends early when nobody waits for it any more.
    pub fn open(
        &self,
        key: &FileKey,
        checksum: &Checksum,
        now: DateTime<Utc>,
        is_left: &AtomicBool,
    ) -> io::Result<Kept> {
        let first = self.folder(&["first"])?.join(key.hashed() + ".json");
        let Some(first) = read_first(&first, key)? else {
            return Ok(Kept::NotHere);
        };
        let path = self.folder(&["files", "sha256"])?.join(&first.sha256);
        match fs::symlink_metadata(&path) {
            Ok(found) if found.is_file() => {}
            // A link, or anything else that is no file of the store.
            Ok(_) => return Ok(Kept::Damaged),
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Kept::NotHere),
            Err(e) => return Err(e),
        }
        let mut file = File::open(&path)?;
        let mut hashing = Hashing::new(checksum.clone());
        let mut size = 0;
        let mut block = vec![0; 1 << 18];
        loop {
            if is_left.load(Ordering::Relaxed) {
                return Err(io::Error::other("nobody waits for it"));
            }
            match file.read(&mut block) {
                Ok(0) => break,
                Ok(read) => {
                    hashing.update(&block[..read]);
                    size += read as u64;
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Err(e),
            }
        }
        let hashed = hashing.finish();
        if hashed.own != first.sha256 {
            return Ok(Kept::Damaged);
        }
        if !hashed.is_announced {
            return Ok(Kept::NotAsAnnounced);
        }
        file.rewind()?;
        // Only what goes first when space is short depends on it.
        let _ = file.set_modified(now.into());
        Ok(Kept::Whole { file, size })
    }

    /// Whether a file was kept under `key` and is there. What it holds is checked when it is opened.
    pub fn has(&self, key: &FileKey) -> bool {
        let folder = |parts: &[&str]| self.folder(parts).ok();
        let first = folder(&["first"]).map(|first| first.join(key.hashed() + ".json"));
        let first = first.and_then(|first| read_first(&first, key).ok().flatten());
        let file = first.and_then(|first| Some(folder(&["files", "sha256"])?.join(first.sha256)));
        file.is_some_and(|file| fs::symlink_metadata(file).is_ok_and(|found| found.is_file()))
    }

    /// The folder at `parts` under the root, made where it is missing and only for this person: it
    /// says what they use. A link in its place is refused, as it would lead the store elsewhere.
    fn folder(&self, parts: &[&str]) -> io::Result<PathBuf> {
        let mut at = self.root.clone();
        make_folder(&at, true)?;
        for part in parts {
            at.push(part);
            make_folder(&at, false)?;
        }
        Ok(at)
    }
}

/// A file on its way in. Dropped before [`keep`](Self::keep), it leaves nothing.
pub struct Incoming {
    file: NamedTempFile,
    hashing: Hashing,
    place: Place,
    most: u64,
    files: PathBuf,
    first: PathBuf,
    key: FileKey,
    now: DateTime<Utc>,
}

/// What a file on its way in takes of the store's space, given back unless the file is kept.
struct Place(Arc<AtomicU64>, u64);

impl Drop for Place {
    fn drop(&mut self) {
        self.0.fetch_sub(self.1, Ordering::Relaxed);
    }
}

impl Incoming {
    pub fn write(&mut self, bytes: &[u8]) -> Result<(), NotKept> {
        let size = bytes.len() as u64;
        self.place.1 += size;
        let used = self.place.0.fetch_add(size, Ordering::Relaxed) + size;
        if self.place.1 > LARGEST {
            return Err(NotKept::TooLarge);
        }
        if used > self.most {
            return Err(NotKept::Full);
        }
        self.hashing.update(bytes);
        Ok(self.file.write_all(bytes)?)
    }

    /// Keeps the file, now that all of it came, when it is the one announced and the one this
    /// version had the first time.
    pub fn keep(mut self) -> Result<(), NotKept> {
        let hashed = self.hashing.finish();
        if !hashed.is_announced {
            return Err(NotKept::NotAsAnnounced);
        }
        if first_seen(&self.first, self.key, &hashed.own)? != hashed.own {
            return Err(NotKept::ChangedSinceFirst);
        }
        let file = self.file.as_file();
        file.set_modified(self.now.into())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            file.set_permissions(fs::Permissions::from_mode(0o444))?;
        }
        // In place of one that is damaged, of a link, or of the same from another process.
        let path = self.files.join(&hashed.own);
        let is_new = fs::symlink_metadata(&path).is_err();
        self.file.persist(path).map_err(|e| e.error)?;
        if is_new {
            self.place.1 = 0;
        }
        Ok(())
    }
}

fn make_folder(path: &Path, with_parents: bool) -> io::Result<()> {
    let mut maker = fs::DirBuilder::new();
    maker.recursive(with_parents);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt as _;
        maker.mode(0o700);
    }
    match maker.create(path) {
        Err(e) if e.kind() != io::ErrorKind::AlreadyExists => return Err(e),
        _ => {}
    }
    let found = fs::symlink_metadata(path)?;
    if !found.is_dir() {
        return Err(io::Error::other(
            "something else is in the place of a folder of the store",
        ));
    }
    // One that others can read says what this person uses. Another's cannot be corrected.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        if found.permissions().mode() & 0o077 != 0 {
            fs::set_permissions(path, fs::Permissions::from_mode(0o700))?;
        }
    }
    Ok(())
}

/// The SHA-256 the file `key` had the first time, which is `own` when this is it.
fn first_seen(path: &Path, key: FileKey, own: &str) -> io::Result<String> {
    if let Some(first) = read_first(path, &key)? {
        return Ok(first.sha256);
    }
    let first = First {
        key,
        sha256: own.to_owned(),
    };
    let folder = path.parent().unwrap_or(path);
    let mut file = NamedTempFile::new_in(folder)?;
    file.write_all(&serde_json::to_vec(&first)?)?;
    // Unlike a package, it cannot be fetched again.
    file.as_file().sync_all()?;
    match file.persist_noclobber(path) {
        Ok(_) => {
            // Else its name may be gone after a power cut.
            #[cfg(unix)]
            File::open(folder)?.sync_all()?;
            Ok(first.sha256)
        }
        // Another process was first, or what is there cannot be read.
        Err(e) if e.error.kind() == io::ErrorKind::AlreadyExists => {
            if let Some(other) = read_first(path, &first.key)? {
                return Ok(other.sha256);
            }
            e.file.persist(path).map_err(|e| e.error)?;
            Ok(first.sha256)
        }
        Err(e) => Err(e.error),
    }
}

/// What was first seen of `key`. One that is damaged counts as none: whoever can damage it can
/// also delete it, and refusing the package for ever would help nobody.
fn read_first(path: &Path, key: &FileKey) -> io::Result<Option<First>> {
    match fs::symlink_metadata(path) {
        Ok(found) if found.is_file() => {}
        Ok(_) => return Ok(None),
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    }
    let first: Option<First> = serde_json::from_slice(&fs::read(path)?).ok();
    Ok(first.filter(|first| first.key == *key && Checksum::sha256(&first.sha256).is_some()))
}

/// Removes what a crash left on its way in. A file that is still coming has a recent time.
fn forget_abandoned(folder: &Path, now: DateTime<Utc>) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let modified = entry.metadata().and_then(|found| found.modified());
        if modified.is_ok_and(|time| now - DateTime::<Utc>::from(time) > ABANDONED) {
            let _ = fs::remove_file(entry.path());
        }
    }
}

#[cfg(test)]
mod tests;
