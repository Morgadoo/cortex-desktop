//! A private linked-worktree index and ref transaction. Never trust a gitfile as mount authority.
use sha1::{Digest, Sha1};
use std::ffi::OsString;
use std::fs;
use std::io::{self, Error};
use std::path::{Path, PathBuf};
use std::process::Command;

pub struct Linked {
    scratch: tempfile::TempDir,
    common: PathBuf,
    admin: PathBuf,
    reference: String,
    old: String,
    index: Vec<u8>,
}

fn git(common: &Path, args: &[&str]) -> io::Result<String> {
    let out = Command::new("git")
        .arg("--git-dir")
        .arg(common)
        .args([
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "core.fsmonitor=false",
        ])
        .args(args)
        .output()?;
    if !out.status.success() {
        return Err(Error::other(
            String::from_utf8_lossy(&out.stderr).into_owned(),
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

fn plain(path: &Path) -> io::Result<()> {
    if path.canonicalize()? != path || !path.is_file() && !path.is_dir() {
        return Err(Error::other("Unexpected link in Git metadata"));
    }
    Ok(())
}

impl Linked {
    /// The repository and branch come from the app's task record, outside the writable tree.
    pub fn prepare(repo: &Path, tree: &Path, branch: &str) -> io::Result<Self> {
        let common = repo.join(".git");
        let file = tree.join(".git");
        plain(&file)?;
        let bad = || Error::other("Unexpected Git worktree metadata");
        let text = fs::read_to_string(&file)?;
        let admin = PathBuf::from(text.trim().strip_prefix("gitdir: ").ok_or_else(bad)?);
        let reference = format!("refs/heads/{branch}");
        if admin.parent() != Some(common.join("worktrees").as_path())
            || !branch.starts_with("cortex/")
        {
            return Err(bad());
        }
        if branch["cortex/".len()..].contains('/') || common.canonicalize()? != common {
            return Err(bad());
        }
        git(&common, &["check-ref-format", &reference])?;
        for path in [
            admin.join("gitdir"),
            admin.join("HEAD"),
            admin.join("index"),
            common.join("objects"),
            common.join("refs"),
        ] {
            plain(&path)?;
        }
        if Path::new(fs::read_to_string(admin.join("gitdir"))?.trim()) != file
            || fs::read_to_string(admin.join("HEAD"))?.trim() != format!("ref: {reference}")
        {
            return Err(bad());
        }
        let old = git(&common, &["rev-parse", "--verify", &reference])?;
        if !hex(&old, 40) {
            return Err(bad());
        }
        let scratch = tempfile::tempdir()?;
        let root = scratch.path();
        fs::create_dir_all(root.join("objects"))?;
        fs::create_dir_all(root.join("admin"))?;
        fs::create_dir_all(root.join("heads"))?;
        fs::create_dir_all(root.join("logs"))?;
        let index = fs::read(admin.join("index"))?;
        fs::write(root.join("admin/index"), &index)?;
        fs::write(root.join("admin/HEAD"), format!("ref: {reference}\n"))?;
        fs::write(root.join("admin/commondir"), "../..\n")?;
        fs::write(
            root.join("heads")
                .join(branch.strip_prefix("cortex/").ok_or_else(bad)?),
            format!("{old}\n"),
        )?;
        Ok(Self {
            scratch,
            common,
            admin,
            reference,
            old,
            index,
        })
    }

    pub fn mounts(&self) -> Vec<OsString> {
        let root = self.scratch.path();
        // Git also takes transient locks beside packed-refs. These must stay private.
        let mut args = vec![
            OsString::from("--tmpfs"),
            self.common.clone().into_os_string(),
        ];
        let mut bind = |flag: &str, from: &Path, to: &Path| {
            args.extend([OsString::from(flag), from.into(), to.into()])
        };
        // Expose history, never config (remote credentials), hooks or other worktrees.
        for name in ["objects", "refs", "packed-refs"] {
            let path = self.common.join(name);
            if path.exists() && !path.is_symlink() {
                bind("--ro-bind", &path, &path);
            }
        }
        bind("--bind", &root.join("admin"), &self.admin);
        bind(
            "--bind",
            &root.join("heads"),
            &self.common.join("refs/heads/cortex"),
        );
        bind("--bind", &root.join("logs"), &self.common.join("logs"));
        bind("--bind", &root.join("objects"), Path::new("/task-objects"));
        for (k, v) in [
            ("GIT_OBJECT_DIRECTORY", "/task-objects"),
            (
                "GIT_ALTERNATE_OBJECT_DIRECTORIES",
                &self.common.join("objects").to_string_lossy(),
            ),
            ("GIT_CONFIG_COUNT", "2"),
            ("GIT_CONFIG_KEY_0", "core.hooksPath"),
            ("GIT_CONFIG_VALUE_0", "/dev/null"),
            ("GIT_CONFIG_KEY_1", "gc.auto"),
            ("GIT_CONFIG_VALUE_1", "0"),
            ("GIT_AUTHOR_NAME", "Cortex"),
            ("GIT_COMMITTER_NAME", "Cortex"),
            ("GIT_AUTHOR_EMAIL", "cortex"),
            ("GIT_COMMITTER_EMAIL", "cortex"),
        ] {
            args.extend(["--setenv".into(), k.into(), v.into()]);
        }
        args
    }

    /// Only loose objects with hex names, the index and a compare-and-swap on the recorded ref
    /// may leave the sandbox. Never follow a link created by a command, or replace an object.
    pub fn finish(self) -> io::Result<()> {
        let root = self.scratch.path();
        let head = root
            .join("heads")
            .join(self.reference.trim_start_matches("refs/heads/cortex/"));
        let index = root.join("admin/index");
        plain(&head)?;
        plain(&index)?;
        let new = fs::read_to_string(head)?.trim().to_owned();
        if !index.is_file() || !hex(&new, self.old.len()) {
            return Err(Error::other("Invalid task ref"));
        }
        for dir in fs::read_dir(root.join("objects"))? {
            let dir = dir?;
            if !dir.file_type()?.is_dir() || !hex(&dir.file_name().to_string_lossy(), 2) {
                continue;
            }
            let to = self.common.join("objects").join(dir.file_name());
            fs::create_dir_all(&to)?;
            plain(&to)?;
            for entry in fs::read_dir(dir.path())? {
                let entry = entry?;
                if !entry.file_type()?.is_file()
                    || !hex(&entry.file_name().to_string_lossy(), self.old.len() - 2)
                {
                    continue;
                }
                let mut tmp = tempfile::NamedTempFile::new_in(&to)?;
                io::copy(&mut fs::File::open(entry.path())?, &mut tmp)?;
                // A command can write arbitrary bytes. Check Git's loose object identity before
                // allowing a file to occupy a name in the shared object store.
                let mut digest = Sha1::new();
                let mut decoded = flate2::read::ZlibDecoder::new(tmp.reopen()?);
                io::copy(&mut decoded, &mut digest)?;
                let name = format!(
                    "{}{}",
                    dir.file_name().to_string_lossy(),
                    entry.file_name().to_string_lossy()
                );
                if format!("{:x}", digest.finalize()) != name {
                    return Err(Error::other("Invalid Git object"));
                }
                if let Err(e) = tmp.persist_noclobber(to.join(entry.file_name())) {
                    if e.error.kind() != io::ErrorKind::AlreadyExists {
                        return Err(e.error);
                    }
                }
            }
        }
        let next = fs::read(index)?;
        if next.len() < 32
            || !next.starts_with(b"DIRC")
            || Sha1::digest(&next[..next.len() - 20])[..] != next[next.len() - 20..]
        {
            return Err(Error::other("Invalid task index"));
        }
        if next == self.index && new == self.old {
            return Ok(());
        }
        let lock = self.admin.join("index.lock");
        let mut temp = tempfile::NamedTempFile::new_in(&self.admin)?;
        std::io::Write::write_all(&mut temp, &next)?;
        let guard = temp.persist_noclobber(&lock)?;
        let result = (|| {
            if fs::read(self.admin.join("index"))? != self.index {
                return Err(Error::other("Task index changed"));
            }
            git(
                &self.common,
                &["update-ref", "--no-deref", &self.reference, &new, &self.old],
            )?;
            fs::rename(&lock, self.admin.join("index"))
        })();
        drop(guard);
        if result.is_err() {
            let _ = fs::remove_file(lock);
        }
        result
    }
}

fn hex(s: &str, len: usize) -> bool {
    s.len() == len && s.bytes().all(|b| b.is_ascii_hexdigit())
}
