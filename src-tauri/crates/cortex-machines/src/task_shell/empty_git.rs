//! The empty `.git` that the isolated commands of a folder without a repository find there,
//! mounted read-only: Git takes it for no repository, and a command cannot make one in its place.
//! It is there only while such a command runs.
//!
//! It is made, locked and removed through the folder held open, never by the folder's name, so it
//! always goes with the folder the command runs in, wherever that is moved meanwhile.
//!
//! Removing it lifts the mount from every command that still has it, so it goes when the last one
//! is gone, whichever Cortex started it: each command holds a shared lock on the folder itself,
//! and only who gets the lock alone removes it. The lock ends with the app, also in a crash; a
//! note in the app's cache then says that the folder is the app's, for [`remove_left`] and for
//! the next command there.

use std::path::{Path, PathBuf};

const NAME: &str = ".git";
const IS_A_LINK: &str = "The folder's .git is a link; isolated commands do not run there.";

/// A folder's `.git` while a command has it mounted. Drop it when no process of the command is
/// left (the command's `Keeper` waits for that): it then goes away, when it is the app's and no
/// other command has it.
#[derive(Debug)]
pub struct KeptGit {
    path: PathBuf,
    #[cfg(target_os = "linux")]
    hold: Option<linux::Hold>,
}

impl KeptGit {
    /// The `.git` of `folder` to mount read-only, made when there is none; `None` where the folder
    /// cannot change at all. `open` is where the system reaches the folder that was checked, also
    /// when its name leads elsewhere by now. `notes` is where the app keeps what it made.
    pub(super) fn of(folder: &Path, open: &Path, notes: &Path) -> Result<Option<Self>, String> {
        let path = folder.join(NAME);
        #[cfg(target_os = "linux")]
        return linux::of(path, open, notes);
        #[cfg(not(target_os = "linux"))]
        {
            use std::io::ErrorKind;
            let _ = notes;
            let git = open.join(NAME);
            match std::fs::create_dir(&git) {
                Err(e) if e.kind() == ErrorKind::ReadOnlyFilesystem => return Ok(None),
                Err(e) if e.kind() != ErrorKind::AlreadyExists => return Err(not_made(e)),
                _ => {}
            }
            match std::fs::symlink_metadata(&git) {
                Ok(meta) if meta.is_symlink() => Err(IS_A_LINK.into()),
                Ok(_) => Ok(Some(Self { path })),
                Err(e) => Err(not_read(e)),
            }
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Whether it may have to go when the command ends.
    pub fn is_empty_one(&self) -> bool {
        #[cfg(target_os = "linux")]
        return self.hold.is_some();
        #[cfg(not(target_os = "linux"))]
        false
    }

    /// Leaves it where it is for as long as the app runs: a command may still have it.
    pub fn leave(self) {
        std::mem::forget(self);
    }

    /// Notes that `container` has it mounted: a container goes on when the app ends.
    pub fn in_container(&self, container: &str) {
        #[cfg(target_os = "linux")]
        if let Some(hold) = &self.hold {
            linux::add_container(&hold.note, container);
        }
        #[cfg(not(target_os = "linux"))]
        let _ = container;
    }
}

fn not_made(why: std::io::Error) -> String {
    format!("Could not keep the folder's .git apart: {why}")
}

fn not_read(why: std::io::Error) -> String {
    format!("Could not read the folder's .git: {why}")
}

/// Takes away what a run of the app that did not end by itself left behind, by the `notes` it
/// kept. `remove_container` makes sure a container is gone and says whether it is.
pub fn remove_left(notes: &Path, remove_container: &dyn Fn(&str) -> bool) {
    #[cfg(target_os = "linux")]
    linux::remove_left(notes, remove_container);
    #[cfg(not(target_os = "linux"))]
    let _ = (notes, remove_container);
}

#[cfg(target_os = "linux")]
mod linux {
    use std::fs::File;
    use std::hash::{Hash, Hasher};
    use std::io::Write;
    use std::os::unix::ffi::{OsStrExt, OsStringExt};
    use std::os::unix::fs::MetadataExt;
    use std::path::{Path, PathBuf};
    use std::time::{Duration, UNIX_EPOCH};

    use rustix::fs::{
        flock, mkdirat, open, openat, statat, unlinkat, AtFlags, Dir, FileType, FlockOperation,
        Mode, OFlags,
    };
    use rustix::io::Errno;

    use super::{not_made, not_read, KeptGit, IS_A_LINK, NAME};

    /// An empty `.git`, locked.
    #[derive(Debug)]
    pub(super) struct Hold {
        /// The folder it is in.
        folder: File,
        pub(super) git: File,
        pub(super) note: PathBuf,
    }

    enum Lock {
        Held,
        /// Another `.git`, or none, has the name now.
        Gone,
        /// Someone has it alone and does not let go.
        Busy,
        Impossible,
    }

    pub(super) fn of(path: PathBuf, at: &Path, notes: &Path) -> Result<Option<KeptGit>, String> {
        let folder = open_folder(at).map_err(|e| not_read(e.into()))?;
        // Again when another command's end took it away in between.
        for _ in 0..20 {
            let made = match mkdirat(&folder, NAME, Mode::from_raw_mode(0o777)) {
                Ok(()) => true,
                Err(Errno::ROFS) => return Ok(None),
                Err(Errno::EXIST) => false,
                Err(e) => return Err(not_made(e.into())),
            };
            let kind = match statat(&folder, NAME, AtFlags::SYMLINK_NOFOLLOW) {
                Ok(stat) => FileType::from_raw_mode(stat.st_mode),
                Err(Errno::NOENT) => continue,
                Err(e) => return Err(not_read(e.into())),
            };
            if kind == FileType::Symlink {
                return Err(IS_A_LINK.into());
            }
            let not_ours = |path| Ok(Some(KeptGit { path, hold: None }));
            if kind != FileType::Directory {
                return not_ours(path);
            }
            let git = match open_git(&folder) {
                Ok(git) => git,
                Err(Errno::NOENT | Errno::NOTDIR | Errno::LOOP) => continue,
                // One that cannot be read is not an empty one of the app's.
                Err(_) => return not_ours(path),
            };
            if !is_empty(&git) {
                return not_ours(path);
            }
            let note = note_of(notes, &folder, &git, &path);
            if made {
                write_note(&note, &path);
            }
            // Where a folder cannot be locked, nobody gets the lock to remove it either.
            match lock(&folder, &git) {
                Lock::Held => {
                    let hold = Some(Hold { folder, git, note });
                    return Ok(Some(KeptGit { path, hold }));
                }
                Lock::Impossible => return not_ours(path),
                Lock::Gone => {
                    if made {
                        let _ = std::fs::remove_file(&note);
                    }
                }
                Lock::Busy => break,
            }
        }
        Err("Could not keep the folder's .git apart: something else holds it.".into())
    }

    /// The folder at `at`, a link of the system to one that is open or a path without links.
    fn open_folder(at: &Path) -> rustix::io::Result<File> {
        let flags = OFlags::PATH | OFlags::DIRECTORY | OFlags::CLOEXEC;
        open(at, flags, Mode::empty()).map(File::from)
    }

    fn open_git(folder: &File) -> rustix::io::Result<File> {
        let flags = OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
        openat(folder, NAME, flags, Mode::empty()).map(File::from)
    }

    /// Whether `git` is what the folder has as its `.git` now.
    fn is_there(folder: &File, git: &File) -> bool {
        match (
            git.metadata(),
            statat(folder, NAME, AtFlags::SYMLINK_NOFOLLOW),
        ) {
            (Ok(held), Ok(named)) => (held.dev(), held.ino()) == (named.st_dev, named.st_ino),
            _ => false,
        }
    }

    fn is_empty(git: &File) -> bool {
        Dir::read_from(git).is_ok_and(|mut entries| {
            entries.all(|entry| {
                entry.is_ok_and(|entry| matches!(entry.file_name().to_bytes(), b"." | b".."))
            })
        })
    }

    fn lock(folder: &File, git: &File) -> Lock {
        // Who removes it has it alone for a moment, or while a container left behind is removed.
        for _ in 0..2_000 {
            match flock(git, FlockOperation::NonBlockingLockShared) {
                Ok(()) if is_there(folder, git) => return Lock::Held,
                Ok(()) => return Lock::Gone,
                Err(Errno::WOULDBLOCK) => std::thread::sleep(Duration::from_millis(5)),
                Err(_) => return Lock::Impossible,
            }
        }
        Lock::Busy
    }

    /// What no other folder has, before or after this one: its number, which is given again once
    /// it is free, and when it was made. `None` where the file system does not say when.
    fn identity(folder: &File) -> Option<String> {
        let meta = folder.metadata().ok()?;
        let made = meta.created().ok()?.duration_since(UNIX_EPOCH).ok()?;
        Some(format!("{:x}.{:x}", meta.ino(), made.as_nanos()))
    }

    /// Where `notes` says that this `.git` of this folder is the app's: by what the two are, as
    /// the folder may have another name when the note is read. `path` is the `.git`'s, by which it
    /// goes where the file system does not tell folders apart.
    fn note_of(notes: &Path, folder: &File, git: &File, path: &Path) -> PathBuf {
        match (identity(folder), identity(git)) {
            (Some(folder), Some(git)) => notes.join(format!("{folder}-{git}")),
            _ => note_by_path(notes, path),
        }
    }

    pub(super) fn note_by_path(notes: &Path, git: &Path) -> PathBuf {
        let mut hasher = std::hash::DefaultHasher::new();
        git.hash(&mut hasher);
        notes.join(format!("{:016x}", hasher.finish()))
    }

    pub(super) fn write_note(note: &Path, git: &Path) {
        let mut line = git.as_os_str().as_bytes().to_vec();
        line.push(0);
        if let Some(notes) = note.parent() {
            let _ = std::fs::create_dir_all(notes);
        }
        let _ = std::fs::write(note, line);
    }

    pub(super) fn add_container(note: &Path, container: &str) {
        if let Ok(mut file) = std::fs::OpenOptions::new().append(true).open(note) {
            let _ = file.write_all(format!("{container}\0").as_bytes());
        }
    }

    /// The `.git` a note is of, and the containers that had it.
    fn read_note(note: &Path) -> Option<(PathBuf, Vec<String>)> {
        let text = std::fs::read(note).ok()?;
        let mut parts = text
            .split(|byte| *byte == 0)
            .filter(|part| !part.is_empty());
        let git = PathBuf::from(std::ffi::OsString::from_vec(parts.next()?.to_vec()));
        let containers = parts
            .map(|part| String::from_utf8_lossy(part).into_owned())
            .collect();
        Some((git, containers))
    }

    impl Hold {
        /// Removes the `.git`, when the app made it, it is still the folder's, it is empty and no
        /// command has it.
        fn remove(&self) {
            if read_note(&self.note).is_none()
                || flock(&self.git, FlockOperation::NonBlockingLockExclusive).is_err()
            {
                return;
            }
            // Only ever an empty folder: one that has something now is the person's.
            if !is_there(&self.folder, &self.git)
                || unlinkat(&self.folder, NAME, AtFlags::REMOVEDIR).is_ok()
                || !is_empty(&self.git)
            {
                let _ = std::fs::remove_file(&self.note);
            }
        }
    }

    impl Drop for KeptGit {
        fn drop(&mut self) {
            if let Some(hold) = &self.hold {
                hold.remove();
                // By hand: a program that the app starts right now has a copy of the file, and with
                // it the lock, for a moment.
                let _ = flock(&hold.git, FlockOperation::Unlock);
            }
        }
    }

    pub(super) fn remove_left(notes: &Path, remove_container: &dyn Fn(&str) -> bool) {
        for entry in std::fs::read_dir(notes).into_iter().flatten().flatten() {
            let note = entry.path();
            let Some((path, containers)) = read_note(&note) else {
                continue;
            };
            // The note says where the folder was. When another is there now, or none, the next
            // command in the folder, wherever it is, takes the `.git` with it.
            let by_path = note == note_by_path(notes, &path);
            let Some(folder) = path.parent().and_then(|at| open_folder(at).ok()) else {
                if by_path && !path.exists() {
                    let _ = std::fs::remove_file(&note);
                }
                continue;
            };
            let name = entry.file_name();
            let same = |of: &File| {
                identity(of).is_some_and(|id| {
                    let start = format!("{id}-");
                    name.as_bytes().starts_with(start.as_bytes())
                })
            };
            if !by_path && !same(&folder) {
                continue;
            }
            let git = match open_git(&folder) {
                Ok(git) if by_path || note_of(notes, &folder, &git, &path) == note => git,
                // It is not there any more: what has the name, if anything, is not the app's.
                Ok(_) | Err(Errno::NOENT | Errno::NOTDIR | Errno::LOOP) => {
                    let _ = std::fs::remove_file(&note);
                    continue;
                }
                Err(_) => continue,
            };
            let hold = Hold { folder, git, note };
            // Alone first: a command of another Cortex still has it, and its container too.
            if matches!(lock(&hold.folder, &hold.git), Lock::Held)
                && flock(&hold.git, FlockOperation::NonBlockingLockExclusive).is_ok()
                && containers.iter().all(|name| remove_container(name))
            {
                hold.remove();
            }
        }
    }
}

#[cfg(all(test, target_os = "linux"))]
#[path = "empty_git_tests.rs"]
mod tests;
