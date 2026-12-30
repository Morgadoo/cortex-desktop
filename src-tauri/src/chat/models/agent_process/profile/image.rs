//! An open source descriptor pins an inode, but a writer can still change its bytes.
//! Execute a private copy after dropping the writer and hashing the copy. It gets a name only
//! once it is read-only and verified: Codex starts itself again for its sandbox, by the path
//! the system gives for its own program, and cannot find a nameless one.
//! As with the agent itself, its interpreter, dependencies and the desktop user's
//! other processes are trusted. This is not a seal against a hostile same-uid process.

use std::ffi::CString;
use std::fs::{File, Metadata, OpenOptions, Permissions};
use std::io::{self, Read};
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

use gtk::gio::{self, prelude::FileExt};

use super::{Child, Command, Digest, Identity, Sha256};

#[derive(Default, PartialEq, Eq)]
pub(super) struct Stamp {
    device: u64,
    inode: u64,
    size: u64,
    mode: u32,
    changed: (i64, i64),
    modified: (i64, i64),
}

fn require(ok: bool) -> io::Result<()> {
    ok.then_some(())
        .ok_or(io::ErrorKind::PermissionDenied.into())
}

fn descriptor(file: &File) -> PathBuf {
    PathBuf::from(format!("/proc/self/fd/{}", file.as_raw_fd()))
}

impl Stamp {
    fn from(meta: Metadata) -> Self {
        Self {
            device: meta.dev(),
            inode: meta.ino(),
            size: meta.len(),
            mode: meta.mode(),
            changed: (meta.ctime(), meta.ctime_nsec()),
            modified: (meta.mtime(), meta.mtime_nsec()),
        }
    }

    pub(super) fn check(&self, file: &File, path: &Path) -> io::Result<()> {
        // Check X_OK on the opened source, including ACLs and noexec mounts.
        // Copying a merely readable file must never make it eligible to run.
        let info = gio::File::for_path(descriptor(file))
            .query_info(
                "access::can-execute",
                gio::FileQueryInfoFlags::NONE,
                None::<&gio::Cancellable>,
            )
            .map_err(|_| io::ErrorKind::PermissionDenied)?;
        require(
            info.boolean("access::can-execute")
                && *self == Self::from(file.metadata()?)
                && *self == Self::from(path.symlink_metadata()?),
        )
    }
}

/// Gives a file opened with `O_TMPFILE` a name. `std::fs::hard_link` does not follow the
/// descriptor's link in /proc.
fn link(descriptor: &Path, name: &Path) -> io::Result<()> {
    let text = |p: &Path| CString::new(p.as_os_str().as_bytes()).map_err(io::Error::from);
    let (from, to) = (text(descriptor)?, text(name)?);
    let cwd = libc::AT_FDCWD;
    // SAFETY: both are NUL-terminated strings that outlive the call.
    let done = unsafe {
        libc::linkat(
            cwd,
            from.as_ptr(),
            cwd,
            to.as_ptr(),
            libc::AT_SYMLINK_FOLLOW,
        )
    };
    if done == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

pub(super) fn open(path: &Path) -> io::Result<(File, Stamp)> {
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW)
        .open(path)?;
    let meta = file.metadata()?;
    require(meta.is_file() && meta.mode() & 0o111 != 0 && meta.mode() & 0o6000 == 0)?;
    Ok((file, Stamp::from(meta)))
}

/// The verified copy's descriptor, which starts it, and its folder, removed when this is dropped.
#[derive(Debug)]
pub(in crate::chat::models::agent_process) struct Copy {
    _executable: File,
    _folder: tempfile::TempDir,
}

pub(super) struct Image {
    source: File,
    pub(super) copy: Copy,
    launch: PathBuf,
}

const FOLDER: &str = "cortex-agent-";

/// A folder only this user can enter, named after this process so that a later start can tell
/// that a copy was left by an app that crashed.
fn private_folder(root: &Path) -> io::Result<tempfile::TempDir> {
    tempfile::Builder::new()
        .prefix(&format!("{FOLDER}{}-", std::process::id()))
        .permissions(Permissions::from_mode(0o700))
        .tempdir_in(root)
}

/// Removes the copies of processes that are gone; they can be hundreds of MB each.
fn sweep(root: &Path) {
    // SAFETY: `getuid` has no preconditions.
    let own = unsafe { libc::getuid() };
    for entry in std::fs::read_dir(root).into_iter().flatten().flatten() {
        let name = entry.file_name();
        let left = name
            .to_str()
            .and_then(|n| {
                n.strip_prefix(FOLDER)?
                    .split_once('-')?
                    .0
                    .parse::<u32>()
                    .ok()
            })
            .is_some_and(|pid| !Path::new(&format!("/proc/{pid}")).exists());
        // symlink_metadata: never follow a link another user planted in a shared folder.
        let ours = || {
            entry
                .path()
                .symlink_metadata()
                .is_ok_and(|m| m.is_dir() && m.uid() == own)
        };
        if left && ours() {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

impl Image {
    pub(super) fn capture(approved: &Identity) -> io::Result<Self> {
        let (source, stamp) = open(&approved.path)?;
        require(stamp == approved.source)?;
        stamp.check(&source, &approved.path)?;
        let root = std::env::temp_dir();
        sweep(&root);
        let folder = private_folder(&root)?;
        // Never expose a writable pathname, even for an instant.
        let mut writer = OpenOptions::new()
            .write(true)
            .custom_flags(libc::O_TMPFILE)
            .mode(0o600)
            .open(folder.path())?;
        require(writer.metadata()?.nlink() == 0)?;
        let copied = io::copy(&mut (&source).take(stamp.size), &mut writer)?;
        require(copied == stamp.size)?;
        writer.set_permissions(Permissions::from_mode(0o500))?;
        let nameless = File::open(descriptor(&writer))?;
        drop(writer);

        // Name the copy, then check that the name still leads to the same file and hash that one.
        let name = folder.path().join(
            approved
                .path
                .file_name()
                .ok_or(io::ErrorKind::InvalidInput)?,
        );
        link(&descriptor(&nameless), &name)?;
        let (mut executable, stamp) = open(&name)?;
        let copy = nameless.metadata()?;
        require(stamp.device == copy.dev() && stamp.inode == copy.ino())?;
        let mut hash = Sha256::new();
        io::copy(&mut executable, &mut hash)?;
        let digest: [u8; 32] = hash.finalize().into();
        require(digest == approved.digest)?;
        // A shebang interpreter reopens the script *after* exec closes CLOEXEC
        // descriptors. AgentChild keeps the parent's descriptor alive for it.
        let launch = PathBuf::from(format!(
            "/proc/{}/fd/{}",
            std::process::id(),
            executable.as_raw_fd()
        ));
        Ok(Self {
            source,
            copy: Copy {
                _executable: executable,
                _folder: folder,
            },
            launch,
        })
    }

    pub(super) fn command(&self, original: &Path) -> Command {
        let mut command = Command::new(&self.launch);
        command.arg0(original);
        command
    }

    /// Starts the copy. A program that the app starts at the same moment holds, until it runs, the
    /// files the app had open, and Linux does not run a file that is still open for writing: the
    /// copy is tried again for up to a quarter of a second.
    pub(super) fn start(command: &mut Command) -> io::Result<Child> {
        for _ in 0..50 {
            match command.spawn() {
                Err(e) if e.kind() == io::ErrorKind::ExecutableFileBusy => {
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
                started => return started,
            }
        }
        command.spawn()
    }

    pub(super) fn check(&self, approved: &Identity, command: &Command) -> io::Result<()> {
        require(command.as_std().get_program() == self.launch.as_os_str())?;
        approved.source.check(&self.source, &approved.path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::agent_process::profile::identity;
    use std::fs;

    const SCRIPT: &[u8] = b"#!/bin/sh\nexit 0\n";

    fn script(path: &Path) {
        fs::write(path, SCRIPT).unwrap();
        fs::set_permissions(path, Permissions::from_mode(0o700)).unwrap();
    }

    #[test]
    fn reject_replacement_permission_loss_and_edits_before_spawn() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("agent");
        for change in ["replace", "chmod", "write"] {
            script(&path);
            let approved = identity(&path).unwrap();
            let image = Image::capture(&approved).unwrap();
            let cmd = image.command(&path);
            assert!(image.check(&approved, &Command::new(&path)).is_err());
            image.check(&approved, &cmd).unwrap();
            match change {
                "replace" => {
                    let other = dir.path().join("replacement");
                    script(&other);
                    fs::rename(other, &path).unwrap();
                }
                "chmod" => {
                    fs::set_permissions(&path, Permissions::from_mode(0o600)).unwrap();
                    assert!(identity(&path).is_err());
                }
                _ => fs::write(&path, b"#!/bin/sh\nexit 12\n").unwrap(),
            }
            assert!(image.check(&approved, &cmd).is_err());
            assert!(Image::capture(&approved).is_err());
        }
    }

    #[tokio::test]
    async fn a_program_can_find_itself_while_it_runs_and_its_copy_goes_after() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("agent");
        fs::copy(fs::canonicalize("/bin/sh").unwrap(), &path).unwrap();
        let approved = identity(&path).unwrap();
        let image = Image::capture(&approved).unwrap();
        let folder = image.copy._folder.path().to_owned();
        assert_eq!(folder.metadata().unwrap().mode() & 0o777, 0o700);
        let output = image
            .command(&path)
            .args([
                "-c",
                r#"own=$(readlink /proc/$$/exe); exec 3<"$own" || exit 1; echo "$own""#,
            ])
            .output()
            .await
            .unwrap();
        assert!(output.status.success());
        let own = PathBuf::from(String::from_utf8(output.stdout).unwrap().trim());
        assert_eq!(own, folder.join("agent"));
        assert_eq!(own.metadata().unwrap().mode() & 0o777, 0o500);
        drop(image);
        assert!(!folder.exists());
    }

    #[test]
    fn copies_left_by_a_crash_are_removed_and_running_ones_kept() {
        let root = tempfile::tempdir().unwrap();
        let mut gone = std::process::Command::new("/bin/true").spawn().unwrap();
        gone.wait().unwrap();
        let left = root.path().join(format!("{FOLDER}{}-x", gone.id()));
        let other = root.path().join("cortex-agent-notes");
        let link = root.path().join(format!("{FOLDER}{}-link", gone.id()));
        fs::create_dir(&left).unwrap();
        fs::write(left.join("agent"), SCRIPT).unwrap();
        fs::create_dir(&other).unwrap();
        std::os::unix::fs::symlink(&other, &link).unwrap();
        let running = private_folder(root.path()).unwrap();
        sweep(root.path());
        assert!(!left.exists());
        assert!(other.exists() && link.exists() && running.path().exists());
    }

    #[tokio::test]
    async fn changes_after_final_check_cannot_redirect_script_or_native_execution() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("agent");
        for native in [false, true] {
            if native {
                fs::copy("/bin/true", &path).unwrap();
            } else {
                script(&path);
            }
            let approved = identity(&path).unwrap();
            let image = Image::capture(&approved).unwrap();
            let mut cmd = image.command(&path);
            cmd.env_clear().current_dir(dir.path());
            image.check(&approved, &cmd).unwrap();
            fs::write(&path, b"#!/bin/sh\nexit 11\n").unwrap();
            fs::rename(&path, dir.path().join("old")).unwrap();
            script(&path);
            fs::write(&path, b"#!/bin/sh\nexit 12\n").unwrap();
            let mut child = Image::start(&mut cmd).unwrap();
            assert!(child.wait().await.unwrap().success());
        }
    }

    #[tokio::test]
    async fn a_copy_still_open_for_writing_elsewhere_starts_once_it_is_closed() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("agent");
        script(&path);
        let writer = OpenOptions::new().write(true).open(&path).unwrap();
        let mut cmd = Command::new(&path);
        let busy = cmd.spawn().unwrap_err();
        assert_eq!(busy.kind(), io::ErrorKind::ExecutableFileBusy);
        let closing = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(40));
            drop(writer);
        });
        let mut child = Image::start(&mut cmd).unwrap();
        assert!(child.wait().await.unwrap().success());
        closing.join().unwrap();
    }
}
