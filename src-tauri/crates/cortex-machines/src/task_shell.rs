//! The isolated command line of a code task's shell commands (roadmap R6.9, decision C1, report
//! 08 §5.5): a fresh rootless Podman container, or bubblewrap where Podman is missing, that can
//! write only the task's worktree, a cache and scratch space, and sees no home folder, no other
//! host path and no socket.
//!
//! Everything here is pure or goes through [`Runner`], so both command lines and the image step
//! are tested without an engine; the app crate picks the backend and runs the result.

use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

mod checked;
pub use checked::{Checked, Place};
mod empty_git;
pub use empty_git::{remove_left, KeptGit};
#[cfg(target_os = "linux")]
mod keeper;
#[cfg(target_os = "linux")]
pub use keeper::{ForContainer, ForSandbox, Keeper};

/// Commands are isolated on Linux only: elsewhere there is none to end.
#[cfg(not(target_os = "linux"))]
pub struct Keeper(std::convert::Infallible);

#[cfg(not(target_os = "linux"))]
impl Keeper {
    pub fn stop(&self) {
        match self.0 {}
    }

    pub fn ended(&self) {
        match self.0 {}
    }

    pub fn hold(&self, _held: Box<dyn Send>) {
        match self.0 {}
    }

    pub fn wait(&self, _limit: Duration) {
        match self.0 {}
    }
}
mod linked;
pub mod packages;
mod programs;
#[cfg(any(test, feature = "test-utils"))]
pub use linked::PERSON;
pub use linked::{
    attributes_base, git_of, host_git_at, leaves_out_filters, limit_programs, private_excludes,
    settings, unclear_setting, worktree_git, worktree_git_at, worktree_git_knowing, Linked,
};
pub use programs::{missing_filter, Setting};

/// Shared by publication and review. A task can put CACHEDIR.TAG anywhere.
pub fn generated_path(path: &str) -> bool {
    let mut parts = path.split('/').filter(|p| !p.is_empty());
    let Some(name) = parts.next_back() else {
        return false;
    };
    matches!(name, ".DS_Store" | ".coverage")
        || name.ends_with(".pyc")
        || name.ends_with(".pyo")
        || parts.any(|part| {
            matches!(
                part,
                "__pycache__"
                    | ".pytest_cache"
                    | ".mypy_cache"
                    | ".ruff_cache"
                    | ".hypothesis"
                    | ".tox"
                    | ".nox"
                    | ".venv"
                    | "node_modules"
                    | ".next"
                    | ".turbo"
                    | ".parcel-cache"
                    | ".gradle"
            )
        })
}
mod tools;
pub use tools::development_tools;

/// The image a task's commands run in unless the user names another: Fedora 44, the base of the
/// workbench and of the agent machines (report 07 §5.1), pinned by its multi-architecture index
/// digest (`skopeo inspect`, 2026-12-17) so an update upstream never changes it silently.
pub const DEFAULT_IMAGE: &str = "registry.fedoraproject.org/fedora:44@sha256:e0424fff30d20f5f27be631a340380aec495eee8779858b6c636f588ba642329";
/// Where the caches are inside the container or the bubblewrap sandbox.
pub const CACHE: &str = "/cache";
/// `HOME`: a path that does not exist and cannot be made, so `~/x` fails (Debian's `nobody`
/// uses the same value).
const NO_HOME: &str = "/nonexistent";

/// Verify the sandbox's HOME before any writes, then probe a disposable host directory.
#[cfg(any(test, feature = "test-utils"))]
pub fn home_probe(home: &Path) -> String {
    let path = home.to_str().unwrap().replace('\'', "'\\''");
    format!(
        "test \"$HOME\" = {NO_HOME} || {{ echo unexpected-home; exit 1; }}; echo \"$HOME\"; \
         (export HOME='{path}'; test -e \"$HOME/sentinel\" || echo home-hidden; \
          echo x > \"$HOME/x\" || echo home-write-fails)"
    )
}

/// The processes with `tag` among their words, for a test that nothing of a command is left.
#[cfg(all(any(test, feature = "test-utils"), target_os = "linux"))]
pub fn processes_with(tag: &str) -> Vec<(i32, String)> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir("/proc").unwrap().flatten() {
        let Some(pid) = entry.file_name().to_str().and_then(|n| n.parse().ok()) else {
            continue;
        };
        // One that has ended and is not collected yet has no words.
        let words = std::fs::read(entry.path().join("cmdline")).unwrap_or_default();
        let words = String::from_utf8_lossy(&words).replace('\0', " ");
        if words.contains(tag) && pid != std::process::id() as i32 {
            found.push((pid, words.chars().take(120).collect()));
        }
    }
    found
}

const PIDS_LIMIT: &str = "4096";
/// How long `podman pull` of the image may take, once.
pub const PULL_LIMIT: Duration = Duration::from_secs(600);
const EXISTS_LIMIT: Duration = Duration::from_secs(30);
/// Seconds Podman waits past the connector's own limit before it stops the container itself:
/// the connector stops it first; this is the backstop when the connector cannot.
const PODMAN_GRACE: u64 = 5;

/// What a command runs.
#[derive(Debug, Clone, Copy)]
pub enum Program<'a> {
    /// A shell command line, run with `sh -c`.
    Shell(&'a str),
    /// A program and its arguments, never parsed by a shell.
    Argv(&'a str, &'a [String]),
}

/// One command of a code task.
#[derive(Debug, Clone, Copy)]
pub struct TaskShell<'a> {
    /// The task's worktree, canonical: mounted read-write at its own path.
    pub worktree: &'a Path,
    /// The app made this folder (a task's worktree), so Podman may relabel it for SELinux. A
    /// person's own folder keeps its labels, which their other programs go by.
    pub made_here: bool,
    /// Where the command starts, canonical, inside the worktree.
    pub workdir: &'a Path,
    pub network: bool,
    pub program: Program<'a>,
    pub timeout_secs: u64,
    pub checked: Checked<'a>,
    /// The folder with this command's own way to the package store ([`packages`]). `None`: it has
    /// none, and starts as if there were no store.
    pub packages: Option<&'a Path>,
}

impl TaskShell<'_> {
    /// Checks the paths before any is mounted. Refused: a relative path or one with `.` or `..`
    /// left in it, a working directory outside the worktree, and a character Podman's `--volume`
    /// syntax gives a meaning to.
    pub fn check_paths(&self) -> Result<(), String> {
        for path in [self.worktree, self.workdir]
            .into_iter()
            .chain(self.packages)
        {
            check_mount_path(path)?;
        }
        if !self.workdir.starts_with(self.worktree) {
            return Err("The working directory is outside the task's folder.".into());
        }
        Ok(())
    }

    /// [`check_paths`](Self::check_paths), and the worktree's `.git` entry to mount read-only (a
    /// file in a worktree, which says where its git folder is). A `.git` that is a link is refused:
    /// it would be followed, and mount whatever it points at.
    ///
    /// A folder without a `.git` is given an empty one, which Git takes for no repository: so a
    /// repository in it, whose settings name programs, is only ever made on this computer. It
    /// goes when the last command that has it has ended ([`KeptGit`]); `notes` is where the app
    /// keeps which ones it made. `open` is where the system reaches the worktree that was checked
    /// and is held open: it is made there, whatever has the worktree's name by now. `None` where
    /// the folder cannot change at all.
    pub fn check(&self, open: &Path, notes: &Path) -> Result<Option<KeptGit>, String> {
        self.check_paths()?;
        KeptGit::of(self.worktree, open, notes)
    }

    fn command(&self) -> Vec<OsString> {
        let mut command = self.checked.before_the_command();
        if self.packages.is_some() {
            command.extend(packages::before_the_command());
        }
        match self.program {
            Program::Shell(line) => command.extend(["sh", "-c", line].map(OsString::from)),
            Program::Argv(program, args) => {
                command.push(program.into());
                command.extend(args.iter().map(OsString::from));
            }
        }
        command
    }
}

/// Refuses a path that cannot be mounted safely: not absolute, not normal (`.`, `..`), or with
/// `:` or `,` (Podman's `--volume` and `--mount` split on them, so a crafted folder name could
/// add a mount or an option) or a control character.
pub fn check_mount_path(path: &Path) -> Result<(), String> {
    if !path.is_absolute()
        || path
            .components()
            .any(|c| matches!(c, Component::CurDir | Component::ParentDir))
    {
        return Err(format!(
            "The folder must be a plain absolute path: {}",
            path.display()
        ));
    }
    let text = path.to_string_lossy();
    if let Some(bad) = text
        .chars()
        .find(|c| matches!(c, ':' | ',') || c.is_control())
    {
        return Err(format!(
            "The folder's path has {bad:?}, with which commands cannot run isolated in it."
        ));
    }
    Ok(())
}

/// Refuses an image name that Podman could read as something else: empty, with whitespace or
/// control characters, or starting with `-` (an option).
pub fn check_image(image: &str) -> Result<(), String> {
    if image.is_empty()
        || image.starts_with('-')
        || image.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return Err(format!("Not a container image name: {image:?}"));
    }
    Ok(())
}

/// The whole environment of a task's command in `worktree`, the same in both backends: no
/// `HOME`, the caches in `/cache`, scratch configuration in `/tmp`, and nothing of the app's own
/// environment. What test tools would write into the worktree goes elsewhere, so it never shows
/// in the task's changes: no Python bytecode, and the pytest, mypy and Ruff caches in a folder of
/// this task's own under `/cache`.
pub fn environment(worktree: &Path) -> Vec<(String, String)> {
    let mine = format!("{CACHE}/tasks/{}", task_key(worktree));
    let tools = [
        ("CARGO_TARGET_DIR", format!("{mine}/target")),
        ("PYTHONDONTWRITEBYTECODE", "1".to_string()),
        ("PYTEST_ADDOPTS", format!("-o cache_dir={mine}/pytest")),
        ("MYPY_CACHE_DIR", format!("{mine}/mypy")),
        ("RUFF_CACHE_DIR", format!("{mine}/ruff")),
    ];
    [
        (
            "PATH",
            "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin",
        ),
        ("HOME", NO_HOME),
        ("LANG", "C.UTF-8"),
        ("TERM", "dumb"),
        ("CI", "1"),
        // Else `git status`, which only reads, writes the index again.
        ("GIT_OPTIONAL_LOCKS", "0"),
        ("XDG_CACHE_HOME", "/cache/xdg"),
        ("XDG_CONFIG_HOME", "/tmp/config"),
        ("XDG_DATA_HOME", "/tmp/data"),
        ("CARGO_HOME", "/cache/cargo"),
        ("npm_config_cache", "/cache/npm"),
        ("PIP_CACHE_DIR", "/cache/pip"),
        ("UV_CACHE_DIR", "/cache/uv"),
        ("GOMODCACHE", "/cache/go/mod"),
        ("GOCACHE", "/cache/go/build"),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .chain(tools.into_iter().map(|(k, v)| (k.to_string(), v)))
    .collect()
}

/// Deletes what the commands of a task that is gone built in `cache`, the folder mounted at
/// [`CACHE`]: its `target` can take tens of gigabytes. Not those of a worktree in `kept`, which
/// may have the same name. Blocks. `tasks` is the open folder: a command could have put a link in
/// its place.
pub fn remove_built(tasks: &Path, gone: &[PathBuf], kept: &[PathBuf]) -> std::io::Result<()> {
    let kept: Vec<String> = kept.iter().map(|tree| task_key(tree)).collect();
    let mut done = Ok(());
    for key in gone.iter().map(|tree| task_key(tree)) {
        if key.is_empty() || kept.contains(&key) {
            continue;
        }
        match std::fs::remove_dir_all(tasks.join(&key)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => done = Err(e),
            _ => {}
        }
    }
    done
}

/// A folder name for the task working in `worktree`: its last two path parts (the repository's
/// folder and the task's), in letters, digits, `.`, `_` and `-`.
fn task_key(worktree: &Path) -> String {
    let parts: Vec<String> = worktree
        .components()
        .rev()
        .take(2)
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    let joined: String = parts.into_iter().rev().collect::<Vec<_>>().join("-");
    let safe: String = joined
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') {
                c
            } else {
                '_'
            }
        })
        .collect();
    safe.trim_start_matches('.').to_string()
}

/// The arguments after `podman`: a fresh, locked-down container (design D3). `git` is the
/// worktree's `.git` from [`TaskShell::check`]; `cache` is the project's own; `env_file` holds [`environment`] and the
/// secrets the user granted, written by the caller with owner-only permissions.
pub fn podman_args(
    shell: &TaskShell<'_>,
    git: Option<&Path>,
    cache: &Path,
    image: &str,
    name: &str,
    env_file: &Path,
) -> Vec<OsString> {
    let mut args: Vec<OsString> = [
        "run",
        "--rm",
        "--init",
        "--interactive=false",
        "--pull=never",
        "--userns=keep-id",
        "--cap-drop=all",
        "--security-opt",
        "no-new-privileges",
        "--read-only",
        "--pids-limit",
        PIDS_LIMIT,
        // Podman copies the host's proxy variables, which can hold credentials, by default.
        "--http-proxy=false",
        // The output is the tool's result; it is not also kept in the host's journal.
        "--log-driver",
        "none",
    ]
    .iter()
    .map(OsString::from)
    .collect();
    args.push("--timeout".into());
    args.push((shell.timeout_secs + PODMAN_GRACE).to_string().into());
    args.push("--name".into());
    args.push(name.into());
    if !shell.network {
        args.push("--network".into());
        args.push("none".into());
    }
    let volume = |spec: OsString, args: &mut Vec<OsString>| {
        args.push("--volume".into());
        args.push(spec);
    };
    if shell.made_here {
        // `z`: relabelled for SELinux, so the container stays confined (a no-op elsewhere).
        volume(bind(shell.worktree, "z"), &mut args);
    } else {
        args.extend(["--security-opt", "label=disable"].map(OsString::from));
        volume(bind(shell.worktree, "rw"), &mut args);
    }
    if let Some(git) = git {
        volume(bind(git, "ro"), &mut args);
    }
    if let Some(folder) = shell.packages {
        for spec in packages::volumes(folder, shell.made_here) {
            volume(spec, &mut args);
        }
    }
    let mut own = OsString::from(cache);
    own.push(format!(
        ":{CACHE}:{}",
        if shell.made_here { "z" } else { "rw" }
    ));
    volume(own, &mut args);
    args.push("--env-file".into());
    args.push(env_file.into());
    args.push("--workdir".into());
    args.push(shell.workdir.into());
    args.push(image.into());
    args.extend(shell.command());
    args
}

fn bind(path: &Path, options: &str) -> OsString {
    let mut spec = OsString::from(path);
    spec.push(":");
    spec.push(path);
    spec.push(":");
    spec.push(options);
    spec
}

/// What a top-level system path is on this host, for [`bwrap_args`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostEntry {
    Dir,
    /// A symbolic link and its target (`/bin -> usr/bin` on merged-/usr systems).
    Link(PathBuf),
    Missing,
}

/// What `path` is here, read without following a link.
pub fn host_entry(path: &Path) -> HostEntry {
    match std::fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_symlink() => std::fs::read_link(path)
            .map(HostEntry::Link)
            .unwrap_or(HostEntry::Missing),
        Ok(meta) if meta.is_dir() => HostEntry::Dir,
        _ => HostEntry::Missing,
    }
}

/// System folders the sandbox gets read-only, as the host has them; `/usr` and `/etc` must be
/// there, the rest only where they exist (`/opt` for programs put there, the Nix store on NixOS:
/// the store only, as `/nix/var` holds the Nix daemon's socket).
pub const SYSTEM: &[(&str, bool)] = &[
    ("/usr", true),
    ("/etc", true),
    ("/bin", false),
    ("/sbin", false),
    ("/lib", false),
    ("/lib32", false),
    ("/lib64", false),
    ("/opt", false),
    ("/nix/store", false),
];

/// What every isolated command has besides its own folders, as arguments of `bwrap`: scratch space,
/// the system read-only, and nothing else. Not `--ro-bind / /`: that keeps `/run/user/<uid>`,
/// where the Podman and session-bus sockets are, and a read-only mount does not stop `connect()`.
/// `entry` says what each system path is (see [`host_entry`]). The app gives its commands a
/// shorter list, with the parts of `/etc` and `/opt` that programs need; this is the plain one.
pub fn system_mounts(entry: &dyn Fn(&Path) -> HostEntry) -> Vec<OsString> {
    let mut args: Vec<OsString> = Vec::new();
    for (dir, _) in SYSTEM {
        match entry(Path::new(dir)) {
            HostEntry::Dir => args.extend(["--ro-bind", dir, dir].map(OsString::from)),
            HostEntry::Link(target) => {
                args.extend(["--symlink".into(), target.into(), dir.into()]);
            }
            HostEntry::Missing => {}
        }
    }
    for (flag, path) in [
        ("--dev", "/dev"),
        ("--proc", "/proc"),
        ("--tmpfs", "/tmp"),
        ("--tmpfs", "/var/tmp"),
        ("--tmpfs", "/run"),
        // Last: the sandbox's own root (where the mount points were made) becomes read-only.
        ("--remount-ro", "/"),
    ] {
        args.extend([flag, path].map(OsString::from));
    }
    args
}

/// The arguments after `bwrap` (design D4): `system` (see [`system_mounts`]), with the worktree and
/// `cache` writable, everything else absent, the network always off.
pub fn bwrap_args(
    shell: &TaskShell<'_>,
    git: Option<&Path>,
    cache: &Path,
    system: Vec<OsString>,
) -> Vec<OsString> {
    let mut args: Vec<OsString> = [
        "--unshare-all",
        // Explicit, for `--disable-userns`: no new user namespaces inside, which keeps the
        // kernel's namespace code out of reach of the command.
        "--unshare-user",
        "--disable-userns",
        "--die-with-parent",
        // A session of its own: the command cannot push input into the app's terminal.
        "--new-session",
        "--cap-drop",
        "ALL",
    ]
    .iter()
    .map(OsString::from)
    .collect();
    args.extend(system);
    let mut own = shell.checked.mount(true, shell.worktree).to_vec();
    if let Some(git) = git {
        own.extend(shell.checked.mount(false, git));
    }
    own.extend(["--bind".into(), cache.into(), CACHE.into()]);
    if let Some(folder) = shell.packages {
        own.extend(packages::mounts(folder));
    }
    own.extend(["--chdir".into(), shell.workdir.into()]);
    add_mounts(&mut args, own);
    args.push("--".into());
    args.extend(shell.command());
    args
}

/// Mounts below /tmp must follow the scratch tmpfs and precede the root remount.
pub fn add_mounts(args: &mut Vec<OsString>, mounts: Vec<OsString>) {
    let at = args
        .iter()
        .position(|a| a == "--remount-ro")
        .expect("bubblewrap root");
    args.splice(at..at, mounts);
}

/// Whether the system folders bubblewrap needs are here.
pub fn bwrap_possible(entry: &dyn Fn(&Path) -> HostEntry) -> bool {
    SYSTEM
        .iter()
        .filter(|(_, needed)| *needed)
        .all(|(dir, _)| entry(Path::new(dir)) == HostEntry::Dir)
}

/// A finished `podman` command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finished {
    pub ok: bool,
    pub stderr: String,
}

/// Runs `podman` subcommands: the real engine through its prefix, or a fake in tests.
pub trait Runner {
    fn podman(&self, args: &[&str], limit: Duration) -> Result<Finished, String>;
}

/// [`Runner`] over a Podman prefix from [`crate::detect::podman_prefixes`]. Blocks.
pub struct PrefixRunner<'a>(pub &'a [OsString]);

impl Runner for PrefixRunner<'_> {
    fn podman(&self, args: &[&str], limit: Duration) -> Result<Finished, String> {
        let ran = crate::detect::run(self.0, args, limit).map_err(|e| e.to_string())?;
        Ok(Finished {
            ok: ran.code == Some(0),
            stderr: if ran.code.is_none() {
                format!("podman {} did not finish in time", args[0])
            } else {
                ran.stderr
            },
        })
    }
}

/// Whether the container `name` is not there, removing it if it is.
pub fn remove_container(runner: &dyn Runner, name: &str) -> bool {
    let args = ["rm", "--force", "--ignore", "--time", "0", name];
    runner.podman(&args, EXISTS_LIMIT).is_ok_and(|ran| ran.ok)
}

/// How the image was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageReady {
    Present,
    /// Downloaded now; the caller says so once.
    Pulled,
}

/// Said when an image is not here and may not be downloaded.
pub const NOT_DOWNLOADED: &str = "Private is on, so the container image was not downloaded";

/// Makes sure `image` is on this computer: `podman image exists`, else one `podman pull`, unless
/// Privado is on (`private`).
pub fn ensure_image(
    runner: &dyn Runner,
    image: &str,
    private: &dyn Fn() -> bool,
) -> Result<ImageReady, String> {
    check_image(image)?;
    if runner.podman(&["image", "exists", image], EXISTS_LIMIT)?.ok {
        return Ok(ImageReady::Present);
    }
    // Asked right before the download, since asking for the image takes a while.
    if private() {
        return Err(NOT_DOWNLOADED.into());
    }
    let pulled = runner.podman(&["pull", "--quiet", image], PULL_LIMIT)?;
    if pulled.ok {
        Ok(ImageReady::Pulled)
    } else {
        let reason = pulled.stderr.trim();
        let tail: String = reason
            .chars()
            .skip(reason.chars().count().saturating_sub(300))
            .collect();
        Err(format!("Could not download {image}: {tail}"))
    }
}

/// Whether the agent workbench's image (`workbench`, a local tag) is on this computer. Only
/// looked for, never built or pulled.
pub fn workbench_built(runner: &dyn Runner, workbench: &str) -> Result<bool, String> {
    Ok(check_image(workbench).is_ok()
        && runner
            .podman(&["image", "exists", workbench], EXISTS_LIMIT)?
            .ok)
}

/// Where the image a task's commands run in came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageKind {
    /// The one the user named in the settings.
    Configured,
    /// The agent workbench's, built on this computer: Node.js, Python, git and the rest of what
    /// the person's code work already uses.
    Workbench,
    /// [`DEFAULT_IMAGE`]: a plain Fedora without build tools, when nothing better is there.
    Plain,
}

/// The image chosen for a task's commands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChosenImage {
    pub image: String,
    pub kind: ImageKind,
    /// Downloaded now; the caller says so once.
    pub pulled: bool,
}

/// The image a task's commands run in: the one the user named; else the agent workbench's
/// image (`workbench`, a local tag) when it is built; else [`DEFAULT_IMAGE`], pulled once if
/// missing ([`ensure_image`]). The workbench image is only looked for, never built or pulled here.
pub fn choose_image(
    runner: &dyn Runner,
    configured: Option<&str>,
    workbench: &str,
    private: &dyn Fn() -> bool,
) -> Result<ChosenImage, String> {
    let (image, kind) = match configured.map(str::trim).filter(|i| !i.is_empty()) {
        Some(image) => (image, ImageKind::Configured),
        None if workbench_built(runner, workbench)? => {
            return Ok(ChosenImage {
                image: workbench.to_string(),
                kind: ImageKind::Workbench,
                pulled: false,
            });
        }
        None => (DEFAULT_IMAGE, ImageKind::Plain),
    };
    let ready = ensure_image(runner, image, private)?;
    Ok(ChosenImage {
        image: image.to_string(),
        kind,
        pulled: ready == ImageReady::Pulled,
    })
}

#[cfg(all(test, target_os = "linux"))]
mod scoped_git_tests;
#[cfg(test)]
mod tests;
