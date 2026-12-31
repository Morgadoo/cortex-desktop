//! What a run sees of this computer under bubblewrap: the programs and system files it needs,
//! read-only, and its own folders.
//!
//! The list is closed. It starts from the system folders of a code task's commands
//! (`cortex_machines::task_shell::SYSTEM`) and adds, each only where it is here: the parts of
//! `/etc` that programs read, the packages of `/opt` that have a program on the `PATH`,
//! Homebrew, and the interpreters. Anything else is absent. Systems lay these out through links
//! (`/usr/local` and `/opt` into `/var` on Fedora Silverblue, everything into `/nix/store` on
//! NixOS), so each path is followed link by link: what it leads to is mounted where it really
//! is, and the links are made again inside.

use std::collections::{BTreeMap, VecDeque};
use std::ffi::{OsStr, OsString};
use std::path::{Component, Path, PathBuf};

use cortex_machines::task_shell;

use super::AgentEnv;
use crate::chat::error::ChatError;

/// The parts of `/etc` a run gets.
const ETC: &[&str] = &[
    // The dynamic linker, and the links that choose between versions of a program.
    "ld.so.cache",
    "ld.so.conf",
    "ld.so.conf.d",
    "alternatives",
    // NixOS keeps all it generates for /etc in the Nix store, behind this link.
    "static",
    // Certificates, with the OpenSSL settings that name them.
    "ssl/certs",
    "ssl/cert.pem",
    "ssl/ca-bundle.pem",
    "ssl/openssl.cnf",
    "ssl/ct_log_list.cnf",
    "pki/ca-trust",
    "pki/java",
    "pki/tls/certs",
    "pki/tls/cert.pem",
    "pki/tls/openssl.cnf",
    "pki/tls/openssl.d",
    "pki/tls/openssl3.cnf",
    "pki/tls/openssl3.d",
    "pki/tls/fips_local.cnf",
    "pki/tls/ct_log_list.cnf",
    "ca-certificates",
    "crypto-policies",
    // Fonts, language and time.
    "fonts",
    "locale.conf",
    "locale.alias",
    "localtime",
    "timezone",
    // The names of users, groups, services and this computer.
    "passwd",
    "group",
    "nsswitch.conf",
    "host.conf",
    "hosts",
    "gai.conf",
    "services",
    "protocols",
    // Which system this is.
    "os-release",
    "lsb-release",
    "debian_version",
    "fedora-release",
    "redhat-release",
    "system-release",
    // Settings some programs do not start without.
    "mime.types",
    "terminfo",
    "inputrc",
    "ImageMagick-6",
    "ImageMagick-7",
    "OpenCL",
    "vulkan",
    "glvnd",
    "egl",
    "java",
    "perl",
    "R",
    "texmf",
    "papersize",
    "libreoffice",
    // The same for tools projects are built with. Maven's `settings.xml` is not here: it can hold
    // passwords.
    "php.ini",
    "php.d",
    "php",
    "maven/m2.conf",
    "maven/logging",
    "ant.conf",
    "ant.d",
    "dotnet",
    "mono",
    "xml",
    "sgml",
    "magic",
];

/// The same, for what carries its version in its name: Debian's Java and Python settings.
const ETC_VERSIONED: &[&str] = &["java-", "python3."];

/// What Git needs of them by itself.
const ETC_FOR_GIT: &[&str] = &[
    "ld.so.cache",
    "ld.so.conf",
    "ld.so.conf.d",
    "alternatives",
    "static",
    "localtime",
    "passwd",
    "group",
    "nsswitch.conf",
];

/// Data of the system's programs outside `/usr`: the font cache, and TeX's formats.
const VAR: &[&str] = &["/var/cache/fontconfig", "/var/lib/texmf"];

/// The parts of a folder programs are installed in (a Python or Node.js, a virtual environment,
/// Conda, Homebrew, a version manager) that hold programs, and not what else is kept there.
const INSTALLED: &[&str] = &[
    "bin",
    "lib",
    "lib64",
    "libexec",
    "include",
    "share",
    "ssl",
    "pyvenv.cfg",
    "conda-meta",
    // Homebrew.
    "Cellar",
    "opt",
    "etc/ca-certificates",
    "etc/openssl@3",
    "etc/fonts",
    // pyenv, nodenv, asdf, mise and Volta.
    "shims",
    "versions",
    "version",
    "installs",
    "plugins",
    "tools",
    "layout.v4",
];

/// What tells such a folder from one that only has a `bin` in it.
const INSTALLATION: &[&str] = &[
    "pyvenv.cfg",
    "conda-meta",
    "Cellar",
    "shims",
    "layout.v4",
    "lib/node_modules",
    "include/node",
];

const HOMEBREW: &str = "/home/linuxbrew/.linuxbrew";

/// The most links followed from one path, as the kernel does.
const MAX_LINKS: usize = 40;

/// The computer the list is made for.
pub(super) struct Host {
    /// Where its files are: `/`, or a test's folder laid out as another system.
    root: PathBuf,
    /// The app's home folder.
    home: Option<PathBuf>,
    /// The folders of the `PATH`.
    path: Vec<PathBuf>,
}

impl Host {
    pub(super) fn here() -> Self {
        Self {
            root: PathBuf::from("/"),
            home: super::dirs_home(),
            path: std::env::var_os("PATH")
                .map(|p| {
                    std::env::split_paths(&p)
                        .filter(|d| d.is_absolute())
                        .collect()
                })
                .unwrap_or_default(),
        }
    }

    /// Where `path` of this computer is for the app.
    fn at(&self, path: &Path) -> PathBuf {
        self.root.join(path.strip_prefix("/").unwrap_or(path))
    }

    fn exists(&self, path: &Path) -> bool {
        self.walk(path).is_some()
    }

    /// Follows `path` one link at a time: the links met on the way and where it ends, which has
    /// no link in it. `None` when it leads nowhere.
    fn walk(&self, path: &Path) -> Option<(Links, PathBuf)> {
        if !path.is_absolute() {
            return None;
        }
        let steps = |p: &Path| {
            p.components()
                .filter(|c| matches!(c, Component::Normal(_) | Component::ParentDir))
                .map(|c| c.as_os_str().to_os_string())
                .collect::<Vec<_>>()
        };
        let mut left: VecDeque<OsString> = steps(path).into();
        let mut real = PathBuf::from("/");
        let mut links = Links::new();
        while let Some(step) = left.pop_front() {
            if step == ".." {
                real.pop();
                continue;
            }
            let next = real.join(&step);
            let meta = std::fs::symlink_metadata(self.at(&next)).ok()?;
            if !meta.file_type().is_symlink() {
                real = next;
                continue;
            }
            if links.len() == MAX_LINKS {
                return None;
            }
            let target = std::fs::read_link(self.at(&next)).ok()?;
            if target.is_absolute() {
                real = PathBuf::from("/");
            }
            for step in steps(&target).into_iter().rev() {
                left.push_front(step);
            }
            links.push((next, target));
        }
        Some((links, real))
    }

    /// The home folders here, as they are on the disk: the app's, and those of the people who
    /// have an account.
    fn homes(&self) -> Vec<PathBuf> {
        let accounts = std::fs::read_to_string(self.at(Path::new("/etc/passwd")));
        let accounts = accounts.unwrap_or_default();
        let people = accounts.lines().filter_map(|line| {
            let fields: Vec<&str> = line.split(':').collect();
            let id: u32 = fields.get(2)?.parse().ok()?;
            // The system's own accounts have a folder such as /usr/bin as their home.
            (1000..65534)
                .contains(&id)
                .then(|| fields.get(5).map(PathBuf::from))
                .flatten()
        });
        let mut homes: Vec<PathBuf> = Vec::new();
        for home in self.home.clone().into_iter().chain(people) {
            if let Some((_, real)) = self.walk(&home) {
                if real.parent().is_some() && !homes.contains(&real) {
                    homes.push(real);
                }
            }
        }
        homes
    }

    /// Whether another disk is mounted at `folder`.
    fn is_mount_point(&self, folder: &Path) -> bool {
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            let device = |p: &Path| std::fs::metadata(self.at(p)).ok().map(|m| m.dev());
            folder
                .parent()
                .is_none_or(|parent| device(parent) != device(folder))
        }
        #[cfg(not(unix))]
        {
            folder.parent().is_none()
        }
    }
}

/// Links, each with where it leads as it is written.
type Links = Vec<(PathBuf, PathBuf)>;

/// The list while it is made.
struct View<'a> {
    host: &'a Host,
    homes: Vec<PathBuf>,
    args: Vec<OsString>,
    /// The folders decided so far, and whether each shows what this computer has there.
    placed: Vec<(PathBuf, bool)>,
    links: BTreeMap<PathBuf, PathBuf>,
}

impl View<'_> {
    /// Whether the run already sees `path`, which has no link in it.
    fn shown(&self, path: &Path) -> bool {
        self.placed
            .iter()
            .filter(|(at, _)| path.starts_with(at))
            .max_by_key(|(at, _)| at.components().count())
            .is_some_and(|(_, shown)| *shown)
    }

    fn mount(&mut self, flag: &str, from: &Path, at: &Path) {
        self.args
            .extend([flag.into(), self.host.at(from).into(), at.into()]);
        self.placed.push((at.to_path_buf(), true));
    }

    fn empty(&mut self, at: &Path) {
        self.args.extend(["--tmpfs".into(), at.into()]);
        self.placed.push((at.to_path_buf(), false));
    }

    /// Shows `path` read-only, by its name here; false when it is not here.
    fn show(&mut self, path: &Path) -> bool {
        let Some((links, real)) = self.host.walk(path) else {
            return false;
        };
        self.links.extend(links);
        if !self.shown(&real) {
            self.mount("--ro-bind", &real, &real);
        }
        true
    }

    /// Shows what `path` leads to under its own name, without what is around it on the disk.
    fn place(&mut self, path: &Path) {
        let (Some((_, real)), Some(parent), Some(name)) =
            (self.host.walk(path), path.parent(), path.file_name())
        else {
            return;
        };
        let Some((links, parent)) = self.host.walk(parent) else {
            return;
        };
        self.links.extend(links);
        let at = parent.join(name);
        if self.shown(&at) {
            return;
        }
        if self.shown(&real) {
            self.links.insert(at, real);
        } else {
            self.mount("--ro-bind", &real, &at);
        }
    }

    /// The system: its folders, the parts of `/etc`, and the packages of `/opt` in use.
    fn system(&mut self, network: bool) -> Result<(), ChatError> {
        self.system_folders()?;
        self.optional_packages();
        self.hide_homes();
        self.settings(ETC);
        let entries = self.host.at(Path::new("/etc")).read_dir();
        for entry in entries.into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if ETC_VERSIONED.iter().any(|start| name.starts_with(start)) {
                self.place(&Path::new("/etc").join(name));
            }
        }
        if network {
            self.place(Path::new("/etc/resolv.conf"));
        }
        for dir in VAR {
            self.show(Path::new(dir));
        }
        Ok(())
    }

    /// The system's folders of programs.
    fn system_folders(&mut self) -> Result<(), ChatError> {
        for (dir, needed) in task_shell::SYSTEM {
            // Only in part, below.
            if matches!(*dir, "/etc" | "/opt") {
                continue;
            }
            if !self.show(Path::new(dir)) && *needed {
                return Err(unavailable(dir));
            }
        }
        // A link out of /usr on Fedora Silverblue and its kin.
        self.show(Path::new("/usr/local"));
        match self.host.exists(Path::new("/etc")) {
            true => Ok(()),
            false => Err(unavailable("/etc")),
        }
    }

    /// These parts of `/etc`.
    fn settings(&mut self, parts: &[&str]) {
        for name in parts {
            self.place(&Path::new("/etc").join(name));
        }
    }

    /// The packages of `/opt` that have a program on the `PATH`, or behind a link there.
    fn optional_packages(&mut self) {
        let Some((links, opt)) = self.host.walk(Path::new("/opt")) else {
            return;
        };
        let mut packages: Vec<PathBuf> = Vec::new();
        let mut used = |path: &Path| {
            if let Some(name) = path.strip_prefix(&opt).ok().and_then(|p| p.iter().next()) {
                let package = opt.join(name);
                if !packages.contains(&package) {
                    packages.push(package);
                }
            }
        };
        for dir in &self.host.path {
            let Some((_, dir)) = self.host.walk(dir) else {
                continue;
            };
            used(&dir);
            let Ok(files) = self.host.at(&dir).read_dir() else {
                continue;
            };
            for file in files.flatten() {
                if file.file_type().is_ok_and(|t| t.is_symlink()) {
                    if let Some((_, real)) = self.host.walk(&dir.join(file.file_name())) {
                        used(&real);
                    }
                }
            }
        }
        if !packages.is_empty() {
            self.links.extend(links);
        }
        for package in packages {
            self.show(&package);
        }
    }

    /// A home folder kept inside a system folder is hidden again.
    fn hide_homes(&mut self) {
        for home in self.homes.clone() {
            let holds_the_system = self.placed.iter().any(|(at, _)| at.starts_with(&home));
            if self.shown(&home) && !holds_the_system {
                self.empty(&home);
            }
        }
    }

    /// Homebrew, when it is on the `PATH`.
    fn homebrew(&mut self) {
        let Some((_, real)) = self.host.walk(Path::new(HOMEBREW)) else {
            return;
        };
        let on_path = self.host.path.iter().any(|d| {
            self.host
                .walk(d)
                .is_some_and(|(_, dir)| dir.starts_with(&real))
        });
        if on_path {
            self.installed(Path::new(HOMEBREW));
        }
    }

    fn installed(&mut self, folder: &Path) {
        for part in INSTALLED {
            self.show(&folder.join(part));
        }
    }

    /// Shows `program` (an interpreter, by its name on the `PATH`) with what it runs from, and
    /// returns the path to start it by.
    fn program(&mut self, program: &Path) -> Result<PathBuf, ChatError> {
        let missing = || unavailable(&program.to_string_lossy());
        let mut next = program.to_path_buf();
        let mut start = None;
        // `python3` can be a link to a link: each may be in an installation of its own, such as
        // a virtual environment and the Python it was made with.
        for _ in 0..MAX_LINKS {
            let (Some(parent), Some(name)) = (next.parent(), next.file_name()) else {
                break;
            };
            let (_, parent) = self.host.walk(parent).ok_or_else(missing)?;
            let file = parent.join(name);
            start.get_or_insert_with(|| file.clone());
            if !self.shown(&file) {
                self.behind(&file);
            }
            match std::fs::read_link(self.host.at(&file)) {
                Ok(target) => next = parent.join(target),
                Err(_) => break,
            }
        }
        let start = start.ok_or_else(missing)?;
        let (links, real) = self.host.walk(&start).ok_or_else(missing)?;
        self.links.extend(links);
        if self.shown(&real) {
            Ok(start)
        } else {
            Err(missing())
        }
    }

    /// Shows what `file`, a program outside the system, runs from: the installation it is in,
    /// or the program alone where its folder holds more than programs.
    fn behind(&mut self, file: &Path) {
        let Some(prefix) = file.parent().and_then(Path::parent) else {
            return;
        };
        if self.is_installation(prefix) {
            self.installed(prefix);
            if let Some(base) = self.base_python(prefix) {
                if base != prefix && self.is_installation(&base) {
                    self.installed(&base);
                }
            }
            return;
        }
        // A link is followed by the caller; its folder is not shown.
        let is_link = |p: &Path| {
            std::fs::symlink_metadata(self.host.at(p)).is_ok_and(|m| m.file_type().is_symlink())
        };
        if !is_link(file) {
            self.show(file);
        }
        for library in self.standard_libraries(prefix) {
            self.show(&library);
        }
        // Node.js unpacked among the user's own programs, with the npm it brings.
        if file.file_name() == Some(OsStr::new("node")) {
            for part in ["lib/node_modules", "bin/npm", "bin/npx"] {
                self.show(&prefix.join(part));
            }
        }
    }

    /// Whether `folder` is one that programs were installed in, and not the home folder, one
    /// above it, `~/.local` or a whole disk.
    fn is_installation(&self, folder: &Path) -> bool {
        let personal = self
            .homes
            .iter()
            .any(|home| home.starts_with(folder) || folder == home.join(".local"));
        !personal
            && !self.host.is_mount_point(folder)
            && (INSTALLATION
                .iter()
                .any(|mark| self.host.exists(&folder.join(mark)))
                || !self.standard_libraries(folder).is_empty())
    }

    /// The Python standard libraries installed in `folder`.
    fn standard_libraries(&self, folder: &Path) -> Vec<PathBuf> {
        let mut found = Vec::new();
        for lib in ["lib", "lib64"].map(|l| folder.join(l)) {
            let Ok(entries) = self.host.at(&lib).read_dir() else {
                continue;
            };
            for entry in entries.flatten() {
                let library = lib.join(entry.file_name());
                if entry.file_name().to_string_lossy().starts_with("python")
                    && self.host.exists(&library.join("os.py"))
                {
                    found.push(library);
                }
            }
        }
        found
    }

    /// The installation a virtual environment was made with, from its `pyvenv.cfg`.
    fn base_python(&self, environment: &Path) -> Option<PathBuf> {
        let config = std::fs::read_to_string(self.host.at(&environment.join("pyvenv.cfg"))).ok()?;
        let bin = config.lines().find_map(|line| {
            let (key, value) = line.split_once('=')?;
            (key.trim() == "home").then(|| PathBuf::from(value.trim()))
        })?;
        let (_, bin) = self.host.walk(&bin)?;
        let base = bin.parent()?.to_path_buf();
        (!self.shown(&base)).then_some(base)
    }

    /// The links that lead a folder of the `PATH` to where its programs are shown.
    fn links_on_the_path(&mut self) {
        for dir in &self.host.path {
            if let Some((links, real)) = self.host.walk(dir) {
                if self.shown(&real) {
                    self.links.extend(links);
                }
            }
        }
    }

    /// A folder of the run's own, writable.
    fn own(&mut self, folder: &Path) -> Result<(), ChatError> {
        let (links, real) = self
            .host
            .walk(folder)
            .ok_or_else(|| unavailable(&folder.to_string_lossy()))?;
        self.links.extend(links);
        self.mount("--bind", &real, &real);
        Ok(())
    }

    /// The finished arguments. The links go in last, but never inside a folder of this
    /// computer: there they already are.
    fn finish(mut self) -> Vec<OsString> {
        let links = std::mem::take(&mut self.links);
        for (link, target) in links {
            let elsewhere = ["/dev", "/proc", "/run/user"]
                .iter()
                .any(|dir| link.starts_with(dir));
            if !elsewhere && !self.shown(&link) {
                self.args
                    .extend(["--symlink".into(), target.into(), link.into()]);
            }
        }
        // The folders made for the mounts to sit in, and the empty /run, do not change.
        for dir in ["/run", "/"] {
            self.args.extend(["--remount-ro".into(), dir.into()]);
        }
        self.args
    }
}

fn unavailable(what: &str) -> ChatError {
    ChatError::Invalid(format!(
        "The sandbox could not be prepared ({what} is missing), so the code was not run."
    ))
}

fn view(host: &Host) -> View<'_> {
    view_with(host, &[("--dev", "/dev"), ("--proc", "/proc")])
}

/// The start of a view: the `devices`, and scratch space of its own.
fn view_with<'a>(host: &'a Host, devices: &[(&str, &str)]) -> View<'a> {
    let mut view = View {
        host,
        homes: host.homes(),
        args: Vec::new(),
        placed: Vec::new(),
        links: BTreeMap::new(),
    };
    for (flag, at) in devices {
        view.args.extend([flag.into(), at.into()]);
        view.placed.push((at.into(), false));
    }
    // Nothing of the real /run is there, where the sockets of the system's services and of the
    // user's session are.
    for at in ["/tmp", "/var/tmp", "/run"] {
        view.empty(Path::new(at));
    }
    view.args.extend(["--dir".into(), "/run/user".into()]);
    view
}

/// The mounts every run has, for asking bubblewrap whether it can make them here.
pub(super) fn probe(host: &Host) -> Result<Vec<OsString>, ChatError> {
    let mut view = view(host);
    view.system(true)?;
    // And whether it takes a file that is open, as Git's settings are given (here from its input).
    let mut args = view.finish();
    args.extend(["--ro-bind-data", "0", "/tmp/settings"].map(OsString::from));
    Ok(args)
}

/// The mounts of a command in a folder (a code task, a chat's Code folder, a renderer), which
/// `cortex_machines::task_shell::bwrap_args` completes with that folder: the same system as a
/// run's, with the programs of the `PATH`. An error means the command must not start.
pub(crate) fn command_mounts() -> Result<Vec<OsString>, ChatError> {
    let host = Host::here();
    let mut view = view(&host);
    view.system(false)?;
    view.homebrew();
    view.links_on_the_path();
    Ok(view.finish())
}

/// The mounts of the app's own Git over a folder (see `crate::chat::code`), which it completes
/// with that folder: the system, `git`, and the `others` that the person's filters name.
/// Git starts often, so this looks for nothing in `/opt` but those. No `/proc`, which shows a
/// program from outside itself. An error means that `git` cannot be shown.
#[cfg(target_os = "linux")]
pub(in crate::chat) fn git_mounts(git: &Path, others: &[PathBuf]) -> Result<Mounts, ChatError> {
    let host = Host::here();
    let mut view = view_with(&host, &[("--dev", "/dev")]);
    view.system_folders()?;
    view.hide_homes();
    view.settings(if others.is_empty() { ETC_FOR_GIT } else { ETC });
    view.homebrew();
    let program = view.program(git)?;
    for other in others {
        // One that cannot be shown is absent: a filter that needs it fails, and says so.
        let _ = view.program(other);
    }
    view.links_on_the_path();
    Ok(Mounts {
        args: view.finish(),
        program,
    })
}

/// What one run sees.
pub(in crate::chat) struct Mounts {
    pub(in crate::chat) args: Vec<OsString>,
    /// The path the program starts by.
    pub(in crate::chat) program: PathBuf,
}

/// The mounts of a run of `program` in `dir`, with the agent's home when it has one.
/// `interpreters` are the others here, which a shell script may call. An error means the run
/// must not start.
pub(super) fn for_run(
    host: &Host,
    program: &Path,
    interpreters: &[&Path],
    dir: &Path,
    env: Option<&AgentEnv>,
) -> Result<Mounts, ChatError> {
    let mut view = view(host);
    view.system(env.is_some_and(|e| e.network))?;
    view.homebrew();
    let program = view.program(program)?;
    for other in interpreters {
        // One that cannot be shown is absent, as one that is not installed.
        let _ = view.program(other);
    }
    view.links_on_the_path();
    view.own(dir)?;
    if let Some(env) = env {
        view.own(&env.home)?;
    }
    Ok(Mounts {
        args: view.finish(),
        program,
    })
}

#[cfg(all(test, target_os = "linux"))]
#[path = "mounts_tests.rs"]
mod tests;
