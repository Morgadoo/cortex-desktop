//! Which programs the app's own Git may start.
//!
//! A repository's settings can name programs for Git to start, and a folder brings its settings
//! with it. The app's Git starts Git's own programs and those the person's settings (or this
//! computer's) name, and never one that only the repository names. Git has no switch for that,
//! so each run is told, after the repository's settings, what each one that names a program is
//! instead: the person's own value, or one that starts nothing. (`GIT_CONFIG_COUNT` came with
//! Git 2.31; the app needs 2.41, for `--attr-source`.)
//!
//! The settings are those of Git's documentation (`git help --config`, 2.56) and Git LFS's:
//!
//! - Off in every run: hooks (`core.hooksPath`; `hook.<name>.command` by event and by name),
//!   `core.fsmonitor`, pagers (`core.pager`, `pager.<command>`), signatures in a log
//!   (`log.showSignature`), and going into submodules, which have settings of their own.
//!   `git add` goes there whatever it is told, so the app leaves them out of it.
//! - As the person has it, else Git's own or none: `filter.<name>`, `diff.external`,
//!   `diff.<name>`, `merge.<name>`, `gpg`, `core.sshCommand`, `core.askPass`,
//!   `core.alternateRefsCommand`, `credential`, `remote.<name>.vcs`, `protocol.ext`, Git LFS's
//!   extensions and transfers, and any other whose name ends as a command's does.
//! - `remote.<name>.uploadpack` and `receivepack`: Git takes the first value, so nothing can
//!   come after them. They matter for a remote on this computer, which is then not reached.
//!   `core.gitProxy` is the same: the person's come first, and then none for any host ([`proxy`]).
//! - `gc.recentObjectsHook` only adds up, so with one there the run leaves upkeep for later.
//! - A remote inside the folder has hooks of its own, so nothing is pushed there.
//! - `include.path` and `includeIf` bring more settings of the repository, listed with them.
//! - Out of reach, as nothing the app runs uses them: `alias` (never in place of a command of
//!   Git), editors (`core.editor`, `sequence.editor`: messages come with the command), browsers
//!   and manuals (`browser`, `web`, `man`, `help`, `instaweb`), tools with a window (`difftool`,
//!   `mergetool`, `guitool`), mail (`sendemail`, `imap`), `interactive.diffFilter`,
//!   `submodule.<name>.update`, `trailer`, `tar`, `init.templateDir`, and
//!   `uploadpack.packObjectsHook`, which Git itself takes only from the person.
//!
//! Attributes name a filter, a diff or a merge program only through those settings.

use std::collections::BTreeSet;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// What every run is told.
const ALWAYS: &[(&str, &str)] = &[
    ("core.fsmonitor", "false"),
    ("core.hooksPath", "/dev/null"),
    ("diff.ignoreSubmodules", "all"),
    ("diff.submodule", "short"),
    ("fetch.recurseSubmodules", "false"),
    ("log.showSignature", "false"),
    ("push.recurseSubmodules", "no"),
    // A folder that only looks like a repository is none.
    ("safe.bareRepository", "explicit"),
    ("status.submoduleSummary", "false"),
    ("submodule.recurse", "false"),
];
/// The events of `githooks(5)` that Git's own commands have, for hooks that settings define.
const HOOKS: &[&str] = &[
    "applypatch-msg",
    "commit-msg",
    "fsmonitor-watchman",
    "post-applypatch",
    "post-checkout",
    "post-commit",
    "post-index-change",
    "post-merge",
    "post-receive",
    "post-rewrite",
    "post-update",
    "pre-applypatch",
    "pre-auto-gc",
    "pre-commit",
    "pre-merge-commit",
    "pre-push",
    "pre-rebase",
    "pre-receive",
    "prepare-commit-msg",
    "proc-receive",
    "push-to-checkout",
    "reference-transaction",
    "update",
];
/// Commands that only read names, commits and the index: nothing is fetched for them.
const PLAIN: &[&str] = &[
    "check-ignore",
    "check-ref-format",
    "commit-tree",
    "config",
    "for-each-ref",
    "ls-files",
    "merge-base",
    "patch-id",
    "remote",
    "rev-list",
    "rev-parse",
    "symbolic-ref",
];

/// In place of a command's name, for another program: it may start any of them.
pub(super) const ANY_BY_OTHERS: &str = "";

/// One setting, as `git config --list --show-scope` gives it. Bytes are kept one to a character,
/// as a name need not be UTF-8.
pub struct Setting {
    /// Of the person or this computer, not of the repository.
    pub theirs: bool,
    pub key: String,
    pub value: String,
}

impl Setting {
    /// Its name and its value, as Git has them.
    pub fn raw(&self) -> (OsString, OsString) {
        (raw(&self.key), raw(&self.value))
    }
}

/// What to do where a filter applies and only the repository names it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Filters {
    /// Show the file as it is.
    Skip,
    /// Fail: storing or writing the file without its filter would change what it holds.
    Require,
}

/// Tells `git` which programs it may start for the command `verb` (`None`: any) in the
/// repository at `folder`. `make` gives the same Git without a command; `settings` are those it
/// lists, when that was done already.
pub(super) fn limit(
    git: &mut Command,
    verb: Option<&str>,
    folder: &Path,
    settings: Option<&[Setting]>,
    make: impl Fn() -> Command,
) {
    let mut told = always();
    if verb.is_some_and(|verb| PLAIN.contains(&verb)) {
        git.env("GIT_NO_LAZY_FETCH", "1");
    }
    let filters = match verb {
        Some("status" | "diff") => Filters::Skip,
        _ => Filters::Require,
    };
    let since = Instant::now();
    let listed = match settings {
        Some(_) => None,
        None => settings_of(make()),
    };
    let Some(settings) = settings.or(listed.as_deref()) else {
        if since.elapsed() >= LISTING {
            // Git would not end either.
            *git = failing(TOO_LONG);
            return;
        }
        // Git then fails: for what is wrong in the settings, or else for this.
        git.env("GIT_CONFIG_COUNT", "unknown");
        return;
    };
    told.extend(instead(settings, filters));
    let theirs = |key: &str| settings.iter().any(|s| s.theirs && s.key == key);
    let mut only_here = settings
        .iter()
        .map(|s| s.key.as_str())
        .filter(|key| !theirs(key));
    if proxy(git, settings).is_err() {
        *git = failing("the proxies of your own Git settings could not be kept apart");
        return;
    }
    let other_side = only_here.any(|key| {
        key.starts_with("remote.")
            && (key.ends_with(".uploadpack") || key.ends_with(".receivepack"))
    });
    if verb == Some(ANY_BY_OTHERS) {
        let submodules = submodules(&make);
        told.extend(submodules.map(|name| (format!("submodule.{name}.ignore"), "all".into())));
    }
    let pushes = matches!(verb, Some("push" | ANY_BY_OTHERS));
    if other_side || pushes && pushes_inside(folder, &make) {
        told.push(("protocol.file.allow".into(), "never".into()));
    }
    tell(git, &told);
}

/// The submodules that `.gitmodules` names, in each place Git may read it from. It can ask for
/// one to be looked into, which only a setting with its name turns off.
fn submodules(make: &impl Fn() -> Command) -> impl Iterator<Item = String> {
    let ask = |args: &[&str]| {
        let mut git = make();
        // To read from the index can start a program.
        tell(&mut git, &always());
        let out = git.args(args).output().ok();
        out.filter(|out| out.status.success()).map(|out| out.stdout)
    };
    let top = ask(&["rev-parse", "--show-cdup"]).unwrap_or_default();
    let file = format!("{}.gitmodules", String::from_utf8_lossy(&top).trim_end());
    let mut names = BTreeSet::new();
    for (from, place) in [
        ("--file", file.as_str()),
        ("--blob", ":.gitmodules"),
        ("--blob", "HEAD:.gitmodules"),
    ] {
        let list = ["config", from, place, "--null", "--name-only", "--list"];
        for key in ask(&list).unwrap_or_default().split(|b| *b == 0) {
            let key = text(key);
            let name = key
                .strip_prefix("submodule.")
                .and_then(|k| k.rsplit_once('.'));
            names.extend(name.map(|(name, _)| name.to_string()));
        }
    }
    names.into_iter()
}

/// How long Git may take to list settings. They can include a file on a disk that does not answer,
/// or a pipe.
const LISTING: Duration = Duration::from_secs(10);
const TOO_LONG: &str = "the settings of this Git repository could not be read in time, so Git was \
     not started";

/// The settings that count for `git`; `None` when it could not read them all in time.
pub(super) fn settings_of(mut git: Command) -> Option<Vec<Setting>> {
    git.args(["config", "--list", "--show-scope", "-z"]);
    ends_with_the_app(&mut git);
    git.stdin(Stdio::null()).stdout(Stdio::piped());
    let mut child = git.stderr(Stdio::null()).spawn().ok()?;
    let mut out = child.stdout.take()?;
    let (say, heard) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut all = Vec::new();
        let read = std::io::Read::read_to_end(&mut out, &mut all);
        let _ = say.send(read.map(|_| all));
    });
    let Ok(listed) = heard.recv_timeout(LISTING) else {
        let _ = child.kill();
        // Elsewhere, as a process that waits for a disk ends only when that answers.
        std::thread::spawn(move || child.wait());
        return None;
    };
    child.wait().ok().filter(|status| status.success())?;
    listed.ok().map(|all| parse(&all))
}

/// Has the system end `git` when the thread that starts it is gone, and with it the app: that
/// thread waits for `git`.
#[cfg(target_os = "linux")]
fn ends_with_the_app(git: &mut Command) {
    use rustix::process::{getpid, getppid, set_parent_process_death_signal, Signal};
    use std::os::unix::process::CommandExt as _;
    let app = getpid();
    // SAFETY: only `prctl` and `getppid` run between fork and exec. Both are async-signal-safe
    // and touch no memory of the app.
    unsafe {
        git.pre_exec(move || {
            set_parent_process_death_signal(Some(Signal::KILL))?;
            // Gone before that was said.
            if getppid() != Some(app) {
                return Err(std::io::ErrorKind::NotFound.into());
            }
            Ok(())
        });
    }
}

#[cfg(not(target_os = "linux"))]
fn ends_with_the_app(_: &mut Command) {}

/// Git that reads no settings and fails, saying `why`, whatever else it is given.
fn failing(why: &str) -> Command {
    let mut git = Command::new("git");
    // Nothing can be there.
    git.arg("-C").arg(format!("/dev/null/{why}"));
    git
}

/// Has `git` take a proxy for `git://` only from the person. Git takes the first rule that fits a
/// host, and theirs come before the repository's: with one for every other host after them, a
/// repository's is never reached. What the environment names comes before all rules.
fn proxy(git: &mut Command, settings: &[Setting]) -> std::io::Result<()> {
    let rules = settings.iter().filter(|s| s.key == "core.gitproxy");
    let (theirs, others): (Vec<_>, Vec<_>) = rules.partition(|s| s.theirs);
    if others.is_empty() || std::env::var_os("GIT_PROXY_COMMAND").is_some() {
        return Ok(());
    }
    if theirs.is_empty() {
        git.env("GIT_PROXY_COMMAND", "");
        return Ok(());
    }
    let given = |name: &str| {
        let own = git.get_envs().find(|(own, _)| *own == name);
        let own = own.map_or_else(
            || std::env::var_os(name),
            |(_, value)| value.map(OsStr::to_owned),
        );
        own.filter(|value| !value.is_empty()).map(PathBuf::from)
    };
    let home = given("HOME").unwrap_or_default();
    let more = given("XDG_CONFIG_HOME").unwrap_or_else(|| home.join(".config"));
    let own = match given("GIT_CONFIG_GLOBAL") {
        Some(file) => vec![file],
        None => vec![more.join("git/config"), home.join(".gitconfig")],
    };
    let quoted = |value: &str| value.replace('\\', "\\\\").replace('"', "\\\"");
    let mut lines = String::new();
    for file in own {
        let file = text(file.as_os_str().as_encoded_bytes());
        lines += &format!("[include]\n\tpath = \"{}\"\n", quoted(&file));
    }
    let rules = theirs.iter().map(|rule| rule.value.as_str());
    for rule in rules.chain(["none"]) {
        lines += &format!("[core]\n\tgitProxy = \"{}\"\n", quoted(rule));
    }
    git.env("GIT_CONFIG_GLOBAL", kept(raw(&lines).as_encoded_bytes())?);
    Ok(())
}

/// A private file with these settings, for as long as the app runs: the same for the same ones,
/// which are the person's and so hardly ever change.
fn kept(settings: &[u8]) -> std::io::Result<PathBuf> {
    use std::hash::{DefaultHasher, Hash, Hasher};
    static PLACE: std::sync::OnceLock<Option<tempfile::TempDir>> = std::sync::OnceLock::new();
    let place = PLACE.get_or_init(|| tempfile::tempdir().ok()).as_ref();
    let place = place.ok_or(std::io::ErrorKind::NotFound)?.path();
    let mut name = DefaultHasher::new();
    settings.hash(&mut name);
    let file = place.join(format!("{:x}", name.finish()));
    if !file.exists() {
        let mut new = tempfile::NamedTempFile::new_in(place)?;
        std::io::Write::write_all(&mut new, settings)?;
        new.persist(&file).map_err(|e| e.error)?;
    }
    Ok(file)
}

/// Whether the repository that `git` finds names a filter that is left out. A file that needs it
/// then cannot be written, and Git only says so when the one it replaces is gone.
pub(super) fn leaves_out_filters(git: Command) -> bool {
    let Some(settings) = settings_of(git) else {
        return true;
    };
    let told = instead(&settings, Filters::Require);
    told.iter()
        .any(|(key, value)| key.starts_with("filter.") && value.is_empty())
}

fn always() -> Vec<(String, String)> {
    let fixed = ALWAYS.iter().map(|(k, v)| (k.to_string(), v.to_string()));
    let hooks = HOOKS
        .iter()
        .map(|event| (format!("hook.{event}.enabled"), "false".to_string()));
    fixed.chain(hooks).collect()
}

/// Gives `git` the settings in its environment, after those that are there already. Unlike `-c`,
/// a name can hold any character, and other programs that start Git pass them on.
fn tell(git: &mut Command, settings: &[(String, String)]) {
    // The tests' Git starts from no settings at all.
    let already = if cfg!(any(test, feature = "test-utils")) {
        0
    } else {
        std::env::var("GIT_CONFIG_COUNT")
            .ok()
            .and_then(|n| n.parse().ok())
            .unwrap_or(0)
    };
    for (n, (key, value)) in (already..).zip(settings) {
        git.env(format!("GIT_CONFIG_KEY_{n}"), raw(key));
        git.env(format!("GIT_CONFIG_VALUE_{n}"), raw(value));
    }
    git.env("GIT_CONFIG_COUNT", (already + settings.len()).to_string());
    // Comes before the settings, and Git starts no pager for it.
    git.env("GIT_PAGER", "cat");
}

fn text(bytes: &[u8]) -> String {
    bytes.iter().map(|&b| char::from(b)).collect()
}

/// [`text`] back to what it was.
fn raw(text: &str) -> OsString {
    let bytes: Vec<u8> = text.chars().map(|c| c as u8).collect();
    #[cfg(unix)]
    return std::os::unix::ffi::OsStringExt::from_vec(bytes);
    #[cfg(not(unix))]
    String::from_utf8_lossy(&bytes).into_owned().into()
}

fn parse(listed: &[u8]) -> Vec<Setting> {
    let mut fields = listed.split(|b| *b == 0).map(text);
    let mut settings = Vec::new();
    while let (Some(scope), Some(setting)) = (fields.next(), fields.next()) {
        // A name alone means true.
        let (key, value) = setting.split_once('\n').unwrap_or((&setting, "true"));
        settings.push(Setting {
            theirs: matches!(scope.as_str(), "system" | "global" | "command"),
            key: key.into(),
            value: value.into(),
        });
    }
    settings
}

/// What to say in place of the repository's settings that name a program.
fn instead(settings: &[Setting], filters: Filters) -> Vec<(String, String)> {
    let theirs = |key: &str| {
        // Two names of one setting: Git takes the last of either.
        let openpgp = ["gpg.program", "gpg.openpgp.program"];
        let is_it = |name: &str| name == key || openpgp.contains(&key) && openpgp.contains(&name);
        let own = settings.iter().rev().find(|s| s.theirs && is_it(&s.key));
        own.map(|s| s.value.clone())
    };
    let named: BTreeSet<&str> = settings
        .iter()
        .filter(|s| !s.theirs && (!known(&s.key, &s.value) || theirs(&s.key).is_some()))
        .map(|s| s.key.as_str())
        .collect();
    let mut told = Vec::new();
    for key in named {
        let Some(nothing) = nothing_for(key) else {
            continue;
        };
        // Without a `process` of the person's, an empty one leaves out the whole filter.
        told.push((key.to_string(), theirs(key).unwrap_or(nothing.into())));
        let (name, last) = key.rsplit_once('.').unwrap_or_default();
        if key.starts_with("filter.") {
            let required = format!("{name}.required");
            let require = match filters {
                Filters::Skip => "false".into(),
                Filters::Require => theirs(&required).unwrap_or("true".into()),
            };
            told.push((required, require));
        }
        if key.starts_with("hook.") && last == "command" {
            told.push((format!("{name}.enabled"), "false".into()));
        }
        if key == "gc.recentobjectshook" {
            told.push(("maintenance.auto".into(), "false".into()));
            told.push(("gc.auto".into(), "0".into()));
        }
    }
    // An address `ext::<command>` starts the command.
    let ext = theirs("protocol.ext.allow").or_else(|| theirs("protocol.allow"));
    told.push(("protocol.ext.allow".into(), ext.unwrap_or("never".into())));
    let helper = |s: &&Setting| s.key.starts_with("credential.") && s.key.ends_with(".helper");
    let mine = |s: &&Setting| s.theirs || known(&s.key, &s.value);
    if !settings.iter().filter(helper).all(|s| mine(&s)) {
        // An empty one forgets those before it.
        told.push(("credential.helper".into(), String::new()));
        let kept = settings.iter().filter(helper).filter(mine);
        told.extend(kept.map(|s| (s.key.clone(), s.value.clone())));
    }
    told
}

/// Whether the setting `key` names a program, and then the value that starts none, or only
/// Git's own.
fn nothing_for(key: &str) -> Option<&'static str> {
    let (section, rest) = key.split_once('.')?;
    let (name, last) = rest.rsplit_once('.').unwrap_or(("", rest));
    Some(match (section, last) {
        // A list of its own.
        ("credential", "helper") => return None,
        ("filter", "clean" | "smudge" | "process")
        | ("diff", "external" | "command" | "textconv")
        | ("core", "askpass")
        | ("gc", "recentobjectshook")
        | ("remote", "vcs")
        | ("lfs", "clean" | "smudge" | "path" | "standalonetransferagent") => "",
        // Says there is a conflict, which leaves both sides for the person.
        ("merge", "driver") => "false",
        ("gpg", "program") => match name {
            "" | "openpgp" => "gpg",
            "x509" => "gpgsm",
            _ => "ssh-keygen",
        },
        ("core", "sshcommand") => "ssh",
        // Says that a repository objects are borrowed from has no branches.
        ("core", "alternaterefscommand") => "true",
        _ => {
            let ends = ["command", "cmd", "program", "helper"];
            return ends.iter().any(|end| last.ends_with(end)).then_some("");
        }
    })
}

/// Whether a repository's own setting starts only what Git could start anyway: Git LFS as
/// `git lfs install --local` writes it, a credential helper that comes with Git or this
/// computer, `gpg` by its name, or `ssh` with one of the person's keys.
fn known(key: &str, value: &str) -> bool {
    match key {
        "filter.lfs.clean" => value == "git-lfs clean -- %f",
        "filter.lfs.smudge" => {
            matches!(
                value,
                "git-lfs smudge -- %f" | "git-lfs smudge --skip -- %f"
            )
        }
        "filter.lfs.process" => {
            matches!(
                value,
                "git-lfs filter-process" | "git-lfs filter-process --skip"
            )
        }
        "gpg.program" => matches!(value, "gpg" | "gpg2"),
        "core.sshcommand" => plain_ssh(value),
        _ if key.starts_with("credential.") => {
            let helpers = [
                "cache",
                "libsecret",
                "manager",
                "osxkeychain",
                "store",
                "wincred",
            ];
            plain_words(value) && helpers.contains(&value.split(' ').next().unwrap_or_default())
        }
        _ => false,
    }
}

/// Whether a shell would read `value` as the words it shows.
fn plain_words(value: &str) -> bool {
    let plain = |c: char| c.is_ascii_alphanumeric() || " -_./~=,:@+".contains(c);
    value.chars().all(plain)
}

fn plain_ssh(value: &str) -> bool {
    let mut words = value.split(' ').filter(|w| !w.is_empty());
    if !plain_words(value) || words.next() != Some("ssh") {
        return false;
    }
    while let Some(word) = words.next() {
        let option = match word {
            "-4" | "-6" => continue,
            "-i" | "-l" | "-p" => match words.next() {
                Some(value) if !value.starts_with('-') => continue,
                _ => return false,
            },
            "-o" => words.next().unwrap_or_default(),
            _ => word.strip_prefix("-o").unwrap_or_default(),
        };
        let name = option.split('=').next().unwrap_or_default();
        if !["identitiesonly", "identityfile", "port", "user"]
            .contains(&name.to_ascii_lowercase().as_str())
        {
            return false;
        }
    }
    true
}

/// Whether `origin` takes pushes in a repository that is inside `folder`, or inside the main
/// checkout when `folder` is a worktree of it.
fn pushes_inside(folder: &Path, make: impl Fn() -> Command) -> bool {
    let mut ask = make();
    ask.args(["remote", "get-url", "--push", "--all", "origin"]);
    tell(&mut ask, &always());
    let Ok(out) = ask.output() else {
        return false;
    };
    let own: Vec<_> = own_folders(folder)
        .iter()
        .filter_map(|dir| dir.canonicalize().ok())
        .collect();
    let lines = out.stdout.split(|b| *b == b'\n').map(text);
    lines
        .filter_map(|address| on_this_computer(&address))
        .any(|path| {
            // Git tries these too.
            let tried = ["", ".git", "/.git"].map(|end| {
                let mut whole = folder.join(&path).into_os_string();
                whole.push(end);
                PathBuf::from(whole)
            });
            tried
                .iter()
                .filter_map(|path| path.canonicalize().ok())
                .any(|path| own.iter().any(|dir| path.starts_with(dir)))
        })
}

/// The path of a remote's address that is one: not `scheme://…`, nor `host:path`.
fn on_this_computer(address: &str) -> Option<OsString> {
    if let Some(path) = address.strip_prefix("file://") {
        return Some(raw(path));
    }
    let host = address.split('/').next().unwrap_or_default();
    (!address.is_empty() && !host.contains(':')).then(|| raw(address))
}

fn own_folders(folder: &Path) -> Vec<PathBuf> {
    let Some(top) = folder.ancestors().find(|dir| dir.join(".git").exists()) else {
        return vec![folder.into()];
    };
    let mut own = vec![top.to_path_buf()];
    // A worktree's `.git` is a file that names its folder in the main checkout's `.git`.
    if let Ok(text) = std::fs::read_to_string(top.join(".git")) {
        let admin = top.join(text.trim().trim_start_matches("gitdir:").trim());
        let common = admin.ancestors().nth(2).unwrap_or(&admin);
        let named = common.file_name().is_some_and(|name| name == ".git");
        own.push(match common.parent() {
            Some(main) if named => main.into(),
            _ => common.into(),
        });
    }
    own
}

/// The filter that a run failed for because only the repository names its program, from what
/// Git said.
pub fn missing_filter(said: &str) -> Option<&str> {
    // A filter that ran and failed has a line of its own as well.
    if said.contains("external filter") {
        return None;
    }
    said.lines().find_map(|line| {
        let line = line.strip_prefix("fatal: ")?.strip_suffix(" failed")?;
        let (_, name) = line
            .split_once(": clean filter ")
            .or_else(|| line.split_once(": smudge filter "))?;
        Some(name.trim_matches('\''))
    })
}

#[cfg(all(test, unix))]
mod tests;
