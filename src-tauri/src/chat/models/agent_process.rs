//! What the two kinds of external coding agent (ACP agents, `acp.rs`, and agent programs,
//! `agent_cli.rs`) share: the prompt a run sends, how its session began, what it reported it
//! spent, and the process itself, started with an environment that never carries a code task's
//! variables (R3.10, design D6).

use std::path::Path;

use serde::{Deserialize, Serialize};
use tokio::sync::watch;

use crate::chat::error::ChatError;

pub mod profile;

// JSON events can contain large diffs, but never let one unterminated event
// keep allocating until the run deadline. Do not echo malformed output.
pub(super) const MAX_FRAME: u64 = 8 * 1024 * 1024;

pub(super) async fn next_frame(
    reader: &mut (impl tokio::io::AsyncBufRead + Unpin),
) -> Result<Option<String>, ChatError> {
    use tokio::io::{AsyncBufReadExt, AsyncReadExt};
    let invalid = || ChatError::Invalid("The agent returned an invalid response.".into());
    let mut line = String::new();
    let n = reader
        .take(MAX_FRAME + 1)
        .read_line(&mut line)
        .await
        .map_err(|_| invalid())?;
    if n as u64 > MAX_FRAME {
        return Err(invalid());
    }
    Ok((n != 0).then_some(line))
}

/// What the chat is told when an agent turns a request down. Its own words stay out.
const REFUSED: &str = "The agent refused the request.";
const CLOSED: &str = "The agent closed before answering.";
/// The drivers report this once an agent says so in a form they know. The turn puts the agent's
/// name on it (`signed_out_of`).
const SIGNED_OUT: &str = "The agent is not signed in.";

pub(super) fn refused() -> ChatError {
    ChatError::Invalid(REFUSED.into())
}

pub(super) fn closed() -> ChatError {
    ChatError::Invalid(CLOSED.into())
}

pub(super) fn signed_out() -> ChatError {
    ChatError::Invalid(SIGNED_OUT.into())
}

/// What the person is told instead of `signed_out`; any other error is not one. The page lists
/// this sentence (`settings/agent-providers.ts`), so it is translated.
pub(in crate::chat) fn signed_out_of(name: &str, error: &ChatError) -> Option<ChatError> {
    matches!(error, ChatError::Invalid(text) if text == SIGNED_OUT).then(|| {
        ChatError::Invalid(format!(
            "You are not signed in to {name}. Sign in to it, then send your message again."
        ))
    })
}

/// Whether the agent itself ended the run, rather than a launch failure or the deadline.
pub(in crate::chat) fn turned_down(error: &ChatError) -> bool {
    matches!(error, ChatError::Invalid(text) if text == REFUSED || text == CLOSED)
}

/// What a run may send: the whole chat for a new session, only the new message for a session
/// that is resumed and already holds the rest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prompt {
    /// The chat's transcript, then the new message: the "summary" a new session starts from.
    pub full: String,
    /// The new message alone.
    pub latest: String,
}

/// One run: which program, where, what to send, and the session to resume.
#[derive(Clone, Copy)]
pub struct RunSpec<'a> {
    pub(in crate::chat) access: Option<&'a profile::Access>,
    /// Asked before the program starts and before each message to it (`connect::program_pass`).
    pub(in crate::chat) pass: &'a super::egress::Pass,
    pub program: &'a Path,
    pub args: &'a [String],
    pub cwd: &'a Path,
    pub prompt: &'a Prompt,
    /// Login sessions only. Provider grants never reuse a stored id.
    pub resume: Option<&'a str>,
}

/// How a run's session began.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum Resume {
    /// A new session, with nothing to resume.
    #[default]
    New,
    /// The stored session went on.
    Resumed,
    /// The agent cannot resume sessions; a new one started with the chat's summary.
    Unsupported,
    /// Resuming the stored session failed; a new one started with the chat's summary.
    Failed,
}

/// An amount of money an agent reported, in an ISO 4217 currency.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct Cost {
    pub amount: f64,
    pub currency: String,
}

impl Cost {
    /// A cost from an agent's `{ "amount": …, "currency": … }`, when both are there and sane.
    pub(in crate::chat) fn from_json(v: &serde_json::Value) -> Option<Self> {
        let amount = v["amount"]
            .as_f64()
            .filter(|a| a.is_finite() && *a >= 0.0)?;
        let currency = v["currency"].as_str()?.trim().to_ascii_uppercase();
        (currency.len() == 3 && currency.chars().all(|c| c.is_ascii_alphabetic()))
            .then_some(Self { amount, currency })
    }

    pub(in crate::chat) fn usd(amount: f64) -> Option<Self> {
        (amount.is_finite() && amount >= 0.0).then(|| Self {
            amount,
            currency: "USD".into(),
        })
    }
}

/// What one run reported it spent; `None` where the agent said nothing.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Reported {
    /// Tokens processed in this run: input (cached included) plus output.
    pub tokens: Option<u64>,
    /// Money this run cost.
    pub cost: Option<Cost>,
    /// The session's cost so far, as ACP's `usage_update` reports it (cumulative).
    pub session_cost: Option<Cost>,
}

/// How a run went, for the turn that keeps its session and usage.
#[derive(Debug, Clone, PartialEq)]
pub struct RunOutcome {
    /// Why it stopped (`end_turn`, `cancelled`, …).
    pub stop: String,
    /// The session the agent ran in, when it gave one.
    pub session: Option<String>,
    pub resume: Resume,
    pub reported: Reported,
}

/// The external agents that can run now, as models: the ACP agents (the user's, then those found
/// installed), then the agent programs on `PATH`.
pub(in crate::chat) fn available(config_dir: &Path) -> Vec<crate::chat::providers::ModelView> {
    let mut out = super::acp::models(config_dir);
    out.extend(super::agent_cli::installed());
    out
}

/// Whether `vendor` is an external agent's (an ACP agent or an agent program): a program of its
/// own that answers, never a model the user set up.
pub(in crate::chat) fn is_external(vendor: &str) -> bool {
    vendor == super::acp::VENDOR || vendor == super::agent_cli::VENDOR
}

/// Whether a variable of the app's own environment is kept from an agent: `PORT` and every
/// `CORTEX_` name, which belong to a code task's processes (R3.5) and never to an agent.
pub(in crate::chat) fn withheld(name: &str) -> bool {
    name.eq_ignore_ascii_case("PORT")
        || name
            .get(..7)
            .is_some_and(|p| p.eq_ignore_ascii_case("CORTEX_"))
}

/// A relative PATH entry would search the task's worktree after chdir, including for
/// interpreters in a script's shebang. Discovery and execution use the same search path.
pub(super) fn search_path() -> Option<std::ffi::OsString> {
    let path = std::env::var_os("PATH")?;
    std::env::join_paths(std::env::split_paths(&path).filter(|p| p.is_absolute())).ok()
}

// Home/config and desktop session for existing sign-ins, locale, system and temp paths.
// No wildcard families, shell startup hooks, SSH agent, proxies or runtime options.
const OS_ENV: &[&str] = &[
    "HOME",
    "LANG",
    "LC_ALL",
    "LC_CTYPE",
    #[cfg(unix)]
    "TMPDIR",
    #[cfg(unix)]
    "XDG_CONFIG_HOME",
    #[cfg(unix)]
    "XDG_DATA_HOME",
    #[cfg(target_os = "linux")]
    "XDG_RUNTIME_DIR",
    #[cfg(target_os = "linux")]
    "DBUS_SESSION_BUS_ADDRESS",
    #[cfg(target_os = "linux")]
    "DISPLAY",
    #[cfg(target_os = "linux")]
    "WAYLAND_DISPLAY",
    #[cfg(target_os = "linux")]
    "XAUTHORITY",
    #[cfg(windows)]
    "SystemRoot",
    #[cfg(windows)]
    "WINDIR",
    #[cfg(windows)]
    "USERPROFILE",
    #[cfg(windows)]
    "APPDATA",
    #[cfg(windows)]
    "LOCALAPPDATA",
    #[cfg(windows)]
    "TEMP",
    #[cfg(windows)]
    "TMP",
    #[cfg(windows)]
    "PATHEXT",
];

fn clean_environment(cmd: &mut tokio::process::Command) {
    cmd.env_clear();
    if let Some(path) = search_path().filter(|p| !p.is_empty()) {
        cmd.env("PATH", path);
    }
    for &name in OS_ENV.iter().filter(|name| !withheld(name)) {
        if let Some(value) = std::env::var_os(name) {
            cmd.env(name, value);
        }
    }
}

/// Where a person keeps an agent's own folder, when it is not the default one: a location, not
/// a credential, and without it they would be signed out. A provider grant never gets these: it
/// is only given after checking the settings in the default folders (`profile/config.rs`).
const AGENT_FOLDERS: &[&str] = &["CLAUDE_CONFIG_DIR", "CODEX_HOME"];

/// A relative folder would be read inside the task's worktree, so only absolute ones pass.
fn agent_folders(
    cmd: &mut tokio::process::Command,
    var: impl Fn(&str) -> Option<std::ffi::OsString>,
) {
    for name in AGENT_FOLDERS {
        if let Some(folder) = var(name).filter(|f| Path::new(f).is_absolute()) {
            cmd.env(name, folder);
        }
    }
}

pub(super) enum Driver<'a> {
    Cli(&'a super::agent_cli::Cli),
    Acp,
}

/// A pre-cancelled turn must not even poll the key lookup. Dropping verification
/// can leave a blocking digest calculation finishing, but it cannot launch a child.
pub(in crate::chat) async fn unless_cancelled<F: std::future::Future>(
    cancel: &mut watch::Receiver<bool>,
    operation: F,
) -> Option<F::Output> {
    tokio::select! {
        biased;
        () = wait_cancel(cancel) => None,
        result = operation => Some(result),
    }
}

#[derive(Debug)]
pub(super) struct AgentChild {
    child: tokio::process::Child,
    #[cfg(target_os = "linux")]
    _image: Option<profile::ProgramCopy>,
}

impl std::ops::Deref for AgentChild {
    type Target = tokio::process::Child;
    fn deref(&self) -> &Self::Target {
        &self.child
    }
}

impl std::ops::DerefMut for AgentChild {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.child
    }
}

impl RunSpec<'_> {
    /// Whether the chat may be given to the program now, which sends it where it likes.
    pub(super) fn may_go(&self) -> Result<(), ChatError> {
        self.pass.check("")
    }

    /// The only launch path for either driver. Never expose the child's stderr.
    pub(super) async fn spawn(
        &self,
        args: &[String],
        driver: Driver<'_>,
        cancel: &mut watch::Receiver<bool>,
    ) -> Result<AgentChild, ChatError> {
        use std::process::Stdio;
        let stopped = closed;
        if self.access.is_some() && self.resume.is_some() {
            return Err(stopped());
        }
        let verified = match self.access {
            Some(access) => {
                let verify = access.verified_program(self.program, &driver, args);
                Some(
                    unless_cancelled(cancel, verify)
                        .await
                        .ok_or_else(stopped)??,
                )
            }
            None => None,
        };
        let mut cmd = match &verified {
            Some(program) => program.command(),
            None => tokio::process::Command::new(self.program),
        };
        clean_environment(&mut cmd);
        if self.access.is_none() {
            agent_folders(&mut cmd, |name| std::env::var_os(name));
        }
        // Only a program on its own sign-in may have a bounded diagnostic classified.
        let classify = self.access.is_none()
            && matches!(driver, Driver::Cli(cli) if cli.diagnoses(self.resume.is_some()));
        cmd.args(args)
            .current_dir(self.cwd)
            .kill_on_drop(true)
            .stdin(match driver {
                Driver::Cli(_) => Stdio::null(),
                Driver::Acp => Stdio::piped(),
            })
            .stdout(Stdio::piped())
            .stderr(if classify {
                Stdio::piped()
            } else {
                Stdio::null()
            });
        // Hold the watch read lock through the synchronous spawn. A concurrent
        // cancellation either wins here or applies to an already launched child.
        let guard = cancel.borrow();
        if *guard {
            return Err(stopped());
        }
        self.may_go()?;
        match verified {
            Some(program) => program.spawn(cmd),
            None => cmd
                .spawn()
                .map(|child| AgentChild {
                    child,
                    #[cfg(target_os = "linux")]
                    _image: None,
                })
                .map_err(|e| ChatError::Invalid(format!("The agent could not start: {e}"))),
        }
    }
}

/// Waits for the turn to be cancelled; never resolves otherwise.
pub(in crate::chat) async fn wait_cancel(cancel: &mut tokio::sync::watch::Receiver<bool>) {
    loop {
        if *cancel.borrow() {
            return;
        }
        if cancel.changed().await.is_err() {
            std::future::pending::<()>().await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn protocol_frames_are_bounded_and_valid_utf8() {
        let mut lines = &b"one\ntwo"[..];
        assert_eq!(
            next_frame(&mut lines).await.unwrap().as_deref(),
            Some("one\n")
        );
        assert_eq!(
            next_frame(&mut lines).await.unwrap().as_deref(),
            Some("two")
        );
        assert!(next_frame(&mut lines).await.unwrap().is_none());
        for bytes in [&b"private\xff\n"[..], &b"private\xc3"[..]] {
            let err = next_frame(&mut &bytes[..]).await.unwrap_err();
            assert!(!err.to_string().contains("private"));
        }
        let huge = vec![b'x'; MAX_FRAME as usize + 100];
        let mut rest = huge.as_slice();
        assert!(next_frame(&mut rest).await.is_err());
        assert_eq!(rest.len(), 99);
    }

    #[tokio::test]
    async fn cancellation_skips_lookup_and_drops_in_flight_verification() {
        let (_tx, mut rx) = watch::channel(true);
        let lookup = async { panic!("a cancelled turn must never begin lookup") };
        assert!(unless_cancelled(&mut rx, lookup).await.is_none());

        let (tx, mut rx) = watch::channel(false);
        let (release, mut dropped) = tokio::sync::oneshot::channel::<()>();
        let verify = async move {
            let _guard = release;
            tx.send(true).unwrap();
            std::future::pending::<()>().await;
            panic!("a cancelled verification must not launch")
        };
        assert!(unless_cancelled(&mut rx, verify).await.is_none());
        assert!(matches!(
            dropped.try_recv(),
            Err(tokio::sync::oneshot::error::TryRecvError::Closed)
        ));
    }

    #[tokio::test]
    async fn cancellation_is_checked_again_at_the_shared_spawn_boundary() {
        let prompt = Prompt {
            latest: "now".into(),
            full: "history".into(),
        };
        let spec = RunSpec {
            access: None,
            pass: &crate::chat::agent_process::fakes::open(),
            program: Path::new("missing/never-open"),
            args: &[],
            cwd: Path::new("."),
            prompt: &prompt,
            resume: None,
        };
        let (tx, mut rx) = watch::channel(false);
        tx.send(true).unwrap();
        for driver in [
            Driver::Acp,
            Driver::Cli(super::super::agent_cli::find("agentcli/gemini").unwrap()),
        ] {
            let error = spec.spawn(&[], driver, &mut rx).await.unwrap_err();
            assert_eq!(error.to_string(), "The agent closed before answering.");
        }
    }

    #[test]
    fn task_variables_are_withheld() {
        for name in [
            "PORT",
            "port",
            "CORTEX_ENV_DIR",
            "cortex_port_api",
            "CORTEX_PORT",
        ] {
            assert!(withheld(name), "{name}");
        }
        for name in ["HOME", "PATH", "CORTEXT", "PORTS", "ANTHROPIC_API_KEY"] {
            assert!(!withheld(name), "{name}");
        }
    }

    #[test]
    fn what_the_chat_says_when_an_agent_fails_is_translated() {
        use crate::chat::ui_language::untranslated;
        let hint = signed_out_of("{0}", &signed_out()).unwrap().to_string();
        for text in [REFUSED, CLOSED, hint.as_str()] {
            assert_eq!(untranslated(text), Vec::<&str>::new(), "{text}");
        }
    }

    #[test]
    fn a_relative_agent_folder_is_not_passed_on() {
        let mut cmd = tokio::process::Command::new("unused");
        agent_folders(&mut cmd, |_| Some("moved".into()));
        assert_eq!(cmd.as_std().get_envs().count(), 0);
    }

    #[test]
    fn costs_are_read_only_when_sane() {
        let c = Cost::from_json(&serde_json::json!({"amount": 0.5, "currency": "usd"})).unwrap();
        assert_eq!((c.amount, c.currency.as_str()), (0.5, "USD"));
        assert!(Cost::from_json(&serde_json::json!({"amount": -1, "currency": "USD"})).is_none());
        assert!(
            Cost::from_json(&serde_json::json!({"amount": 1, "currency": "dollars"})).is_none()
        );
        assert!(Cost::from_json(&serde_json::json!({"amount": 1})).is_none());
        assert!(Cost::usd(f64::NAN).is_none());
    }
}

/// Fake agents for tests: executable scripts, and running them past "Text file busy".
#[cfg(test)]
pub(in crate::chat) mod fakes {
    use std::future::Future;
    use std::path::{Path, PathBuf};

    use crate::chat::error::ChatError;

    /// Lets everything go.
    pub(in crate::chat) fn open() -> crate::chat::egress::Pass {
        crate::chat::egress::Pass::by(|_| Ok(()))
    }

    /// `python3`, when this computer has it; tests of fake agents skip without it.
    pub(in crate::chat) fn python() -> Option<PathBuf> {
        let path = std::env::var_os("PATH")?;
        std::env::split_paths(&path)
            .map(|d| d.join("python3"))
            .find(|p| p.is_file())
    }

    /// Writes an executable script `name` in `dir` that runs `body` with `python3`.
    #[cfg(unix)]
    pub(in crate::chat) fn script(dir: &Path, name: &str, python: &Path, body: &str) -> PathBuf {
        use std::os::unix::fs::PermissionsExt as _;
        let path = dir.join(name);
        std::fs::write(&path, format!("#!{}\n{body}", python.display())).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    /// Runs `attempt` again while starting the script fails with "Text file busy": another test
    /// thread can be between fork and exec with the script's write handle inherited.
    pub(in crate::chat) async fn past_busy<T, F, Fut>(mut attempt: F) -> Result<T, ChatError>
    where
        F: FnMut() -> Fut,
        Fut: Future<Output = Result<T, ChatError>>,
    {
        for _ in 0..50 {
            match attempt().await {
                Err(e) if e.to_string().contains("Text file busy") => {
                    tokio::time::sleep(std::time::Duration::from_millis(20)).await;
                }
                other => return other,
            }
        }
        attempt().await
    }

    /// The calls a fake agent logged, one JSON object per line.
    pub(in crate::chat) fn calls(log: &Path) -> Vec<serde_json::Value> {
        std::fs::read_to_string(log)
            .unwrap_or_default()
            .lines()
            .filter_map(|l| serde_json::from_str(l).ok())
            .collect()
    }
}
