//! A folder the app works in for the assistant, and the files in it, each held open from the
//! moment it is looked at: the file that was checked is the one that is read or written, also
//! while other programs change the folder.
//!
//! [`held`] is the one place where a path under such a folder becomes a file, and the one that
//! depends on the system. Everything else is the standard library on what it returns.

use std::ffi::OsStr;
use std::fs::{File, FileType, Metadata, OpenOptions};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

use crate::tools::allowed_folder::{AllowedFolder, Refused};

/// A folder, open.
pub(crate) struct Folder {
    real: PathBuf,
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    held: Held,
}

/// A file or a folder, held: on Linux whatever happens to its name, elsewhere by its path.
pub(crate) struct Held {
    /// Where the standard library reaches it: `/proc/self/fd/N`, which is the held file itself,
    /// or its path.
    at: PathBuf,
    #[cfg(target_os = "linux")]
    open: Option<std::os::fd::OwnedFd>,
}

/// Something found by [`Folder::walk`].
pub(crate) struct Entry {
    /// From the folder; empty for the folder itself.
    pub relative: PathBuf,
    /// Its own kind: a link is a link, whatever it leads to.
    pub kind: FileType,
    /// Folders below where the walk started.
    pub depth: usize,
}

/// A link on the way to a file, where the path that was checked had none.
#[derive(Debug, thiserror::Error)]
#[error("a link is on the way")]
struct LinkOnTheWay;

/// Whether opening failed because a link is on the way.
pub(crate) fn is_link(error: &io::Error) -> bool {
    error
        .get_ref()
        .is_some_and(|inner| inner.is::<LinkOnTheWay>())
}

impl Folder {
    /// Opens the folder at `real`, a canonical path. Fails when a link is on the way to it.
    pub fn open(real: &Path) -> io::Result<Self> {
        let held = match held(None, real, true) {
            // An allowed "folder" can be a single file.
            Err(e) if e.kind() == io::ErrorKind::NotADirectory => held(None, real, false)?,
            other => other?,
        };
        Ok(Self {
            real: real.to_path_buf(),
            held,
        })
    }

    /// Opens the folder a person allowed, when it is still there and still that one.
    pub fn allowed(folder: &AllowedFolder) -> Result<Self, Refused> {
        folder.check()?;
        let open = Self::open(&folder.path).map_err(|e| match is_link(&e) {
            true => Refused::Replaced,
            false => Refused::Missing,
        })?;
        let meta = open.held.metadata().map_err(|_| Refused::Missing)?;
        folder.is_it(&meta)?;
        Ok(open)
    }

    /// Its path, to name it.
    pub fn path(&self) -> &Path {
        &self.real
    }

    /// The path of `relative`, to name it; never to open it.
    pub fn path_of(&self, relative: &Path) -> PathBuf {
        if relative.as_os_str().is_empty() {
            self.real.clone()
        } else {
            self.real.join(relative)
        }
    }

    /// Holds the file or folder at `relative`, reached without a link on the way.
    pub fn hold(&self, relative: &Path) -> io::Result<Held> {
        self.under(relative, false)
    }

    fn under(&self, relative: &Path, folder: bool) -> io::Result<Held> {
        #[cfg(test)]
        testing::opening(&self.path_of(relative));
        held(Some(self), relative, folder)
    }

    /// Whether `relative` is still the file `held` holds, and not another put in its place.
    pub fn still_has(&self, relative: &Path, held: &Held) -> bool {
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt as _;
            let id = |held: &Held| held.metadata().ok().map(|m| (m.dev(), m.ino()));
            let now = self.hold(relative).ok().and_then(|now| id(&now));
            now.is_some() && now == id(held)
        }
        #[cfg(not(unix))]
        {
            let _ = held;
            self.hold(relative).is_ok()
        }
    }

    /// The folder at `relative`, made where it is missing: one level at a time, each in the one
    /// before it.
    pub fn make_folders(&self, relative: &Path) -> io::Result<Held> {
        let mut at = PathBuf::new();
        let mut folder = self.under(&at, true)?;
        for part in relative.components() {
            at.push(part);
            folder = match self.under(&at, true) {
                Err(e) if e.kind() == io::ErrorKind::NotFound => {
                    match std::fs::create_dir(folder.at.join(part)) {
                        Err(e) if e.kind() != io::ErrorKind::AlreadyExists => return Err(e),
                        _ => self.under(&at, true)?,
                    }
                }
                other => other?,
            };
        }
        Ok(folder)
    }

    /// Removes the file at `relative`, and the folders it leaves empty up to this one. A file
    /// that is not there is no failure.
    pub fn remove_file(&self, relative: &Path) -> io::Result<()> {
        let missing = |e: &io::Error| {
            matches!(
                e.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
            )
        };
        let (Some(name), Some(mut parent)) = (relative.file_name(), relative.parent()) else {
            return Err(io::ErrorKind::InvalidInput.into());
        };
        match self
            .under(parent, true)
            .and_then(|folder| std::fs::remove_file(folder.at.join(name)))
        {
            Err(e) if !missing(&e) => return Err(e),
            _ => {}
        }
        while let (Some(name), Some(above)) = (parent.file_name(), parent.parent()) {
            let removed = self
                .under(above, true)
                .and_then(|folder| std::fs::remove_dir(folder.at.join(name)));
            if removed.is_err() {
                break;
            }
            parent = above;
        }
        Ok(())
    }

    /// Everything under `start`, itself first and a folder before what is in it. Links are
    /// listed, never followed. What `keep` refuses is left out, with all that is in it; what
    /// cannot be read is passed over.
    pub fn walk<K: FnMut(&Entry) -> bool>(&self, start: &Path, keep: K) -> Walk<'_, K> {
        let first = self.hold(start).and_then(|held| held.metadata());
        Walk {
            folder: self,
            keep,
            waiting: first
                .map(|meta| Entry {
                    relative: start.to_path_buf(),
                    kind: meta.file_type(),
                    depth: 0,
                })
                .into_iter()
                .collect(),
        }
    }

    /// What is in the folder at `relative`, not what is further down, and at most `most` of it:
    /// a folder can hold more than there is time to read. A link is listed, never followed.
    pub fn list(&self, relative: &Path, most: usize) -> io::Result<Vec<Entry>> {
        self.entries(relative, relative.components().count(), most)
    }

    /// What is in the folder at `of`, `depth` folders below where the walk started.
    fn entries(&self, of: &Path, depth: usize, most: usize) -> io::Result<Vec<Entry>> {
        Ok(std::fs::read_dir(self.under(of, true)?.at)?
            .filter_map(Result::ok)
            .filter_map(|entry| {
                Some(Entry {
                    relative: of.join(entry.file_name()),
                    kind: entry.file_type().ok()?,
                    depth: depth + 1,
                })
            })
            .take(most)
            .collect())
    }
}

/// See [`Folder::walk`].
pub(crate) struct Walk<'a, K> {
    folder: &'a Folder,
    keep: K,
    /// Found and not yet given, the next one last.
    waiting: Vec<Entry>,
}

impl<K: FnMut(&Entry) -> bool> Iterator for Walk<'_, K> {
    type Item = Entry;

    fn next(&mut self) -> Option<Entry> {
        let entry = loop {
            let entry = self.waiting.pop()?;
            if (self.keep)(&entry) {
                break entry;
            }
        };
        if entry.kind.is_dir() {
            let inside = self
                .folder
                .entries(&entry.relative, entry.depth, usize::MAX)
                .unwrap_or_default();
            self.waiting.extend(inside.into_iter().rev());
        }
        Some(entry)
    }
}

impl Held {
    /// Of the file itself.
    pub fn metadata(&self) -> io::Result<Metadata> {
        std::fs::metadata(&self.at)
    }

    /// Where the system reaches it for as long as this is kept: for a command to start in.
    pub fn at(&self) -> &Path {
        &self.at
    }

    pub fn is_dir(&self) -> bool {
        self.metadata().is_ok_and(|meta| meta.is_dir())
    }

    pub fn is_file(&self) -> bool {
        self.metadata().is_ok_and(|meta| meta.is_file())
    }

    /// The file itself, open, for a program that is given it; `None` where it is held by its path.
    #[cfg(target_os = "linux")]
    pub fn into_open(self) -> Option<std::os::fd::OwnedFd> {
        self.open
    }

    /// Opens it to read.
    pub fn read(&self) -> io::Result<File> {
        File::open(&self.at)
    }

    /// Replaces the contents in place: the file stays the same one, with its permissions.
    pub fn rewrite(&self, contents: &[u8]) -> io::Result<()> {
        OpenOptions::new()
            .write(true)
            .truncate(true)
            .open(&self.at)?
            .write_all(contents)
    }

    /// Makes the file `name` in this folder; fails when something has that name, a link too.
    pub fn create(&self, name: &OsStr, contents: &[u8]) -> io::Result<()> {
        File::create_new(self.at.join(name))?.write_all(contents)
    }

    /// Removes `name` from this folder, itself and never what it leads to. A name that is not
    /// there is no failure; a folder is one.
    pub fn remove(&self, name: &OsStr) -> io::Result<()> {
        match std::fs::remove_file(self.at.join(name)) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }

    /// Makes the file `name` in this folder, a new one, in place of what has that name.
    pub fn replace(&self, name: &OsStr, contents: &[u8]) -> io::Result<()> {
        self.remove(name)?;
        self.create(name, contents)
    }

    /// Moves the file at `from`, on the same disk, to `name` in this folder, in place of what has
    /// that name.
    #[cfg_attr(not(feature = "media-extra"), allow(dead_code))]
    pub fn bring(&self, name: &OsStr, from: &Path) -> io::Result<()> {
        std::fs::rename(from, self.at.join(name))
    }
}

/// Holds `path`, which is relative to `folder`, or canonical when there is none.
///
/// The callers follow the links a person has in a folder first, and check where they lead. That
/// place can be in another allowed folder, and a link can say it from the root: opening the path
/// as given with only `RESOLVE_BENEATH` would refuse both. So the path that is opened is the one
/// that was resolved and checked, with `RESOLVE_NO_SYMLINKS`: it has no link, and one found on it
/// now came after the check. The rules that go by name (`.git`, the app's own folders) then hold
/// for the file that is open, because no other path can have led to it.
///
/// A kernel without `openat2` (before Linux 5.6) and the other systems open by name, looking for
/// links first: there a change of the folder between the look and the opening is not seen.
fn held(folder: Option<&Folder>, path: &Path, is_folder: bool) -> io::Result<Held> {
    #[cfg(target_os = "linux")]
    {
        use rustix::fs::{openat2, Mode, OFlags, ResolveFlags, CWD};
        use std::os::fd::{AsFd as _, AsRawFd as _};
        // Only a place in the file system: nothing is read, waited for or changed by it.
        let mut flags = OFlags::PATH | OFlags::CLOEXEC;
        if is_folder {
            flags |= OFlags::DIRECTORY;
        }
        let (from, resolve) = match folder {
            Some(folder) => (
                folder.held.open.as_ref().map(|open| open.as_fd()),
                ResolveFlags::BENEATH | ResolveFlags::NO_SYMLINKS,
            ),
            None => (Some(CWD), ResolveFlags::NO_SYMLINKS),
        };
        if let Some(from) = from {
            let opened = if path.as_os_str().is_empty() {
                Ok(from.try_clone_to_owned()?)
            } else {
                openat2(from, path, flags, Mode::empty(), resolve)
            };
            match opened {
                Ok(open) => {
                    return Ok(Held {
                        at: format!("/proc/self/fd/{}", open.as_raw_fd()).into(),
                        open: Some(open),
                    })
                }
                Err(rustix::io::Errno::NOSYS) => {}
                Err(rustix::io::Errno::LOOP) => return Err(io::Error::other(LinkOnTheWay)),
                Err(e) => return Err(e.into()),
            }
        }
    }
    by_name(folder.map(|folder| folder.real.as_path()), path, is_folder)
}

fn by_name(folder: Option<&Path>, path: &Path, is_folder: bool) -> io::Result<Held> {
    let mut at = folder.map(Path::to_path_buf).unwrap_or_default();
    let mut meta = None;
    for part in path.components() {
        at.push(part);
        // The parts of a Windows prefix are not files of their own.
        if matches!(part, std::path::Component::Prefix(_)) {
            continue;
        }
        let found = at.symlink_metadata()?;
        if found.file_type().is_symlink() {
            return Err(io::Error::other(LinkOnTheWay));
        }
        meta = Some(found);
    }
    let meta = match meta {
        Some(meta) => meta,
        None => at.symlink_metadata()?,
    };
    if is_folder && !meta.is_dir() {
        return Err(io::ErrorKind::NotADirectory.into());
    }
    Ok(Held {
        at,
        #[cfg(target_os = "linux")]
        open: None,
    })
}

#[cfg(test)]
pub(crate) mod testing;
#[cfg(test)]
mod tests;
