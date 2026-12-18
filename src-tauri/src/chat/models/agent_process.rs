//! What the two kinds of external coding agent (ACP agents, `acp.rs`, and agent programs,
//! `agent_cli.rs`) share: the prompt a run sends, how its session began, what it reported it
//! spent, and the process itself, started with an environment that never carries a code task's
//! variables (R3.10, design D6).

use std::path::Path;

use serde::{Deserialize, Serialize};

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
#[derive(Debug, Clone, Copy)]
pub struct RunSpec<'a> {
    pub program: &'a Path,
    pub args: &'a [String],
    pub cwd: &'a Path,
    pub prompt: &'a Prompt,
    /// The session id kept from an earlier run of this chat with this agent.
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

/// The agent's process: in `cwd`, killed when dropped, with the app's environment minus what
/// [`withheld`] keeps back. Nothing of a code task's environment is added.
pub(in crate::chat) fn command(
    program: &Path,
    args: &[String],
    cwd: &Path,
) -> tokio::process::Command {
    let mut cmd = tokio::process::Command::new(program);
    cmd.args(args).current_dir(cwd).kill_on_drop(true);
    for (name, _) in std::env::vars_os() {
        if name.to_str().is_some_and(withheld) {
            cmd.env_remove(&name);
        }
    }
    cmd
}

/// The last `max` characters of `text`, trimmed, for an error message.
pub(in crate::chat) fn tail(text: &str, max: usize) -> String {
    let t = text.trim();
    let skip = t.chars().count().saturating_sub(max);
    t.chars().skip(skip).collect()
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
