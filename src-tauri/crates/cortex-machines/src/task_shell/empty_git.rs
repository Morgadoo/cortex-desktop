//! The empty `.git` that the isolated commands of a folder without a repository find there,
//! mounted read-only: Git takes it for no repository, and a command cannot make one in its place.
//! It is there only while such a command runs.
//!
//! Removing it lifts the mount from every command that still has it, so it goes when the last one
//! is gone, whichever Cortex started it: each command holds a shared lock on the folder itself,
//! and only who gets the lock alone removes it. The lock ends with the app, also in a crash; a
//! note in the app's cache then says that the folder is the app's, for [`remove_left`].

use std::path::{Path, PathBuf};

/// A folder's `.git` while a command has it mounted. Drop it when no process of the command is
/// left ([`Self::until_sandbox_ends`] waits for that): it then goes away, when it is the app's and
/// no other command has it.
#[derive(Debug)]
pub struct KeptGit {
    path: PathBuf,
    #[cfg(target_os = "linux")]
    hold: Option<(std::fs::File, PathBuf)>,
}

impl KeptGit {
    /// The `.git` of `folder` to mount read-only, made when there is none; `None` where the folder
    /// cannot change at all. `notes` is where the app keeps what it made.
    pub(super) fn of(folder: &Path, notes: &Path) -> Result<Option<Self>, String> {
        use std::io::ErrorKind;
        let path = folder.join(".git");
        // Again when another command's end took it away in between.
        for _ in 0..20 {
            let made = match std::fs::create_dir(&path) {
                Ok(()) => true,
                Err(e) if e.kind() == ErrorKind::ReadOnlyFilesystem => return Ok(None),
                Err(e) if e.kind() == ErrorKind::AlreadyExists => false,
                Err(e) => return Err(format!("Could not keep the folder's .git apart: {e}")),
            };
            let kind = match std::fs::symlink_metadata(&path) {
                Ok(meta) => meta.file_type(),
                Err(e) if e.kind() == ErrorKind::NotFound => continue,
                Err(e) => return Err(format!("Could not read the folder's .git: {e}")),
            };
            if kind.is_symlink() {
                return Err(
                    "The folder's .git is a link; isolated commands do not run there.".into(),
                );
            }
            #[cfg(target_os = "linux")]
            {
                if made {
                    linux::note(notes, &path);
                }
                if !kind.is_dir() || !linux::is_empty(&path) {
                    return Ok(Some(Self { path, hold: None }));
                }
                // Where a folder cannot be locked, nobody gets the lock to remove it either.
                match linux::lock(&path) {
                    linux::Lock::Held(file) => {
                        let hold = Some((file, linux::note_of(notes, &path)));
                        return Ok(Some(Self { path, hold }));
                    }
                    linux::Lock::Impossible => return Ok(Some(Self { path, hold: None })),
                    linux::Lock::Gone => continue,
                    linux::Lock::Busy => break,
                }
            }
            #[cfg(not(target_os = "linux"))]
            {
                let _ = (made, notes);
                return Ok(Some(Self { path }));
            }
        }
        Err("Could not keep the folder's .git apart: something else holds it.".into())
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
        if let Some((_, note)) = &self.hold {
            linux::add_container(note, container);
        }
        #[cfg(not(target_os = "linux"))]
        let _ = container;
    }
}

/// Says when a command has ended and its `.git` was seen to.
pub struct Ended(std::sync::mpsc::Receiver<()>);

impl Ended {
    /// Waits for it, at most `limit`: the last processes of a sandbox go at once.
    pub fn wait(&self, limit: std::time::Duration) {
        let _ = self.0.recv_timeout(limit);
    }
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
    use std::io::{Read, Write};
    use std::os::fd::OwnedFd;
    use std::os::unix::ffi::{OsStrExt, OsStringExt};
    use std::os::unix::fs::MetadataExt;
    use std::path::{Path, PathBuf};
    use std::sync::mpsc;
    use std::time::Duration;

    use rustix::fs::{flock, open, FlockOperation, Mode, OFlags};

    use super::{Ended, KeptGit};

    pub(super) enum Lock {
        Held(File),
        /// Another `.git`, or none, has the name now.
        Gone,
        /// Someone has it alone and does not let go.
        Busy,
        Impossible,
    }

    fn id(meta: &std::fs::Metadata) -> (u64, u64) {
        (meta.dev(), meta.ino())
    }

    /// Whether `file` is what `path` names now.
    fn is_at(file: &File, path: &Path) -> bool {
        match (file.metadata(), std::fs::symlink_metadata(path)) {
            (Ok(held), Ok(named)) => id(&held) == id(&named),
            _ => false,
        }
    }

    pub(super) fn is_empty(dir: &Path) -> bool {
        std::fs::read_dir(dir).is_ok_and(|mut entries| entries.next().is_none())
    }

    fn open_dir(path: &Path) -> rustix::io::Result<File> {
        let flags = OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
        open(path, flags, Mode::empty()).map(File::from)
    }

    pub(super) fn lock(path: &Path) -> Lock {
        let Ok(file) = open_dir(path) else {
            return Lock::Gone;
        };
        // Who removes it has it alone for a moment, or while a container left behind is removed.
        for _ in 0..2_000 {
            match flock(&file, FlockOperation::NonBlockingLockShared) {
                Ok(()) if is_at(&file, path) => return Lock::Held(file),
                Ok(()) => return Lock::Gone,
                Err(rustix::io::Errno::WOULDBLOCK) => {
                    std::thread::sleep(Duration::from_millis(5));
                }
                Err(_) => return Lock::Impossible,
            }
        }
        Lock::Busy
    }

    /// Where `notes` says that `git` is the app's.
    pub(super) fn note_of(notes: &Path, git: &Path) -> PathBuf {
        let mut hasher = std::hash::DefaultHasher::new();
        git.hash(&mut hasher);
        notes.join(format!("{:016x}", hasher.finish()))
    }

    pub(super) fn note(notes: &Path, git: &Path) {
        let mut line = git.as_os_str().as_bytes().to_vec();
        line.push(0);
        let _ = std::fs::create_dir_all(notes);
        let _ = std::fs::write(note_of(notes, git), line);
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

    /// Removes the `.git` that `file` holds, when the app made it, it is still empty and no
    /// command has it.
    fn remove(file: &File, git: &Path, note: &Path) {
        if read_note(note).is_none_or(|(noted, _)| noted != git)
            || flock(file, FlockOperation::NonBlockingLockExclusive).is_err()
        {
            return;
        }
        // Only ever an empty folder: one that has something now is the person's.
        if !is_at(file, git) || std::fs::remove_dir(git).is_ok() || !is_empty(git) {
            let _ = std::fs::remove_file(note);
        }
    }

    impl Drop for KeptGit {
        fn drop(&mut self) {
            if let Some((file, note)) = &self.hold {
                remove(file, &self.path, note);
            }
        }
    }

    impl KeptGit {
        /// Keeps it until the sandbox that `info` is about has ended: `info` is the other end of
        /// what bubblewrap gets as `--info-fd`. Its first process is waited for, which the kernel
        /// lets end only after every other one, and not bubblewrap itself, which ends before.
        pub fn until_sandbox_ends(self, info: std::io::PipeReader) -> Ended {
            let (done, ended) = mpsc::channel();
            let watch = move || {
                match first_process(info) {
                    // Bubblewrap said nothing: it ended before it let a command start.
                    None => drop(self),
                    Some(pid) => match wait_for_end(pid) {
                        true => drop(self),
                        false => self.leave(),
                    },
                }
                let _ = done.send(());
            };
            // Without a thread `watch` is dropped here, and with it the lock: the sandbox may be
            // about to start, so then the `.git` must not go.
            let watch = std::mem::ManuallyDrop::new(watch);
            let _ = std::thread::Builder::new()
                .name("sandbox-end".into())
                .spawn(move || std::mem::ManuallyDrop::into_inner(watch)());
            Ended(ended)
        }
    }

    /// The sandbox's first process, as this process sees it, from what bubblewrap says of it.
    fn first_process(mut info: std::io::PipeReader) -> Option<i32> {
        let mut said = Vec::new();
        let mut part = [0u8; 256];
        while !said.contains(&b'}') {
            match info.read(&mut part) {
                Ok(0) => break,
                Ok(read) => said.extend_from_slice(&part[..read]),
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(_) => break,
            }
        }
        let said: serde_json::Value = serde_json::from_slice(&said).ok()?;
        i32::try_from(said["child-pid"].as_i64()?).ok()
    }

    /// Waits until the process `pid` has ended. `false` when that cannot be known.
    fn wait_for_end(pid: i32) -> bool {
        use rustix::event::{poll, PollFd, PollFlags};
        use rustix::process::{pidfd_open, Pid, PidfdFlags};
        let Some(pid) = Pid::from_raw(pid) else {
            return false;
        };
        let process: OwnedFd = match pidfd_open(pid, PidfdFlags::empty()) {
            Ok(process) => process,
            Err(rustix::io::Errno::SRCH) => return true,
            Err(_) => return false,
        };
        loop {
            match poll(&mut [PollFd::new(&process, PollFlags::IN)], None) {
                Ok(_) => return true,
                Err(rustix::io::Errno::INTR) => {}
                Err(_) => return false,
            }
        }
    }

    pub(super) fn remove_left(notes: &Path, remove_container: &dyn Fn(&str) -> bool) {
        for entry in std::fs::read_dir(notes).into_iter().flatten().flatten() {
            let note = entry.path();
            let Some((git, containers)) = read_note(&note) else {
                continue;
            };
            match lock(&git) {
                Lock::Held(file) => {
                    // Alone first: a command of another Cortex still has it, and its container too.
                    if flock(&file, FlockOperation::NonBlockingLockExclusive).is_ok()
                        && containers.iter().all(|name| remove_container(name))
                    {
                        remove(&file, &git, &note);
                    }
                }
                Lock::Gone if !git.exists() => {
                    let _ = std::fs::remove_file(&note);
                }
                Lock::Gone | Lock::Busy | Lock::Impossible => {}
            }
        }
    }
}

#[cfg(all(test, target_os = "linux"))]
#[path = "empty_git_tests.rs"]
mod tests;
