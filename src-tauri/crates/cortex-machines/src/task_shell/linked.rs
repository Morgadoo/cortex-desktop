//! Command-local Git. Only Git's verified object transfer crosses the trust boundary.
use std::ffi::OsString;
use std::fs;
use std::io::{self, Error};
use std::path::{Path, PathBuf};
use std::process::Command;

use super::programs::{self, Setting};

/// Shared by review, snapshots, headless runs and publication. Which programs it may start is
/// said by [`git_at`] and [`git_of`].
fn host_git() -> Command {
    let mut cmd = Command::new("git");
    #[cfg(any(test, feature = "test-utils"))]
    {
        for key in [
            "GIT_DIR",
            "GIT_WORK_TREE",
            "GIT_COMMON_DIR",
            "GIT_INDEX_FILE",
            "GIT_OBJECT_DIRECTORY",
            "GIT_ALTERNATE_OBJECT_DIRECTORIES",
            "GIT_CONFIG",
            "GIT_CONFIG_COUNT",
            "GIT_CONFIG_PARAMETERS",
            "GIT_TEMPLATE_DIR",
        ] {
            cmd.env_remove(key);
        }
        cmd.env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_ATTR_NOSYSTEM", "1")
            .env("XDG_CONFIG_HOME", "/dev/null")
            .env("GIT_CONFIG_GLOBAL", "/dev/null");
        // The attribute regression test supplies its own disposable global config.
        if let Some(config) = std::env::var_os("CORTEX_TEST_HUNK_FILTER") {
            cmd.env("GIT_CONFIG_GLOBAL", config);
        }
        if let Some(config) = PERSON.with_borrow(Clone::clone) {
            cmd.env("GIT_CONFIG_GLOBAL", config);
        }
    }
    cmd.env("GIT_NO_REPLACE_OBJECTS", "1");
    // Cortex reads what Git says (`missing_filter`), so Git says it in English whatever the
    // computer's language is. `LANGUAGE` also wins over `LC_ALL`, and leaves the characters alone.
    cmd.env("LANGUAGE", "en");
    cmd
}

// The person's own settings, in a test on this thread.
#[cfg(any(test, feature = "test-utils"))]
thread_local!(pub static PERSON: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) });

/// The variables that say where the Git folder and the files are. Conditions in the settings
/// (`includeIf`) go by them, so they are said before the settings are listed.
pub type Places<'a> = &'a [(&'a str, OsString)];

/// Git in `dir`, for any command.
pub fn host_git_at(dir: impl AsRef<Path>) -> Command {
    git_at(dir.as_ref(), None, None, &[])
}

/// Git in `dir`, for the command `verb` (`None`: any), with its settings when they are known.
fn git_at(dir: &Path, verb: Option<&str>, known: Option<&[Setting]>, places: Places) -> Command {
    let mut cmd = unlimited(dir, places);
    programs::limit(&mut cmd, verb, dir, known, || unlimited(dir, places));
    cmd
}

/// The settings that count for Git in `dir`; `None` when they could not all be read.
pub fn settings(dir: &Path) -> Option<Vec<Setting>> {
    programs::settings_of(unlimited(dir, &[]))
}

/// The setting of the repository in `dir` for which nothing goes over `http` there, without the
/// address it can hold.
pub fn unclear_setting(dir: &Path, places: Places) -> Option<String> {
    let settings = programs::settings_of(unlimited(dir, places))?;
    let (section, rest) = programs::unclear(&settings)?.split_once('.')?;
    let address = if rest.contains('.') { "<…>." } else { "" };
    Some(format!("{section}.{address}{}", rest.rsplit('.').next()?))
}

/// Git in `dir` before it is told which programs it may start: only to read the settings.
fn unlimited(dir: &Path, places: Places) -> Command {
    let mut cmd = host_git();
    // Temp directories can be inside a checkout, also for negative tests without `.git`.
    #[cfg(any(test, feature = "test-utils"))]
    if let Some(parent) = dir.parent() {
        cmd.env("GIT_CEILING_DIRECTORIES", parent);
    }
    cmd.arg("-C").arg(dir).envs(places.iter().cloned());
    cmd
}

/// Git on the repository whose Git folder is `dir`, for the command `verb`.
pub fn git_of(dir: &Path, verb: &str) -> Command {
    let make = || {
        let mut cmd = host_git();
        cmd.arg("--git-dir").arg(dir);
        cmd
    };
    let mut cmd = make();
    programs::limit(&mut cmd, Some(verb), dir, None, make);
    cmd
}

/// Tells `program`, which starts Git itself in `dir` and may push, what the app's Git is told.
pub fn limit_programs(program: &mut Command, dir: &Path, places: Places) {
    let any = Some(programs::ANY_BY_OTHERS);
    program.envs(places.iter().cloned());
    programs::limit(program, any, dir, None, || unlimited(dir, places));
}

/// Whether the repository at `dir` names a filter for its files that the app's Git leaves out,
/// so a file that needs it cannot be written there.
pub fn leaves_out_filters(dir: &Path) -> bool {
    programs::leaves_out_filters(unlimited(dir, &[]))
}

pub fn worktree_git(dir: &Path, args: &[&str]) -> Command {
    worktree_git_at(dir, args, attributes_base(args))
}

/// The commit that gives the attributes for `args` unless the caller says another.
pub fn attributes_base<'a>(args: &[&'a str]) -> &'a str {
    // A checkpoint can contain unreviewed .gitattributes. Only a branch base or
    // the host-validated HEAD may supply attributes, never a captured tree.
    let base = if args.first() == Some(&"diff") {
        args.iter()
            .take_while(|a| **a != "--")
            .find_map(|arg| arg.split_once("...").map(|(left, _)| left))
            .or_else(|| {
                args.strip_suffix(&["--"])
                    .and_then(|a| a.last().copied())
                    .filter(|s| hex(s, 40))
            })
    } else {
        None
    };
    base.unwrap_or("HEAD")
}

pub fn worktree_git_at(dir: &Path, args: &[&str], base: &str) -> Command {
    worktree_git_knowing(dir, args, base, None, &[])
}

/// [`worktree_git_at`] with the [`settings`] of `dir`, when the caller has them.
pub fn worktree_git_knowing(
    dir: &Path,
    args: &[&str],
    base: &str,
    settings: Option<&[Setting]>,
    places: Places,
) -> Command {
    // With `-S`, `commit-tree` starts the signing program, so its settings are looked at.
    let signs = args.first() == Some(&"commit-tree") && args.contains(&"-S");
    let verb = args.first().copied().filter(|_| !signs);
    let mut cmd = git_at(dir, verb, settings, places);
    if let Some((verb, rest)) = args.split_first() {
        // Git 2.56.1 crashes with --attr-source on linked-worktree apply.
        // Checkpoint patches therefore run only against a private index.
        cmd.args(["-c", "core.attributesFile=/dev/null"]);
        if matches!(
            *verb,
            "diff"
                | "status"
                | "add"
                | "commit"
                | "rm"
                | "checkout-index"
                | "read-tree"
                | "write-tree"
                | "reset"
        ) {
            // An ordinary repository can still be waiting for its first commit. The settings were
            // read already.
            let mut ask = programs::like(&cmd, Command::new(cmd.get_program()));
            ask.env("GIT_NO_LAZY_FETCH", "1");
            let source = if base == "HEAD"
                && dir.join(".git").is_dir()
                && run(ask.args(["rev-parse", "--verify", "HEAD"])).is_err()
            {
                "4b825dc642cb6eb9a060e54bf8d69288fbee4904"
            } else {
                base
            };
            cmd.arg(format!("--attr-source={source}"));
        }
        cmd.arg(verb);
        if *verb == "diff" {
            cmd.args(["--text", "--no-textconv", "--no-ext-diff"]);
        }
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
    run(git_of(dir, args.first().copied().unwrap_or_default()).args(args))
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
    base: String,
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
            if cfg!(any(test, feature = "test-utils")) {
                return None;
            }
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
    /// The command can rename directories as we count. Stay relative to open
    /// descriptors, never follow links, and bound depth and entry count too.
    pub fn check_space(&self) -> io::Result<()> {
        #[cfg(target_os = "linux")]
        {
            let mut budget = 256 * 1024 * 1024;
            measure(&fs::File::open(self.scratch.path())?, &mut budget, 0)?;
        }
        Ok(())
    }

    pub fn prepare(
        repo: &Path,
        tree: &Path,
        branch: &str,
        base: &str,
        cache: &Path,
    ) -> io::Result<Self> {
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
        if !hex(&old, 40) || !hex(base, 40) {
            return Err(bad());
        }
        let scratch = tempfile::tempdir_in(cache)?;
        let root = scratch.path();
        init(root, &reference, &old, Path::new("/task-history"))?;
        let index = fs::read(admin.join("index"))?;
        fs::write(root.join("index"), &index)?;
        excludes(&common, root)?;
        // Git's author environment overrides even -c. Repository defaults have the right precedence.
        for (key, fallback) in [("user.name", "Cortex"), ("user.email", "cortex")] {
            let value = git(&admin, &["config", "--get", key]).unwrap_or_else(|_| fallback.into());
            git(root, &["config", key, &value])?;
        }
        Ok(Self {
            tree: tree.into(),
            scratch,
            common,
            admin,
            reference,
            base: base.into(),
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
        self.check_space()?;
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
        let source = tempfile::tempdir_in(root.parent().ok_or_else(bad)?)?;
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
        run(git_of(&self.common, "fetch")
            // From a folder of the app's own.
            .args(["-c", "protocol.file.allow=always"])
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
            &["merge-base", "--is-ancestor", &self.old, new],
        )
        .map_err(|_| {
            Error::other(
                "Task branch update refused: expected a fast-forward from the previous commit.",
            )
        })?;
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
        let rules = self.base_rules()?;
        // A project negation must not cancel an independent personal exclusion.
        let empty = tempfile::tempdir_in(&self.admin)?;
        for commit in commits
            .lines()
            .filter(|id| *id != new)
            .chain(std::iter::once(new))
        {
            let diff = git_of(&self.common, "diff-tree")
                .arg(format!("--attr-source={}", self.base))
                .args([
                    "diff-tree",
                    "--text",
                    "--no-textconv",
                    "--no-ext-diff",
                    "-z",
                    "--ignore-submodules=none",
                    "-r",
                    "--raw",
                    "--no-renames",
                    "--no-commit-id",
                    &self.old,
                    commit,
                ])
                .output()?;
            if !diff.status.success() {
                return Err(bad());
            }
            let mut fields = diff.stdout.split(|b| *b == 0);
            let mut added = Vec::new();
            while let Some(header) = fields.next().filter(|h| !h.is_empty()) {
                let path = fields.next().ok_or_else(bad)?;
                if header.starts_with(b":160000 ") || header.get(8..14) == Some(b"160000") {
                    return Err(Error::other("Task cannot change a Git submodule"));
                }
                if path.rsplit(|b| *b == b'/').next() == Some(b".gitattributes") {
                    return Err(Error::other("Task cannot change .gitattributes"));
                }
                if header.ends_with(b" A") {
                    if super::generated_path(&String::from_utf8_lossy(path)) {
                        return Err(Error::other("Task adds a generated file"));
                    }
                    added.extend_from_slice(path);
                    added.push(0);
                }
            }
            self.check_added(&added, empty.path())?;
            self.check_added(&added, rules.path())?;
        }
        let tmp = tempfile::tempdir_in(&self.admin)?;
        let next = tmp.path().join("index");
        run(git_of(&self.admin, "read-tree")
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

    /// Materialise only regular ignore files, as raw blobs (no checkout filters
    /// or symlinks). Use the original task base even across multiple commands.
    fn base_rules(&self) -> io::Result<tempfile::TempDir> {
        let rules = tempfile::tempdir_in(&self.admin)?;
        let files = git_of(&self.common, "ls-tree")
            .args(["ls-tree", "-rz", &self.base])
            .output()?;
        if !files.status.success() {
            return Err(bad());
        }
        for line in files.stdout.split(|b| *b == 0).filter(|l| !l.is_empty()) {
            let tab = line.iter().position(|b| *b == b'\t').ok_or_else(bad)?;
            let path = &line[tab + 1..];
            if !line.starts_with(b"100")
                || path.rsplit(|b| *b == b'/').next() != Some(b".gitignore")
            {
                continue;
            }
            let id = std::str::from_utf8(&line[..tab])
                .map_err(|_| bad())?
                .split_whitespace()
                .last()
                .ok_or_else(bad)?;
            #[cfg(unix)]
            let path =
                Path::new(<std::ffi::OsStr as std::os::unix::ffi::OsStrExt>::from_bytes(path));
            #[cfg(not(unix))]
            let path = Path::new(std::str::from_utf8(path).map_err(|_| bad())?);
            if !path
                .components()
                .all(|c| matches!(c, std::path::Component::Normal(_)))
            {
                return Err(bad());
            }
            let dest = rules.path().join(path);
            fs::create_dir_all(dest.parent().ok_or_else(bad)?)?;
            let blob = git_of(&self.common, "cat-file")
                .args(["cat-file", "blob", id])
                .output()?;
            if !blob.status.success() {
                return Err(bad());
            }
            fs::write(dest, blob.stdout)?;
        }
        Ok(rules)
    }

    fn check_added(&self, names: &[u8], rules: &Path) -> io::Result<()> {
        use std::io::{Seek, Write};
        use std::process::Stdio;
        if names.is_empty() {
            return Ok(());
        }
        let mut input = tempfile::tempfile_in(&self.admin)?;
        input.write_all(names)?;
        input.rewind()?;
        let status = git_of(&self.admin, "check-ignore")
            .current_dir(rules)
            .arg("--work-tree")
            .arg(rules)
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

#[cfg(target_os = "linux")]
fn measure(dir: &fs::File, budget: &mut u64, depth: usize) -> io::Result<()> {
    use rustix::fs::{openat, statat, AtFlags, Dir, FileType, Mode, OFlags};
    let limit = || Error::other("Task Git scratch limit exceeded (256 MiB or 128 levels)");
    if depth > 128 {
        return Err(limit());
    }
    for entry in Dir::read_from(dir)? {
        let entry = entry?;
        let name = entry.file_name();
        if matches!(name.to_bytes(), b"." | b"..") {
            continue;
        }
        let stat = match statat(dir, name, AtFlags::SYMLINK_NOFOLLOW) {
            Err(rustix::io::Errno::NOENT) => continue,
            other => other?,
        };
        let charge = (stat.st_size as u64)
            .max(stat.st_blocks as u64 * 512)
            .max(4096);
        *budget = budget.checked_sub(charge).ok_or_else(limit)?;
        if FileType::from_raw_mode(stat.st_mode) == FileType::Directory {
            match openat(
                dir,
                name,
                OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
                Mode::empty(),
            ) {
                Err(rustix::io::Errno::NOENT) => continue,
                child => measure(&child?.into(), budget, depth + 1)?,
            }
        }
    }
    Ok(())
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
