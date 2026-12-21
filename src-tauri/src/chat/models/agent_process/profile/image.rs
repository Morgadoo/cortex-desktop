//! An open source descriptor pins an inode, but a writer can still change its bytes.
//! Execute a private, anonymous copy after dropping the writer and hashing the copy.
//! As with the agent itself, its interpreter, dependencies and the desktop user's
//! other processes are trusted. This is not a seal against a hostile same-uid process.

use std::fs::{File, Metadata, OpenOptions, Permissions};
use std::io::{self, Read};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

use gtk::gio::{self, prelude::FileExt};

use super::{Command, Digest, Identity, Sha256};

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

pub(super) fn open(path: &Path) -> io::Result<(File, Stamp)> {
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW)
        .open(path)?;
    let meta = file.metadata()?;
    require(meta.is_file() && meta.mode() & 0o111 != 0 && meta.mode() & 0o6000 == 0)?;
    Ok((file, Stamp::from(meta)))
}

pub(super) struct Image {
    source: File,
    pub(super) executable: File,
    launch: PathBuf,
}

impl Image {
    pub(super) fn capture(approved: &Identity) -> io::Result<Self> {
        let (source, stamp) = open(&approved.path)?;
        require(stamp == approved.source)?;
        stamp.check(&source, &approved.path)?;
        // Never expose a writable pathname, even for an instant. O_EXCL also
        // prevents linking the anonymous inode into the filesystem later.
        let mut writer = OpenOptions::new()
            .write(true)
            .custom_flags(libc::O_TMPFILE | libc::O_EXCL)
            .mode(0o600)
            .open(std::env::temp_dir())?;
        require(writer.metadata()?.nlink() == 0)?;
        let copied = io::copy(&mut (&source).take(stamp.size), &mut writer)?;
        require(copied == stamp.size)?;
        writer.set_permissions(Permissions::from_mode(0o500))?;
        let mut executable = File::open(descriptor(&writer))?;
        drop(writer);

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
            executable,
            launch,
        })
    }

    pub(super) fn command(&self, original: &Path) -> Command {
        let mut command = Command::new(&self.launch);
        command.arg0(original);
        command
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
            assert!(cmd.status().await.unwrap().success());
        }
    }
}
