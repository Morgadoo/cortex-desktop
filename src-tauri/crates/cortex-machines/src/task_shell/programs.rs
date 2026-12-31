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
//!   `core.alternateRefsCommand`, `remote.<name>.vcs`, and any other whose name ends as a
//!   command's does.
//! - What reaches the network or a secret (`http`, `credential`, `lfs`, `remote.<name>.proxy`):
//!   all but the few of [`HARMLESS`]. Where no value is as if there was none, nothing goes over
//!   `http` ([`unclear`]).
//! - An address `<x>::…` or `<x>://…` starts `git-remote-<x>`: only the transports of
//!   [`TRANSPORTS`], and those that the person allows (`protocol.<x>.allow`).
//! - `remote.<name>.uploadpack` and `receivepack`, and `core.gitProxy`: Git takes the first value,
//!   so nothing can come after them. Where that is the repository's, that remote is refused, on
//!   this computer or over `ssh`, or else `git://`.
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
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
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
/// The transports that any repository may use.
const TRANSPORTS: [&str; 5] = ["file", "git", "http", "https", "ssh"];
/// What a repository may say itself in the sections that reach the network or a secret. Helpers
/// have a rule of their own ([`known`]), and where Git LFS sends is asked before it does.
const HARMLESS: [(&str, &str); 3] = [
    (
        "http",
        "keepalivecount keepaliveidle keepaliveinterval lowspeedlimit lowspeedtime maxrequests \
         maxretries maxretrytime minsessions postbuffer retryafter version",
    ),
    ("credential", "helper usehttppath username"),
    (
        "lfs",
        "access activitytimeout allowincompletepush batchsize concurrenttransfers dialtimeout \
         fetchexclude fetchinclude keepalive locksverify maxretries maxretrydelay pushurl \
         repositoryformatversion setlockablereadonly skipdownloaderrors tlstimeout url",
    ),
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
            // Git would not end either: for a folder that cannot be there it only says why.
            *git = Command::new("git");
            git.arg("-C").arg(format!("/dev/null/{TOO_LONG}"));
            return;
        }
        // Git then fails: for what is wrong in the settings, or else for this.
        git.env("GIT_CONFIG_COUNT", "unknown");
        return;
    };
    told.extend(instead(settings, filters));
    if verb == Some(ANY_BY_OTHERS) {
        let submodules = submodules(&make);
        told.extend(submodules.map(|name| (format!("submodule.{name}.ignore"), "all".into())));
    }
    let mut refused = Vec::new();
    let pushes = matches!(verb, Some("push" | ANY_BY_OTHERS));
    let receives = pushes || verb.is_none();
    told.extend(other_sides(settings, receives).map(|vcs| (vcs, NO_SIDE.into())));
    if pushes && pushes_inside(folder, &make) {
        refused.push("file");
    }
    if reaches_proxy(settings) && std::env::var_os("GIT_PROXY_COMMAND").is_none() {
        if settings.iter().any(|s| s.theirs && s.key == PROXY) {
            refused.push("git");
        } else {
            git.env("GIT_PROXY_COMMAND", "");
        }
    }
    if unclear(settings).is_some() {
        refused.extend(["http", "https"]);
    }
    told.extend(refused.iter().map(|name| (allow(name), "never".into())));
    // The person's list of transports, which Git takes in place of these settings.
    if let Ok(list) = std::env::var("GIT_ALLOW_PROTOCOL") {
        let kept = list.split(':').filter(|name| !refused.contains(name));
        git.env("GIT_ALLOW_PROTOCOL", kept.collect::<Vec<_>>().join(":"));
    }
    tell(git, &told);
}

/// The transport of a remote that is refused. There is none of this name, and Git says it.
const NO_SIDE: &str = "program-named-by-the-repository";

/// `remote.<name>.vcs` of the remotes for which Git would take the repository's program for the
/// other side: for what they send, which any command may need, and with `receives` what they get.
fn other_sides(settings: &[Setting], receives: bool) -> impl Iterator<Item = String> + '_ {
    let mut seen = BTreeSet::new();
    let first = settings.iter().filter(move |s| seen.insert(&s.key));
    first.filter_map(move |s| {
        let (name, last) = s.key.rsplit_once('.')?;
        let usual = match last {
            "uploadpack" => "git-upload-pack",
            "receivepack" if receives => "git-receive-pack",
            _ => return None,
        };
        (name.starts_with("remote.") && !s.theirs && s.value != usual)
            .then(|| format!("{name}.vcs"))
    })
}

const PROXY: &str = "core.gitproxy";

/// Whether Git could get to a proxy for `git://` that the repository names. It takes the first
/// rule that fits the host, so none after one of the person's for every host.
fn reaches_proxy(settings: &[Setting]) -> bool {
    let rules = settings.iter().filter(|s| s.key == PROXY);
    rules
        .take_while(|s| !s.theirs || s.value.contains(" for "))
        .any(|s| !s.theirs)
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
const TOO_LONG: &str = "the settings of this Git repository could not be read in time";

/// The settings that count for `git`; `None` when it could not read them all in time.
pub(super) fn settings_of(mut git: Command) -> Option<Vec<Setting>> {
    git.args(["config", "--list", "--show-scope", "-z"]);
    let mut child = start(&git).ok()?;
    let mut out = child.stdout.take()?;
    let (say, heard) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut all = Vec::new();
        let read = std::io::Read::read_to_end(&mut out, &mut all);
        let _ = say.send(read.map(|_| all));
    });
    // After `timeout`, which then ended Git too.
    let Ok(listed) = heard.recv_timeout(LISTING + Duration::from_secs(1)) else {
        let _ = child.kill();
        // Elsewhere, as a process that waits for a disk ends only when that answers.
        std::thread::spawn(move || child.wait());
        return None;
    };
    child.wait().ok().filter(|status| status.success())?;
    listed.ok().map(|all| parse(&all))
}

/// Starts `git` under `timeout`, which ends it also when the app is gone by then; where there is
/// none, only the app does. (To have the system end it with the app would copy the app's memory
/// tables at every start.)
fn start(git: &Command) -> std::io::Result<Child> {
    let run = |new: Command| {
        let mut git = like(git, new);
        git.stdin(Stdio::null()).stdout(Stdio::piped());
        git.stderr(Stdio::null()).spawn()
    };
    if cfg!(target_os = "linux") {
        let mut limited = Command::new("timeout");
        limited.args(["-s", "KILL", &LISTING.as_secs().to_string()]);
        limited.arg(git.get_program());
        if let Ok(child) = run(limited) {
            return Ok(child);
        }
    }
    run(Command::new(git.get_program()))
}

/// `new` with the arguments and the environment of `git` as well.
pub(super) fn like(git: &Command, mut new: Command) -> Command {
    new.args(git.get_args());
    for (name, value) in git.get_envs() {
        match value {
            Some(value) => new.env(name, value),
            None => new.env_remove(name),
        };
    }
    new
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

/// Whether the repository may not say `key` itself, as it reaches the network or a secret. Then
/// the value that is as if it was not set, if there is one, for Git and for Git LFS.
fn guarded(settings: &[Setting], key: &str) -> Option<Option<&'static str>> {
    let (section, rest) = key.split_once('.')?;
    let last = rest.rsplit('.').next()?;
    let harmless = HARMLESS.iter().find(|(name, _)| *name == section);
    if harmless.map_or(
        section != "remote" || !last.starts_with("proxy"),
        |(_, names)| names.split(' ').any(|name| name == last),
    ) {
        return None;
    }
    // Theirs may be for another address, and only Git can tell which one counts.
    let is_it = |own: &str| own.starts_with("http.") && own.rsplit('.').next() == Some(last);
    let theirs = settings.iter().any(|s| s.theirs && is_it(&s.key));
    let mut names = std::env::vars_os().map(|(name, _)| name.to_ascii_lowercase());
    Some(match (section, last) {
        ("credential", "interactive" | "protectprotocol" | "sanitizeprompt") => Some("true"),
        ("lfs", _) => Some(""),
        _ if theirs => None,
        (_, "sslverify") => Some("true"),
        (_, "savecookies") => Some("false"),
        (_, "cookiefile") => Some(""),
        // An empty one also leaves out the proxy of their environment.
        (_, "proxy") if !names.any(|n| n.to_string_lossy().ends_with("_proxy")) => Some(""),
        _ => None,
    })
}

/// The repository's setting that cannot be taken back: the person has none in its place, or both
/// would count (headers and addresses add up).
pub(super) fn unclear(settings: &[Setting]) -> Option<&str> {
    let one = |key: &str| !key.ends_with(".extraheader") && !key.ends_with(".curloptresolve");
    let theirs = |key: &str| one(key) && settings.iter().any(|s| s.theirs && s.key == key);
    let mut keys = settings.iter().filter(|s| !s.theirs).map(|s| &*s.key);
    keys.find(|key| guarded(settings, key) == Some(None) && !theirs(key))
}

fn allow(transport: &str) -> String {
    format!("protocol.{transport}.allow")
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
        let nothing = guarded(settings, key).map(Option::unwrap_or_default);
        let Some(nothing) = nothing.or_else(|| nothing_for(key)) else {
            continue;
        };
        // An empty one would keep Git from the person's in the environment.
        let ask = std::env::var_os("SSH_ASKPASS").filter(|_| key == "core.askpass");
        let nothing = ask.map_or(nothing.into(), |ask| text(ask.as_encoded_bytes()));
        // Without a `process` of the person's, an empty one leaves out the whole filter.
        told.push((key.to_string(), theirs(key).unwrap_or(nothing)));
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
    let last = |key: &str| {
        let any = settings.iter().rev().find(|s| s.key == key);
        any.map(|s| s.value.clone())
    };
    let all = "protocol.allow";
    let general = theirs(all);
    // Only the person allows another transport by its name.
    let usual = TRANSPORTS.map(allow);
    let named = settings.iter().map(|s| s.key.clone());
    let named = named.filter(|key| key.starts_with("protocol.") && key.ends_with(".allow"));
    for key in named.chain([all.into()]).chain(usual.clone()) {
        let git_s = if key == usual[0] { "user" } else { "always" };
        let given = || last(&key).or_else(|| last(all)).unwrap_or(git_s.into());
        let own = theirs(&key).or_else(|| general.clone());
        let own = own.or_else(|| usual.contains(&key).then(given));
        told.push((key, own.unwrap_or("never".into())));
    }
    if unclear(settings).is_some() {
        // Git LFS connects by itself, so Git does not start it either.
        for s in settings {
            let key = s
                .key
                .strip_prefix("filter.")
                .and_then(|k| k.rsplit_once('.'));
            let of_lfs = |name: &str| name == "lfs" || s.value.contains("lfs");
            if let Some((name, _)) = key.filter(|(name, _)| of_lfs(name)) {
                let require = (filters == Filters::Require).to_string();
                told.push((format!("filter.{name}.process"), String::new()));
                told.push((format!("filter.{name}.required"), require));
            }
        }
    }
    // Said in every run: a project's `.lfsconfig` can have it too, and Git's settings come first.
    let to = theirs("lfs.gitprotocol").unwrap_or("https".into());
    told.push(("lfs.gitprotocol".into(), to));
    // Nor can a repository take back the person's wish to check signatures.
    told.extend(theirs("merge.verifysignatures").map(|own| ("merge.verifysignatures".into(), own)));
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
        | ("remote", "vcs") => "",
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
            // With an option it could keep passwords elsewhere.
            key.ends_with(".helper") && helpers.contains(&value)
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
