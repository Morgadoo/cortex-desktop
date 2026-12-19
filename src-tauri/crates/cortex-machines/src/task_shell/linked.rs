//! Command-local Git. Only Git's verified object transfer crosses the trust boundary.
use std::ffi::OsString;
use std::fs;
use std::io::{self, Error};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Shared by review, snapshots, headless runs and publication. Keep the host's config.
pub fn host_git() -> Command {
    let mut cmd = Command::new("git");
    for setting in [
        "core.hooksPath=/dev/null",
        "core.fsmonitor=false",
        "diff.ignoreSubmodules=all",
        "submodule.recurse=false",
    ] {
        cmd.args(["-c", setting]);
    }
    cmd.env("GIT_NO_REPLACE_OBJECTS", "1");
    cmd
}

pub fn worktree_git(dir: &Path, args: &[&str]) -> Command {
    let mut cmd = host_git();
    cmd.arg("-C").arg(dir);
    if let Some((verb, rest)) = args.split_first() {
        cmd.arg(verb);
        if matches!(*verb, "diff" | "status") {
            cmd.arg("--ignore-submodules=all");
        }
        cmd.args(rest);
    }
    cmd
}

fn run(cmd: &mut Command) -> io::Result<String> {
    let out = cmd.output()?;
    if !out.status.success() {
        return Err(Error::other(
            String::from_utf8_lossy(&out.stderr).into_owned(),
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim_end().to_owned())
}
fn git(dir: &Path, args: &[&str]) -> io::Result<String> {
    run(host_git().arg("--git-dir").arg(dir).args(args))
}
fn bad() -> Error {
    Error::other("Unexpected task Git metadata")
}
fn plain(path: &Path) -> io::Result<()> {
    if path.canonicalize()? != path || !path.is_file() && !path.is_dir() {
        return Err(bad());
    }
    Ok(())
}
fn hex(s: &str, len: usize) -> bool {
    s.len() == len && s.bytes().all(|b| b.is_ascii_hexdigit())
}

pub struct Linked {
    scratch: tempfile::TempDir,
    tree: PathBuf,
    common: PathBuf,
    admin: PathBuf,
    reference: String,
    old: String,
    index: Vec<u8>,
}

pub fn private_excludes(common: &Path) -> io::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    let local = common.join("info/exclude");
    if local.try_exists()? {
        plain(&local)?;
        files.push(local);
    }
    let global = git(common, &["config", "--path", "--get", "core.excludesFile"])
        .ok()
        .map(PathBuf::from)
        .map(|p| common.parent().unwrap_or(common).join(p))
        .or_else(|| {
            std::env::var_os("XDG_CONFIG_HOME")
                .map(PathBuf::from)
                .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
                .map(|p| p.join("git/ignore"))
        });
    if let Some(path) = global.filter(|p| p.exists()) {
        plain(&path)?;
        let name = path.file_name().and_then(|n| n.to_str()).ok_or_else(bad)?;
        if !path.is_file() || !(name.contains("ignore") || name.contains("exclude")) {
            return Err(bad());
        }
        files.push(path);
    }
    Ok(files)
}
fn excludes(common: &Path, root: &Path) -> io::Result<()> {
    for path in private_excludes(common)? {
        if path == common.join("info/exclude") {
            fs::copy(path, root.join("info/exclude"))?;
            continue;
        }
        fs::copy(path, root.join("info/global"))?;
        git(
            root,
            &["config", "core.excludesFile", "/task-git/info/global"],
        )?;
    }
    Ok(())
}

impl Linked {
    pub fn prepare(repo: &Path, tree: &Path, branch: &str) -> io::Result<Self> {
        let common = repo.join(".git");
        let file = tree.join(".git");
        plain(&file)?;
        let text = fs::read_to_string(&file)?;
        let admin = PathBuf::from(text.trim().strip_prefix("gitdir: ").ok_or_else(bad)?);
        let reference = format!("refs/heads/{branch}");
        if admin.parent() != Some(common.join("worktrees").as_path())
            || !branch.starts_with("cortex/")
            || branch[7..].contains('/')
            || common.canonicalize()? != common
        {
            return Err(bad());
        }
        git(&common, &["check-ref-format", &reference])?;
        for path in [
            admin.join("gitdir"),
            admin.join("HEAD"),
            admin.join("index"),
            common.join("objects"),
        ] {
            plain(&path)?;
        }
        if Path::new(fs::read_to_string(admin.join("gitdir"))?.trim()) != file
            || fs::read_to_string(admin.join("HEAD"))?.trim() != format!("ref: {reference}")
            || git(&common, &["rev-parse", "--show-ref-format"])? != "files"
        {
            return Err(bad());
        }
        let old = git(&common, &["rev-parse", "--verify", &reference])?;
        if !hex(&old, 40) {
            return Err(bad());
        }
        let scratch = tempfile::tempdir()?;
        let root = scratch.path();
        init(root, &reference, &old, Path::new("/task-history"))?;
        let index = fs::read(admin.join("index"))?;
        fs::write(root.join("index"), &index)?;
        excludes(&common, root)?;
        // Git's author environment overrides even -c. Repository defaults have the right precedence.
        for (key, fallback) in [("user.name", "Cortex"), ("user.email", "cortex")] {
            let value = git(&common, &["config", "--get", key]).unwrap_or_else(|_| fallback.into());
            git(root, &["config", key, &value])?;
        }
        Ok(Self {
            tree: tree.into(),
            scratch,
            common,
            admin,
            reference,
            old,
            index,
        })
    }
    pub fn mounts(&self) -> Vec<OsString> {
        vec![
            "--bind".into(),
            self.scratch.path().into(),
            "/task-git".into(),
            "--ro-bind".into(),
            self.common.join("objects").into(),
            "/task-history".into(),
            "--setenv".into(),
            "GIT_DIR".into(),
            "/task-git".into(),
            "--setenv".into(),
            "GIT_WORK_TREE".into(),
            self.tree.clone().into_os_string(),
        ]
    }

    pub fn finish(self) -> io::Result<()> {
        let root = self.scratch.path();
        let head = root.join(&self.reference);
        let new = if head.try_exists()? {
            plain(&head)?;
            fs::read_to_string(head)?.trim().to_owned()
        } else {
            let packed = root.join("packed-refs");
            plain(&packed)?;
            fs::read_to_string(packed)?
                .lines()
                .filter_map(|s| s.split_once(' '))
                .find(|(_, r)| *r == self.reference)
                .ok_or_else(bad)?
                .0
                .to_owned()
        };
        if !hex(&new, 40) {
            return Err(bad());
        }
        let _guard = lock(&self.admin)?;
        if new == self.old {
            return Ok(());
        }
        // Never run upload-pack against command-written config, alternates, refs or symlinks.
        let source = tempfile::tempdir()?;
        init(
            source.path(),
            &self.reference,
            &new,
            &self.common.join("objects"),
        )?;
        copy_objects(root, source.path())?;
        let temporary = format!(
            "refs/cortex-import/task-{}",
            source.path().file_name().unwrap().to_string_lossy()
        );
        let result = self.publish(source.path(), &new, &temporary);
        let cleanup = git(&self.common, &["update-ref", "-d", &temporary, &new]);
        result.and(cleanup.map(|_| ()))
    }

    fn publish(&self, source: &Path, new: &str, temporary: &str) -> io::Result<()> {
        run(host_git()
            .arg("--git-dir")
            .arg(&self.common)
            .args([
                "-c",
                "transfer.fsckObjects=true",
                "-c",
                "fetch.fsckObjects=true",
                "fetch",
                "--no-tags",
                "--no-write-fetch-head",
                "--no-auto-maintenance",
                "--no-recurse-submodules",
            ])
            .arg(source)
            .arg(format!("{}:{temporary}", self.reference)))?;
        git(
            &self.common,
            &[
                "rev-list",
                "--objects",
                "--missing=error",
                new,
                "--not",
                &self.old,
            ],
        )?;
        let commits = git(&self.common, &["rev-list", new, "--not", &self.old])?;
        for commit in commits
            .lines()
            .filter(|id| *id != new)
            .chain(std::iter::once(new))
        {
            let diff = git(
                &self.common,
                &[
                    "diff-tree",
                    "--ignore-submodules=none",
                    "-r",
                    "--raw",
                    "--no-renames",
                    "--no-commit-id",
                    &self.old,
                    commit,
                ],
            )?;
            if diff.lines().any(|l| {
                l.split_whitespace().nth(1) == Some("160000") && !l.starts_with(":160000 ")
            }) {
                return Err(Error::other("New Git submodule in task"));
            }
            self.check_added(commit)?;
        }
        let tmp = tempfile::tempdir_in(&self.admin)?;
        let next = tmp.path().join("index");
        run(host_git()
            .arg("--git-dir")
            .arg(&self.admin)
            .env("GIT_INDEX_FILE", &next)
            .args(["read-tree", new]))?;
        let marker = self.admin.join("cortex-index");
        fs::rename(next, &marker)?;
        let lock = self.admin.join("index.lock");
        fs::hard_link(&marker, &lock)?;
        let result = (|| {
            if fs::read(self.admin.join("index"))? != self.index {
                return Err(Error::other("Task index changed"));
            }
            git(
                &self.common,
                &["update-ref", "--no-deref", &self.reference, new, &self.old],
            )?;
            fs::rename(&lock, self.admin.join("index"))
        })();
        recover(&self.admin)?;
        result
    }

    /// Force-add and edits to scratch exclude files must not bypass personal rules.
    /// NUL-delimited paths keep arbitrary file names intact, even across a large commit.
    fn check_added(&self, commit: &str) -> io::Result<()> {
        use std::io::{Seek, Write};
        use std::process::Stdio;
        let names = host_git()
            .arg("--git-dir")
            .arg(&self.common)
            .args([
                "diff-tree",
                "-r",
                "--no-renames",
                "--name-only",
                "--diff-filter=A",
                "-z",
                &self.old,
                commit,
            ])
            .output()?;
        if !names.status.success() {
            return Err(bad());
        }
        if names.stdout.is_empty() {
            return Ok(());
        }
        let mut input = tempfile::tempfile()?;
        input.write_all(&names.stdout)?;
        input.rewind()?;
        // An empty worktree keeps task-written .gitignore negations out of this check.
        let empty = tempfile::tempdir()?;
        let status = host_git()
            .current_dir(empty.path())
            .arg("--git-dir")
            .arg(&self.admin)
            .arg("--work-tree")
            .arg(empty.path())
            .args(["check-ignore", "--no-index", "--stdin", "-z"])
            .stdin(input)
            .stdout(Stdio::null())
            .status()?;
        if status.code() != Some(1) {
            return Err(Error::other(
                "Task adds an excluded file or Git could not check exclusions",
            ));
        }
        Ok(())
    }
}

fn lock(admin: &Path) -> io::Result<fs::File> {
    let guard = fs::File::options()
        .create(true)
        .append(true)
        .open(admin.join("cortex-publish"))?;
    guard.lock()?;
    recover(admin)?;
    Ok(guard)
}
fn recover(admin: &Path) -> io::Result<()> {
    let marker = admin.join("cortex-index");
    if !marker.try_exists()? {
        return Ok(());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let own = marker.symlink_metadata()?;
        let lock = admin.join("index.lock");
        if lock
            .symlink_metadata()
            .is_ok_and(|m| m.ino() == own.ino() && m.dev() == own.dev())
        {
            fs::remove_file(lock)?;
        }
    }
    fs::remove_file(marker)
}
fn init(root: &Path, reference: &str, id: &str, alternate: &Path) -> io::Result<()> {
    for dir in ["refs/heads/cortex", "objects/info", "objects/pack", "info"] {
        fs::create_dir_all(root.join(dir))?;
    }
    fs::write(root.join("HEAD"), format!("ref: {reference}\n"))?;
    fs::write(root.join(reference), format!("{id}\n"))?;
    fs::write(
        root.join("objects/info/alternates"),
        format!("{}\n", alternate.display()),
    )?;
    fs::write(
        root.join("config"),
        "[core]\n hooksPath = /dev/null\n[gc]\n auto = 0\n",
    )
}
fn copy_objects(root: &Path, dest: &Path) -> io::Result<()> {
    let objects = root.join("objects");
    plain(&objects)?;
    for dir in objects.read_dir()? {
        let dir = dir?;
        let name = dir.file_name().into_string().map_err(|_| bad())?;
        if !hex(&name, 2) && name != "pack" {
            continue;
        }
        if !dir.file_type()?.is_dir() {
            return Err(bad());
        }
        let to = dest.join("objects").join(&name);
        fs::create_dir_all(&to)?;
        for file in dir.path().read_dir()? {
            let file = file?;
            let n = file.file_name().into_string().map_err(|_| bad())?;
            let allowed = if name == "pack" {
                n.strip_prefix("pack-")
                    .and_then(|n| n.split_once('.'))
                    .is_some_and(|(id, ext)| hex(id, 40) && matches!(ext, "pack" | "idx"))
            } else {
                hex(&n, 38)
            };
            if !allowed {
                continue;
            }
            if !file.file_type()?.is_file() {
                return Err(bad());
            }
            fs::copy(file.path(), to.join(n))?;
        }
    }
    Ok(())
}

#[cfg(all(test, target_os = "linux"))]
mod tests;
