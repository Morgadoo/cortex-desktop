//! What Git sees when it runs in a folder's view: which repository it is, the settings that go
//! with it, and the bubblewrap command.

use std::ffi::{OsStr, OsString};
use std::io::{self, Seek as _, Write as _};
use std::os::fd::{AsRawFd, OwnedFd};
use std::path::{Path, PathBuf};
use std::process::Command;

use cortex_machines::task_shell::{self, Setting};

use super::{Bubblewrap, Run, Text, UNCONFINED};
use crate::chat::error::ChatError;
use crate::chat::sandbox;
use crate::chat::toolkit::code::worktrees;
use crate::support::child::with_open_files;
use crate::support::folder::{Folder, Held};

/// The folder inside, which cannot be listed, that holds the Git folder under a name of its own
/// for each run: no link in the person's folder can name it.
const HIDDEN: &str = "/git";
/// What separates Git from the rest of the computer, besides what it sees.
const ISOLATION: [&str; 7] = [
    "--unshare-all",
    "--unshare-user",
    "--disable-userns",
    "--die-with-parent",
    "--new-session",
    "--cap-drop",
    "ALL",
];
/// Of the app's environment, what Git and the person's filters may need.
const ENVIRONMENT: &[&str] = &[
    "PATH",
    "HOME",
    "USER",
    "LOGNAME",
    "TZ",
    "LANG",
    "LANGUAGE",
    "LC_ALL",
    "LC_CTYPE",
    "LC_COLLATE",
    "LC_MESSAGES",
];
/// The settings that go with Git into the folder: how files are read, written and compared.
/// Never those that can hold a secret (`url`, `http`, `credential`, `remote`).
const SECTIONS: &[&str] = &[
    "add", "diff", "feature", "filter", "i18n", "index", "status",
];
const SETTINGS: &[&str] = &[
    "core.abbrev",
    "core.autocrlf",
    "core.bigfilethreshold",
    "core.checkroundtripencoding",
    "core.checkstat",
    "core.compression",
    "core.eol",
    "core.filemode",
    "core.fsync",
    "core.fsyncmethod",
    "core.ignorecase",
    "core.logallrefupdates",
    "core.loosecompression",
    "core.precomposeunicode",
    "core.preloadindex",
    "core.protecthfs",
    "core.protectntfs",
    "core.quotepath",
    "core.safecrlf",
    "core.sharedrepository",
    "core.sparsecheckout",
    "core.sparsecheckoutcone",
    "core.symlinks",
    "core.trustctime",
    "core.untrackedcache",
    "core.whitespace",
    "merge.autostash",
    "safe.directory",
    "user.email",
    "user.name",
];
/// How a repository can be stored inside its own Git folder (`extensions`).
const STORED: &str = "compatobjectformat objectformat partialclone preciousobjects refstorage \
                      relativeworktrees submodulepathconfig worktreeconfig";
/// The attributes this computer gives to every repository.
const SYSTEM_ATTRIBUTES: &str = "/etc/gitattributes";
/// Makes what Git asks of each submodule (`n`, then a Git folder and its commit for each), and
/// starts the rest as Git: their own Git folders are not shown.
const STAND_INS: &str = r#"n=$1; shift
while [ "$n" -gt 0 ]; do
  mkdir -p "$1/objects" "$1/refs" && printf '%s\n' "$2" > "$1/HEAD" || exit 128
  shift 2; n=$((n - 1))
done
exec "$@""#;
/// What a shell command can start with that is no program.
const SHELL_WORDS: &[&str] = &[
    ".", "case", "cd", "command", "eval", "exec", "export", "for", "if", "read", "set", "trap",
    "umask", "unset", "until", "while",
];
/// How deep the names of submodules go (`modules/vendor/lib`), and repositories that lend
/// objects to others.
const DEPTH: usize = 6;

/// The repository of a folder.
pub(super) struct Repository {
    /// The folder asked for, and the top of its files.
    dir: PathBuf,
    top: PathBuf,
    /// The Git folder of this checkout, and the one it shares with the repository's others.
    own: PathBuf,
    shared: PathBuf,
    /// The files and the shared Git folder, open: what is shown is in these, whatever has their
    /// names by then.
    files: Folder,
    git: Folder,
    settings: Vec<Setting>,
}

impl Repository {
    /// The repository that `run` is for.
    pub(super) fn of(run: &Run<'_>) -> Result<Self, ChatError> {
        let ui_text = run.ui_text;
        let unread = || ChatError::Invalid(Notes::new(ui_text).unread);
        let dir = run.dir.canonicalize().map_err(ChatError::internal)?;
        let asked = [
            "rev-parse",
            "--path-format=absolute",
            "--show-toplevel",
            "--git-dir",
            "--git-common-dir",
        ];
        // Two questions at once, as each is a start of Git.
        let (places, settings) = std::thread::scope(|scope| {
            let places = scope.spawn(|| worktrees::run(&dir, &asked, &[]));
            let settings = task_shell::settings(&dir);
            (places.join(), settings)
        });
        let places = places.map_err(|_| unread())??;
        let real = |path: &str| Path::new(path).canonicalize().map_err(ChatError::internal);
        let [top, own, shared] = places.lines().collect::<Vec<_>>()[..] else {
            return Err(unread());
        };
        let (top, own, shared) = (real(top)?, real(own)?, real(shared)?);
        let settings = settings.ok_or_else(unread)?;
        let open = |path: &Path| Folder::open(path).map_err(ChatError::internal);
        Ok(Self {
            files: open(&top)?,
            git: open(&shared)?,
            dir,
            top,
            own,
            shared,
            settings,
        })
    }

    /// Whether the repository's files may go through a filter.
    pub(super) fn filters(&self) -> bool {
        self.settings.iter().any(|s| s.key.starts_with("filter."))
    }

    /// The Git of `run` in this folder's view, once for each of `files` when given, or `None`
    /// where the plain Git is right: the person said so for this repository, or this computer's
    /// Git cannot be shown.
    pub(super) fn git(
        &self,
        bwrap: Bubblewrap,
        run: &Run<'_>,
        files: Option<&[&str]>,
    ) -> Result<Option<Command>, ChatError> {
        let Some(program) = sandbox::find_program("git").filter(|_| !self.unconfined()) else {
            return Ok(None);
        };
        let Ok(view) = sandbox::git_mounts(&program, &self.programs()) else {
            return Ok(None);
        };
        let verb = run.args[0];
        let known = Some(&self.settings[..]);
        let git = task_shell::worktree_git_knowing(&self.dir, run.args, run.base, known, &[]);
        self.is_whole(run.ui_text)?;
        // Another place to store in, or signatures: the person's program needs their keys.
        let elsewhere = |s: &&Setting| {
            let name = s.key.strip_prefix("extensions.").filter(|_| !s.theirs);
            name.is_some_and(|n| !STORED.split(' ').any(|it| it == n) || s.value.contains(':'))
        };
        // The person's own value comes before the repository's.
        let set = &self.settings;
        let signed = |s: &&Setting| verb == "merge" && s.key == "merge.verifysignatures";
        let signed = set.iter().filter(signed).max_by_key(|s| s.theirs);
        let off = |s: &Setting| ["", "false", "no", "off", "0"].contains(&&*s.value.to_lowercase());
        let named = set.iter().find(elsewhere).or(signed.filter(|s| !off(s)));
        let flag = run.args.iter().find(|arg| **arg == "--verify-signatures");
        if let Some(name) = named.map(|s| &*s.key).or(flag.copied()) {
            let notes = Notes::new(run.ui_text);
            return Err(self.needs_more(&notes.setting, Path::new(name), &notes));
        }
        let lfs = self
            .settings
            .iter()
            .any(|s| s.key.starts_with("filter.lfs."));
        if verb == "add" && lfs && self.own != self.shared {
            // Git LFS makes its folder with the first object, here where it may not.
            let _ = self.git.make_folders(Path::new("lfs"));
        }
        let hidden = Path::new(HIDDEN).join(uuid::Uuid::new_v4().simple().to_string());
        let mut mounts = Mounts::new(bwrap.mounts_open);
        self.show_files(&mut mounts, matches!(verb, "checkout-index" | "merge"))?;
        mounts.add(["--perms", "0111", "--dir", HIDDEN]);
        self.show_git(&mut mounts, &hidden, verb)?;
        let modules = self.modules()?;
        if !modules.is_empty() && !self.own.starts_with(&self.top) {
            mounts.add([OsStr::new("--tmpfs"), self.own.join("modules").as_ref()]);
        }
        let lent = self.lent(&mut mounts, &hidden)?;
        let ignore = self.ignore_file(&mut mounts, &hidden, run.ui_text)?;

        let mut flags: Vec<OsString> = ISOLATION.map(OsString::from).to_vec();
        flags.extend(view.args);
        task_shell::add_mounts(&mut flags, mounts.args);
        let mut command = Command::new(bwrap.program);
        with_open_files(&mut command, mounts.files);
        command.args(flags).arg("--chdir").arg(&self.dir).arg("--");
        if !modules.is_empty() {
            command.args(["sh", "-c", STAND_INS, "sh"]);
            command.arg(modules.len().to_string());
            for (module, head) in &modules {
                command.arg(module).arg(head);
            }
        }
        let whole: Vec<&OsStr> = [view.program.as_os_str()]
            .into_iter()
            .chain(git.get_args())
            .collect();
        match files {
            None => command.args(whole),
            Some(files) => command
                .args(["sh", "-c"])
                .arg(each(&whole))
                .arg("sh")
                .args(files),
        };
        self.environment(&mut command, &git, run, &hidden)?;
        if !lent.is_empty() {
            command.env(
                "GIT_ALTERNATE_OBJECT_DIRECTORIES",
                lent.join(OsStr::new(":")),
            );
        }
        self.tell(&mut command, &git, verb, ignore);
        Ok(Some(command))
    }

    /// Gives `command` the environment of `git`, for the Git folder at `hidden`.
    fn environment(
        &self,
        command: &mut Command,
        git: &Command,
        run: &Run<'_>,
        hidden: &Path,
    ) -> Result<(), ChatError> {
        command.env_clear();
        for name in ENVIRONMENT {
            if let Some(value) = std::env::var_os(name) {
                command.env(name, value);
            }
        }
        for (name, value) in git.get_envs() {
            if let Some(value) = value {
                command.env(name, value);
            }
        }
        command
            .env("GIT_DIR", self.at(&self.own, hidden)?)
            .env("GIT_WORK_TREE", &self.top)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            // There is no network to fetch a missing object with.
            .env("GIT_NO_LAZY_FETCH", "1");
        for (name, value) in run.env {
            // The app's own index is in the Git folder.
            if *name != "GIT_INDEX_FILE" {
                command.env(name, value);
                continue;
            }
            let index = Path::new(value);
            let folder = index.parent().and_then(|p| p.canonicalize().ok());
            let (Some(folder), Some(file)) = (folder, index.file_name()) else {
                return Err(ChatError::internal("the index has no folder"));
            };
            command.env(name, self.at(&folder, hidden)?.join(file));
        }
        Ok(())
    }

    /// Where `path`, in the Git folder, is when that is at `hidden`.
    fn at(&self, path: &Path, hidden: &Path) -> Result<PathBuf, ChatError> {
        let rest = path
            .strip_prefix(&self.shared)
            .map_err(ChatError::internal)?;
        Ok(hidden.components().chain(rest.components()).collect())
    }

    /// Shows the person's files, for reading unless `write`; a Git folder among them is not
    /// shown.
    fn show_files(&self, mounts: &mut Mounts, write: bool) -> Result<(), ChatError> {
        mounts.show(write, self.files.hold(Path::new("")), &self.top, &self.top)?;
        let git = self.top.join(".git");
        if self.shared.starts_with(&self.top) {
            mounts.add([OsStr::new("--tmpfs"), self.shared.as_ref()]);
        } else if git.is_file() {
            mounts.show(false, self.files.hold(Path::new(".git")), &git, &git)?;
        }
        let attributes = SYSTEM_ATTRIBUTES;
        mounts.add(["--ro-bind-try", attributes, attributes]);
        Ok(())
    }

    /// Shows the Git folder at `hidden`: writable is what `verb` writes, and never what tells Git
    /// where its parts are, how to work and which hooks to run.
    fn show_git(&self, mounts: &mut Mounts, hidden: &Path, verb: &str) -> Result<(), ChatError> {
        let real_folder = |p: &Path| std::fs::symlink_metadata(p).is_ok_and(|m| m.is_dir());
        let mut show = |write: bool, real: &Path| match real.strip_prefix(&self.shared) {
            Ok(rest) => mounts.show(write, self.git.hold(rest), real, &hidden.join(rest)),
            Err(_) => Ok(()),
        };
        if self.own == self.shared {
            // The index is replaced in it, so the folder itself has to be writable.
            show(true, &self.shared)?;
        } else {
            show(false, &self.shared)?;
            let refs: &[&str] = match verb {
                "merge" => &["refs", "logs", "reftable"],
                _ => &[],
            };
            for part in ["objects", "lfs"].iter().chain(refs) {
                let part = self.shared.join(part);
                if real_folder(&part) {
                    show(true, &part)?;
                }
            }
            show(true, &self.own)?;
        }
        for file in ["commondir", "gitdir", "config.worktree"] {
            for folder in [&self.own, &self.shared] {
                if folder.join(file).is_file() {
                    show(false, &folder.join(file))?;
                }
            }
        }
        // Git is told the settings. Its own files could bring others here, where the Git folder is
        // at another place: of them it gets how the repository is stored.
        let mut config = tempfile::tempfile().map_err(ChatError::internal)?;
        for Setting { key, value, .. } in self.settings.iter().filter(|s| !s.theirs) {
            let (section, name) = key.split_once('.').unwrap_or_default();
            let stored = section == "extensions" && name != "worktreeconfig";
            if stored || name == "repositoryformatversion" {
                writeln!(config, "[{section}]\n{name} = {value:?}").map_err(ChatError::internal)?;
            }
        }
        config.rewind().map_err(ChatError::internal)?;
        mounts.add(["--ro-bind-data", &config.as_raw_fd().to_string()]);
        mounts.add([hidden.join("config")]);
        mounts.files.push(config.into());
        let hooks = self.shared.join("hooks");
        if self.own == self.shared && !hooks.is_symlink() {
            mounts.add([OsStr::new("--tmpfs"), hidden.join("hooks").as_ref()]);
        }
        Ok(())
    }

    /// The programs of the filters that Git starts here: the person's, and Git LFS.
    fn programs(&self) -> Vec<PathBuf> {
        let mut found = Vec::new();
        for setting in self.settings.iter().filter(|s| is_program(s)) {
            if !setting.theirs {
                if setting.key.starts_with("filter.lfs.") {
                    found.extend(sandbox::find_program("git-lfs"));
                }
                continue;
            }
            let words = words(&setting.value);
            if let ["git", verb, ..] = words[..] {
                found.extend(sandbox::find_program(&format!("git-{verb}")));
            }
            for word in words {
                if !word.contains('/') {
                    found.extend(sandbox::find_program(word));
                } else if runs(&expanded(word)) {
                    found.push(expanded(word));
                }
            }
        }
        found.sort();
        found.dedup();
        found
    }

    /// Refuses a repository with parts that are not in its folder: they would be missing here.
    fn is_whole(&self, ui_text: Text<'_>) -> Result<(), ChatError> {
        let git = self.top.join(".git");
        // A file there says where the Git folder is.
        let named = match std::fs::read_to_string(&git) {
            Ok(said) => self
                .top
                .join(said.trim().trim_start_matches("gitdir:").trim()),
            Err(_) => git,
        };
        if !named.canonicalize().is_ok_and(|real| real == self.own) {
            let notes = Notes::new(ui_text);
            return Err(self.needs_more(&notes.files, &self.top, &notes));
        }
        let parts = [&self.shared, &self.shared.join("info"), &self.own].map(|dir| dir.read_dir());
        let elsewhere = parts
            .into_iter()
            .flatten()
            .flatten()
            .flatten()
            .find(|part| {
                let path = part.path();
                part.file_name() != "hooks"
                    && path.is_symlink()
                    && path
                        .canonicalize()
                        .is_ok_and(|real| !real.starts_with(&self.shared))
            });
        let elsewhere = match self.own.starts_with(&self.shared) {
            true => elsewhere.map(|part| part.path()),
            false => Some(self.shared.clone()),
        };
        if let Some(part) = elsewhere {
            let notes = Notes::new(ui_text);
            return Err(self.needs_more(&notes.link, &part, &notes));
        }
        Ok(())
    }

    /// The submodules checked out here, by the path of their Git folder, with the commit each is
    /// at: all that Git asks of them.
    fn modules(&self) -> Result<Vec<(PathBuf, String)>, ChatError> {
        let mut found = Vec::new();
        let folder = self.own.join("modules");
        if !folder.is_dir() {
            return Ok(found);
        }
        let mut left = vec![(folder, 0)];
        while let Some((folder, depth)) = left.pop() {
            for entry in folder.read_dir().into_iter().flatten().flatten() {
                if !entry.file_type().is_ok_and(|t| t.is_dir()) {
                    continue;
                }
                let path = entry.path();
                let Ok(head) = std::fs::read_to_string(path.join("HEAD")) else {
                    if depth < DEPTH {
                        left.push((path, depth + 1));
                    }
                    continue;
                };
                let head = head.trim();
                if head.bytes().all(|b| b.is_ascii_hexdigit()) {
                    found.push((path, head.to_string()));
                    continue;
                }
                let out = task_shell::git_of(&path, "rev-parse")
                    .args(["rev-parse", "--verify", "--quiet", "HEAD^{commit}"])
                    .output()
                    .map_err(ChatError::internal)?;
                // One with no commit yet has nothing to stage.
                if out.status.success() {
                    let head = String::from_utf8_lossy(&out.stdout).trim().to_string();
                    found.push((path, head));
                }
            }
        }
        Ok(found)
    }

    /// Shows the objects of the repositories this one borrows from; their paths inside.
    fn lent(&self, mounts: &mut Mounts, hidden: &Path) -> Result<Vec<OsString>, ChatError> {
        let mut found: Vec<PathBuf> = Vec::new();
        let mut left = vec![(self.shared.join("objects"), 0)];
        while let Some((objects, depth)) = left.pop() {
            let list = std::fs::read_to_string(objects.join("info/alternates")).unwrap_or_default();
            for line in list
                .lines()
                .filter(|l| !l.is_empty() && !l.starts_with('#'))
            {
                let Ok(real) = objects.join(line).canonicalize() else {
                    continue;
                };
                let known = real.starts_with(&self.shared) || found.contains(&real);
                if !known && depth < DEPTH {
                    found.push(real.clone());
                    left.push((real, depth + 1));
                }
            }
        }
        if !found.is_empty() {
            // The list of them has their paths here, which Git would only miss.
            let list = hidden.join("objects/info");
            mounts.add([OsStr::new("--tmpfs"), list.as_ref()]);
        }
        let mut inside = Vec::new();
        for (n, objects) in found.iter().enumerate() {
            let mut at = hidden.as_os_str().to_os_string();
            at.push(format!("-objects-{n}"));
            mounts.show(false, held(objects), objects, Path::new(&at))?;
            inside.push(at);
        }
        Ok(inside)
    }

    /// Shows the person's file of names to ignore, which may be anywhere; its path inside.
    fn ignore_file(
        &self,
        mounts: &mut Mounts,
        hidden: &Path,
        ui_text: Text<'_>,
    ) -> Result<Option<OsString>, ChatError> {
        let set = self
            .settings
            .iter()
            .rev()
            .find(|s| s.key == "core.excludesfile");
        let file = match set {
            Some(setting) => self.top.join(expanded(&setting.value)),
            // Tests never read the settings of whoever runs them.
            None if cfg!(any(test, feature = "test-utils")) => return Ok(None),
            None => std::env::var_os("XDG_CONFIG_HOME")
                .map_or_else(|| expanded("~/.config"), PathBuf::from)
                .join("git/ignore"),
        };
        let Some(real) = file.canonicalize().ok().filter(|f| f.is_file()) else {
            return Ok(None);
        };
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        if set.is_some_and(|s| !s.theirs) && !(name.contains("ignore") || name.contains("exclude"))
        {
            let notes = Notes::new(ui_text);
            return Err(self.needs_more(&notes.ignored, &file, &notes));
        }
        let mut at = hidden.as_os_str().to_os_string();
        at.push("-ignore");
        mounts.show(false, held(&real), &real, Path::new(&at))?;
        Ok(Some(at))
    }

    /// Tells `command` the settings that go in, and then what the plain `git` was told, which
    /// comes last as it does there.
    fn tell(&self, command: &mut Command, git: &Command, verb: &str, ignore: Option<OsString>) {
        let goes = |s: &&Setting| {
            let section = s.key.split('.').next().unwrap_or_default();
            let named = SETTINGS.contains(&s.key.as_str()) || SECTIONS.contains(&section);
            // Git takes this one only from the person.
            named && (s.theirs || section != "safe")
        };
        let mut told: Vec<_> = self
            .settings
            .iter()
            .filter(goes)
            .map(Setting::raw)
            .collect();
        // Upkeep would be cut off when this run ends.
        told.push(("maintenance.auto".into(), "false".into()));
        told.extend(ignore.map(|file| ("core.excludesfile".into(), file)));
        if !matches!(verb, "status" | "diff" | "diff-index") {
            // Where one cannot do its part here, Git would store or write the file without it.
            let required = self.present_filters();
            told.extend(required.map(|name| (format!("{name}.required").into(), "true".into())));
        }
        let of = |name: String| {
            let mut given = git.get_envs();
            given.find_map(|(key, value)| value.filter(|_| *key == *name))
        };
        let last = of("GIT_CONFIG_COUNT".into())
            .and_then(|n| n.to_str()?.parse::<usize>().ok())
            .unwrap_or(0);
        // Those before are of the app's own environment, which `settings` has.
        told.extend((0..last).filter_map(|n| {
            let key = of(format!("GIT_CONFIG_KEY_{n}"))?;
            let value = of(format!("GIT_CONFIG_VALUE_{n}"))?;
            Some((key.to_os_string(), value.to_os_string()))
        }));
        command.env("GIT_CONFIG_COUNT", told.len().to_string());
        for (n, (key, value)) in told.into_iter().enumerate() {
            command.env(format!("GIT_CONFIG_KEY_{n}"), key);
            command.env(format!("GIT_CONFIG_VALUE_{n}"), value);
        }
    }

    /// The person's filters (`filter.<name>`) that would run on this computer: not one whose
    /// program is known to be missing.
    fn present_filters(&self) -> impl Iterator<Item = &str> {
        self.settings
            .iter()
            .filter(|s| s.theirs && is_program(s) && !is_missing(&s.value))
            .filter_map(|s| s.key.rsplit_once('.').map(|(name, _)| name))
    }

    /// The path that names this repository to the person: its main checkout.
    fn name(&self) -> &Path {
        match self.shared.parent() {
            Some(checkout) if self.shared.ends_with(".git") => checkout,
            _ => &self.shared,
        }
    }

    /// Whether the person lets the Git of this repository use the whole computer.
    pub(super) fn unconfined(&self) -> bool {
        self.settings
            .iter()
            .filter(|s| s.theirs && s.key == UNCONFINED)
            .any(|s| {
                s.value == "*"
                    || expanded(&s.value)
                        .canonicalize()
                        .is_ok_and(|p| p == self.name())
            })
    }

    /// How the person lets it.
    pub(super) fn way_out(&self, notes: &Notes) -> String {
        let command = format!(
            "git config --global --add {UNCONFINED} '{}'",
            self.name().display().to_string().replace('\'', r"'\''")
        );
        notes.way_out.replace("{0}", &command)
    }

    fn needs_more(&self, what: &str, name: &Path, notes: &Notes) -> ChatError {
        let what = what.replace("{0}", &name.to_string_lossy());
        ChatError::Invalid(format!("{what} {}", self.way_out(notes)))
    }
}

/// What the person is told about a repository, in one language. A name stands where its end can
/// be told, so that the same text can be put in another language later.
pub(super) struct Notes {
    unread: String,
    files: String,
    link: String,
    ignored: String,
    pub(super) setting: String,
    way_out: String,
}

impl Notes {
    pub(super) fn new(ui_text: Text<'_>) -> Self {
        Self {
            unread: ui_text("Git’s answer about this folder could not be read."),
            files: ui_text("This repository keeps its files in {0}, which is another folder."),
            link: ui_text("In this repository’s Git folder, {0} is a link to another place."),
            ignored: ui_text("This repository takes {0} for its list of ignored files."),
            setting: ui_text("Git here cannot follow the setting {0}, which needs more than this repository’s own files or which Cortex does not know."),
            way_out: ui_text("Here Git sees only the files of this repository. To let it use the whole computer for this one, run this once in a terminal: {0}"),
        }
    }

    pub(super) fn all(self) -> [String; 6] {
        [
            self.unread,
            self.files,
            self.link,
            self.ignored,
            self.setting,
            self.way_out,
        ]
    }

    /// The line of `said` that has the way out.
    pub(super) fn told<'a>(&self, said: &'a str) -> Option<&'a str> {
        let (head, _) = self.way_out.split_once("{0}")?;
        said.lines().find(|line| line.contains(head))
    }
}

/// Bubblewrap's arguments that show the files and the Git folder, and what it has to find open for
/// them, each under its number.
struct Mounts {
    args: Vec<OsString>,
    files: Vec<OwnedFd>,
    /// Whether it mounts what it is given open.
    open: bool,
}

impl Mounts {
    fn new(open: bool) -> Self {
        Self {
            args: Vec::new(),
            files: Vec::new(),
            open,
        }
    }

    /// Shows what is `held` at the path `at`; where bubblewrap cannot take it open, by its `path`.
    fn show(
        &mut self,
        write: bool,
        held: io::Result<Held>,
        path: &Path,
        at: &Path,
    ) -> Result<(), ChatError> {
        let held = held.map_err(ChatError::internal)?;
        let Some(file) = held.into_open().filter(|_| self.open) else {
            let flag = if write { "--bind" } else { "--ro-bind" };
            self.add([OsStr::new(flag), path.as_ref(), at.as_ref()]);
            return Ok(());
        };
        let flag = if write { "--bind-fd" } else { "--ro-bind-fd" };
        self.add([flag, &file.as_raw_fd().to_string()]);
        self.add([at]);
        self.files.push(file);
        Ok(())
    }

    fn add<const N: usize>(&mut self, args: [impl AsRef<OsStr>; N]) {
        self.args
            .extend(args.iter().map(|a| a.as_ref().to_os_string()));
    }
}

/// The file or folder at `real`, a canonical path.
fn held(real: &Path) -> io::Result<Held> {
    Folder::open(real)?.hold(Path::new(""))
}

/// Whether `setting` is a program of a filter.
fn is_program(setting: &Setting) -> bool {
    setting.key.starts_with("filter.")
        && [".clean", ".smudge", ".process"]
            .iter()
            .any(|end| setting.key.ends_with(end))
}

/// Whether `path` is a program. Nothing else that a filter names is shown, as a key: a link in the
/// folder could name it too.
fn runs(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    path.metadata()
        .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

/// Whether the program that `command` starts with is not on this computer; false when only a
/// shell can tell.
fn is_missing(command: &str) -> bool {
    let Some(first) = command.split_whitespace().next() else {
        return true;
    };
    let plain = |c: char| c.is_ascii_alphanumeric() || "._+-/~".contains(c);
    if !first.chars().all(plain) || SHELL_WORDS.contains(&first) {
        return false;
    }
    match first.contains('/') {
        true => !runs(&expanded(first)),
        false => sandbox::find_program(first).is_none(),
    }
}

/// The words of a shell command, without what separates them.
fn words(command: &str) -> Vec<&str> {
    command
        .split(|c: char| c.is_whitespace() || "'\"`;|&()".contains(c))
        .filter(|word| !word.is_empty())
        .collect()
}

/// The script that runs `git` with each of its arguments. An answer of 1 is a difference, and a
/// file that is gone by then has none.
fn each(git: &[&OsStr]) -> OsString {
    use std::os::unix::ffi::{OsStrExt, OsStringExt};
    let mut script = b"for file; do ".to_vec();
    for arg in git {
        script.push(b'\'');
        for byte in arg.as_bytes() {
            match byte {
                b'\'' => script.extend(b"'\\''"),
                other => script.push(*other),
            }
        }
        script.extend(b"' ");
    }
    script.extend(
        br#""$file"; answer=$?
[ "$answer" -le 1 ] || { [ ! -e "$file" ] && [ ! -L "$file" ]; } || exit "$answer"; done"#,
    );
    OsString::from_vec(script)
}

/// `path` with the home folder in place of its `~`.
fn expanded(path: &str) -> PathBuf {
    match (path.strip_prefix("~/"), std::env::var_os("HOME")) {
        (Some(rest), Some(home)) => Path::new(&home).join(rest),
        _ => PathBuf::from(path),
    }
}
