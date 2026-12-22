//! Coding agents that run as command-line programs (Claude Code, Codex, Gemini CLI) as models
//! a chat can use, as LobeHub, Osaurus and OpenBot offer. A turn runs the program once,
//! non-interactively, in the chat's folder (or a folder of its own); its answer streams into the
//! chat. Claude Code and Codex print JSON events, from which the answer, the session id (to
//! resume with `--resume` / `exec resume` next time) and the usage they report are read; Gemini
//! CLI prints text and cannot resume. The program works with its own tools, login and permission
//! settings; Cortex's tools are not offered to it. The turn itself is `turn/external_turn.rs`.

use crate::chat::error::ChatError;
use std::future::Future;
use std::path::{Path, PathBuf};

use log::warn;
use rig_core::completion::Message;
use serde_json::Value;
use tokio::io::{AsyncReadExt, BufReader};
use tokio::sync::watch;
use tokio::time::{timeout, Duration};

use super::agent_process::{
    self, refused as failed, Cost, Prompt, Reported, Resume, RunOutcome, RunSpec,
};
use crate::chat::providers::ModelView;
use crate::chat::store::{self, Conversation};

/// The vendor part of these models' references: `agentcli/claude-code`.
pub const VENDOR: &str = "agentcli";

/// How a program's output reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Output {
    /// Plain text: the answer, as it comes. No session, no usage.
    Text,
    /// Claude Code's `--output-format stream-json`.
    ClaudeStream,
    /// Codex's `exec --json`.
    CodexJson,
}

pub struct Cli {
    pub id: &'static str,
    pub name: &'static str,
    pub program: &'static str,
    pub output: Output,
}

pub const CLIS: &[Cli] = &[
    Cli {
        id: "claude-code",
        name: "Claude Agent",
        program: "claude",
        output: Output::ClaudeStream,
    },
    Cli {
        id: "codex",
        name: "Codex",
        program: "codex",
        output: Output::CodexJson,
    },
    Cli {
        id: "gemini",
        name: "Gemini CLI",
        program: "gemini",
        output: Output::Text,
    },
];

impl Cli {
    /// Whether what the program prints to stderr can say why it did not start: a lost session,
    /// or for Codex also a missing sign-in. The others report that another way.
    pub(super) fn diagnoses(&self, resuming: bool) -> bool {
        resuming || self.output == Output::CodexJson
    }
}

/// Gemini CLI's exit code for a missing or refused sign-in (`FATAL_AUTHENTICATION_ERROR`).
const GEMINI_SIGNED_OUT: i32 = 41;

/// Characters of earlier conversation passed with a prompt that starts a session.
const HISTORY_CHARS: usize = 40_000;
/// Longest a run may take.
const TIMEOUT_SECS: u64 = 30 * 60;

pub fn find(reference: &str) -> Option<&'static Cli> {
    let id = reference.strip_prefix(VENDOR)?.strip_prefix('/')?;
    CLIS.iter().find(|c| c.id == id)
}

/// Where a program is on `PATH`, if it is installed.
fn locate(program: &str) -> Option<PathBuf> {
    let path = agent_process::search_path()?;
    let mut paths = std::env::split_paths(&path)
        .filter(|dir| dir.is_absolute())
        .flat_map(|dir| {
            let p = dir.join(program);
            #[cfg(windows)]
            {
                [p.with_extension("exe"), p.with_extension("cmd")]
            }
            #[cfg(not(windows))]
            [p]
        });
    paths.find(|p| p.is_file() && is_executable(p))
}

#[cfg(unix)]
pub(super) fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt as _;
    path.metadata()
        .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
pub(super) fn is_executable(path: &Path) -> bool {
    path.is_file() || path.with_extension("exe").is_file() || path.with_extension("cmd").is_file()
}

/// The program that runs `cli`, or why it cannot run.
pub(in crate::chat) fn program(cli: &Cli) -> Result<PathBuf, ChatError> {
    locate(cli.program).ok_or_else(|| {
        ChatError::Invalid(format!(
            "{} is not installed: `{}` was not found on PATH.",
            cli.name, cli.program
        ))
    })
}

/// Whether the program can go on with an earlier session.
pub(in crate::chat) fn can_resume(cli: &Cli) -> bool {
    cli.output != Output::Text
}

/// The agent programs installed on this computer, as models.
pub(in crate::chat) fn installed() -> Vec<ModelView> {
    CLIS.iter()
        .filter(|c| locate(c.program).is_some())
        .map(|c| ModelView {
            reference: format!("{VENDOR}/{}", c.id),
            vendor: VENDOR.into(),
            provider_label: "Agent programs".into(),
            id: c.id.into(),
            name: c.name.into(),
            reasoning: false,
            tools: false,
            context_window: None,
        })
        .collect()
}

/// The command line for one non-interactive run, resuming `resume` when given.
pub(in crate::chat) fn args(cli: &Cli, prompt: &str, resume: Option<&str>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    match cli.output {
        Output::ClaudeStream => {
            out.extend(["-p".into(), prompt.into()]);
            out.extend(["--output-format", "stream-json", "--verbose"].map(String::from));
            if let Some(id) = resume {
                out.extend(["--resume".into(), id.into()]);
            }
        }
        Output::CodexJson => {
            out.extend(["exec", "--json", "--skip-git-repo-check"].map(String::from));
            if let Some(id) = resume {
                out.extend(["resume".into(), id.into()]);
            }
            out.push(prompt.into());
        }
        Output::Text => out.extend(["-p".into(), prompt.into()]),
    }
    out
}

/// The prompt: the conversation so far, then what the user says now (for a new session), and
/// what the user says now alone (for a resumed one).
pub(in crate::chat) fn prompt(conversation: &Conversation) -> Prompt {
    let Some(last) = store::last_prompt(conversation) else {
        return Prompt {
            full: String::new(),
            latest: String::new(),
        };
    };
    let now = match &conversation.messages[last] {
        Message::User { content } => content
            .iter()
            .filter_map(|c| match c {
                rig_core::completion::message::UserContent::Text(t) => Some(t.text.as_str()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    };
    let mut earlier = conversation.clone();
    earlier.messages.truncate(last);
    let history = crate::chat::store::chat_transcript(&earlier, HISTORY_CHARS);
    let full = if earlier.messages.is_empty() || history.trim().is_empty() {
        now.clone()
    } else {
        format!("The conversation so far, for context:\n\n{history}\n\n---\n\nThe user now says:\n\n{now}")
    };
    Prompt { full, latest: now }
}

/// What the program printed, read as it comes.
#[derive(Default)]
struct Reading {
    /// Once the agent reports a failure, later output cannot turn it into success.
    failed: bool,
    /// The failure was a missing or expired sign-in.
    signed_out: bool,
    session: Option<String>,
    reported: Reported,
    /// A `result` line's answer, used when no message streamed.
    result: Option<String>,
}

impl Reading {
    /// Only documented answer fields are text. Raw diagnostics and error payloads
    /// never become a fallback answer, even when the program exits successfully.
    fn line(&mut self, output: Output, line: &str) -> Option<String> {
        let v = serde_json::from_str::<Value>(line.trim()).ok()?;
        if self.failed {
            return None;
        }
        match (output, v["type"].as_str().unwrap_or_default()) {
            (Output::ClaudeStream, "system") | (Output::CodexJson, "thread.started") => {
                if let Some(id) = v["session_id"].as_str().or(v["thread_id"].as_str()) {
                    self.session = Some(id.to_string());
                }
            }
            (Output::ClaudeStream, "assistant") => {
                if !v["error"].is_null() {
                    self.failed = true;
                    self.signed_out = v["error"] == "authentication_failed";
                    return None;
                }
                return Some(
                    v["message"]["content"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter(|c| c["type"] == "text")
                        .filter_map(|c| c["text"].as_str())
                        .collect(),
                );
            }
            (Output::ClaudeStream, "result") => self.claude_result(&v),
            (Output::CodexJson, "item.completed") => {
                let item = &v["item"];
                let kind = item["type"].as_str().or(item["item_type"].as_str());
                if matches!(kind, Some("agent_message" | "assistant_message")) {
                    return item["text"].as_str().map(str::to_owned);
                }
            }
            (Output::CodexJson, "turn.completed") => {
                // Cached input is part of input_tokens.
                let u = &v["usage"];
                let parts = ["input_tokens", "output_tokens"].map(|k| u[k].as_u64());
                if parts.iter().any(Option::is_some) {
                    let n = parts.into_iter().flatten().fold(0, u64::saturating_add);
                    self.reported.tokens =
                        Some(self.reported.tokens.unwrap_or(0).saturating_add(n));
                }
            }
            // Codex sends an `error` for each lost connection it then retries ("Reconnecting…
            // 2/5"). A turn it gives up on ends with `turn.failed` or a failed exit.
            (Output::CodexJson, "turn.failed") => {
                self.failed = true;
                self.signed_out = v["error"]["message"].as_str().is_some_and(expired_sign_in);
            }
            (Output::ClaudeStream, "error") => self.failed = true,
            _ => {}
        }
        None
    }

    /// Claude Code's last line: the session, the run's cost and tokens, and its answer.
    fn claude_result(&mut self, v: &Value) {
        if let Some(id) = v["session_id"].as_str() {
            self.session = Some(id.to_string());
        }
        self.reported.cost = v["total_cost_usd"].as_f64().and_then(Cost::usd);
        let u = &v["usage"];
        let parts = [
            "input_tokens",
            "output_tokens",
            "cache_read_input_tokens",
            "cache_creation_input_tokens",
        ]
        .map(|k| u[k].as_u64());
        if parts.iter().any(Option::is_some) {
            self.reported.tokens = Some(parts.into_iter().flatten().fold(0, u64::saturating_add));
        }
        self.failed = v["is_error"] == true
            || v["subtype"]
                .as_str()
                .is_some_and(|s| s.starts_with("error"));
        if !self.failed {
            self.result = v["result"].as_str().map(str::to_owned);
        }
    }
}

/// Codex ends the turn with one of a few such sentences when its saved sign-in no longer works.
fn expired_sign_in(message: &str) -> bool {
    message.starts_with("Your access token could not be refreshed")
        && message.ends_with("sign in again.")
}

/// What a program's diagnostics said, in the only forms Cortex knows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Said {
    #[default]
    Nothing,
    MissingSession,
    SignedOut,
}

/// Reads one line of diagnostics. Codex without a sign-in stops before its first event.
fn classify(output: Output, line: &str, id: Option<&str>) -> Said {
    if output == Output::CodexJson && line.starts_with("Error: Not logged in.") {
        Said::SignedOut
    } else if id.is_some_and(|id| says_missing(output, line, id)) {
        Said::MissingSession
    } else {
        Said::Nothing
    }
}

/// Whether one line of diagnostics says exactly that session `id` is gone, as Claude Code and
/// Codex word it. Any other failure is not a reason to send the chat again.
fn says_missing(output: Output, line: &str, id: &str) -> bool {
    if id.trim().is_empty() || id.contains(['\r', '\n']) {
        return false;
    }
    match output {
        Output::ClaudeStream => {
            line.strip_prefix("No conversation found with session ID: ") == Some(id)
        }
        Output::CodexJson => line
            .strip_prefix("Error: ")
            .and_then(|l| l.split_once("no rollout found for thread id "))
            .and_then(|(_, rest)| rest.strip_prefix(id))
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(' ')),
        Output::Text => false,
    }
}

/// Claude Code also reports a missing session as its only event: a failed result, no turn run.
fn missing_result(output: Output, line: &str, id: &str) -> bool {
    output == Output::ClaudeStream
        && serde_json::from_str::<Value>(line.trim()).is_ok_and(|v| {
            v["type"] == "result"
                && v["is_error"] == true
                && v["num_turns"].as_u64().unwrap_or(0) == 0
                && v["errors"].as_array().is_some_and(|errors| {
                    matches!(errors.as_slice(), [Value::String(e)] if says_missing(output, e, id))
                })
        })
}

/// Filter the original fragments before adding paragraph separators. Remember the
/// boundaries inside a possible key prefix so safe text retains its formatting.
#[derive(Default)]
struct Answer {
    pending: String,
    breaks: std::collections::VecDeque<usize>,
    received: usize,
    nonblank: bool,
}

impl Answer {
    fn push(
        &mut self,
        text: &str,
        paragraph: bool,
        filter: impl FnOnce(&mut String, &str) -> Result<String, ChatError>,
        on_text: &mut impl FnMut(String),
    ) -> Result<(), ChatError> {
        if text.is_empty() {
            return Ok(());
        }
        let safe = filter(&mut self.pending, text)?;
        if paragraph && self.received > 0 {
            self.breaks.push_back(self.received);
        }
        self.received += text.len();
        self.nonblank |= !text.trim().is_empty();
        self.emit(safe, on_text);
        Ok(())
    }

    fn emit(&mut self, mut safe: String, on_text: &mut impl FnMut(String)) {
        if safe.is_empty() {
            return;
        }
        let end = self.received - self.pending.len();
        let start = end - safe.len();
        let mut added = 0;
        while let Some(at) = self.breaks.pop_front_if(|at| *at < end) {
            safe.insert_str(at - start + added, "\n\n");
            added += 2;
        }
        on_text(safe);
    }

    fn finish(mut self, on_text: &mut impl FnMut(String)) {
        let tail = std::mem::take(&mut self.pending);
        self.emit(tail, on_text);
    }
}

/// Keep only a partial UTF-8 character between reads. Invalid bytes cannot be
/// skipped: that would change the stream inspected by the credential filter.
async fn read_text(
    mut stdout: tokio::process::ChildStdout,
    mut emit: impl FnMut(&str) -> Result<(), ChatError>,
) -> Result<(), ChatError> {
    let mut buf = [0; 4096];
    let mut used = 0;
    loop {
        let n = stdout.read(&mut buf[used..]).await.map_err(|_| failed())?;
        if n == 0 {
            return if used == 0 { Ok(()) } else { Err(failed()) };
        }
        used += n;
        let valid = match std::str::from_utf8(&buf[..used]) {
            Ok(text) => text,
            Err(e) if e.error_len().is_none() => {
                std::str::from_utf8(&buf[..e.valid_up_to()]).map_err(|_| failed())?
            }
            Err(_) => return Err(failed()),
        };
        emit(valid)?;
        let count = valid.len();
        buf.copy_within(count..used, 0);
        used -= count;
    }
}

/// Only runs on the agent's own sign-in have a stderr pipe. Drain it concurrently, keep a
/// fixed amount and expose just the exact classification, never any diagnostic text.
async fn diagnose(
    output: Output,
    stderr: Option<tokio::process::ChildStderr>,
    id: Option<&str>,
) -> Said {
    let Some(mut stderr) = stderr else {
        return Said::Nothing;
    };
    // Codex prints its warnings and log lines before the error.
    let mut buf = vec![0; 16 * 1024];
    let mut used = 0;
    while used < buf.len() {
        match stderr.read(&mut buf[used..]).await {
            Ok(0) => {
                return std::str::from_utf8(&buf[..used])
                    .unwrap_or_default()
                    .lines()
                    .map(|line| classify(output, line, id))
                    .find(|said| *said != Said::Nothing)
                    .unwrap_or_default()
            }
            Ok(n) => used += n,
            Err(_) => return Said::Nothing,
        }
    }
    let _ = tokio::io::copy(&mut stderr, &mut tokio::io::sink()).await;
    Said::Nothing
}

/// Drain both pipes concurrently. After stdout closes, give the child and any
/// inherited stderr pipe a single exit deadline. A read failure stops both waits. Only a failed
/// run needs its diagnostic: something it left running can hold the pipe open after a good one.
async fn finish_process(
    read: impl Future<Output = Result<(), ChatError>>,
    diagnostic: impl Future<Output = Said>,
    wait: impl Future<Output = std::io::Result<std::process::ExitStatus>>,
) -> Result<(std::process::ExitStatus, Said), ChatError> {
    tokio::pin!(diagnostic, read, wait);
    let mut said = tokio::select! {
        result = &mut read => { result?; None }
        said = &mut diagnostic => { read.await?; Some(said) }
    };
    timeout(Duration::from_secs(5), async {
        let status = loop {
            tokio::select! {
                status = &mut wait => break status.map_err(|_| failed())?,
                value = &mut diagnostic, if said.is_none() => said = Some(value),
            }
        };
        let said = match said {
            Some(said) => said,
            None if status.success() => Said::Nothing,
            None => diagnostic.await,
        };
        Ok((status, said))
    })
    .await
    .map_err(|_| failed())?
}

/// False means a positively identified missing login session, before any output.
async fn run_once(
    cli: &Cli,
    spec: RunSpec<'_>,
    reading: &mut Reading,
    on_text: &mut impl FnMut(String),
    cancel: &mut watch::Receiver<bool>,
) -> Result<bool, ChatError> {
    let prompt = if spec.resume.is_some() {
        &spec.prompt.latest
    } else {
        &spec.prompt.full
    };
    let args = args(cli, prompt, spec.resume);
    let mut child = spec
        .spawn(&args, agent_process::Driver::Cli(cli), cancel)
        .await?;
    let stdout = child.stdout.take().ok_or_else(failed)?;
    let stderr = child.stderr.take();
    let mut answer = Answer::default();
    let mut saw_output = false;
    let mut gone = false;
    // Plain output can be a failure diagnostic. For provider runs hold at most
    // one frame of filtered text until a successful exit confirms the answer.
    let mut plain = String::new();
    let filter = |pending: &mut String, text: &str| match spec.access {
        Some(access) => access.filter(pending, text),
        None => Ok(text.to_owned()),
    };
    let read = async {
        if cli.output == Output::Text {
            read_text(stdout, |text| {
                if spec.access.is_none() {
                    return answer.push(text, false, filter, on_text);
                }
                if answer.received.saturating_add(text.len()) as u64 > agent_process::MAX_FRAME {
                    return Err(failed());
                }
                answer.push(text, false, filter, &mut |chunk| plain.push_str(&chunk))
            })
            .await?;
        } else {
            let mut lines = BufReader::new(stdout);
            while let Some(line) = agent_process::next_frame(&mut lines).await? {
                if gone {
                    return Err(failed());
                }
                gone = !saw_output
                    && spec
                        .resume
                        .is_some_and(|id| missing_result(cli.output, &line, id));
                saw_output = true;
                if gone {
                    continue;
                }
                if let Some(text) = reading.line(cli.output, &line) {
                    answer.push(&text, true, filter, on_text)?;
                }
                if reading.failed {
                    // With a grant the key was refused, and signing in would not change that.
                    return Err(if reading.signed_out && spec.access.is_none() {
                        agent_process::signed_out()
                    } else {
                        failed()
                    });
                }
            }
        }
        Ok::<(), ChatError>(())
    };
    let (status, said) = finish_process(
        read,
        diagnose(cli.output, stderr, spec.resume),
        child.wait(),
    )
    .await?;
    // Any output at all means the session was opened, unless it only said the session is gone.
    let missing = gone || (said == Said::MissingSession && !saw_output);
    if !status.success() {
        if missing && status.code() == Some(1) {
            return Ok(false);
        }
        let signed_out = (said == Said::SignedOut && !saw_output)
            || (cli.output == Output::Text && status.code() == Some(GEMINI_SIGNED_OUT));
        return Err(if signed_out && spec.access.is_none() {
            agent_process::signed_out()
        } else {
            failed()
        });
    }
    if gone {
        return Err(failed());
    }
    if answer.received == 0 {
        if let Some(result) = reading.result.take() {
            answer.push(&result, false, filter, on_text)?;
        }
    }
    if !answer.nonblank {
        return Err(ChatError::Invalid(format!("{} gave no answer.", cli.name)));
    }
    if let Some(access) = spec.access {
        access.check(reading.session.as_deref().unwrap_or_default())?;
    }
    if !plain.is_empty() {
        on_text(plain);
    }
    answer.finish(on_text);
    Ok(true)
}

/// A provider turn always starts fresh. Only an explicit missing-session response
/// on a login resume permits a second launch with the whole chat.
pub(in crate::chat) async fn drive(
    cli: &Cli,
    mut spec: RunSpec<'_>,
    mut on_text: impl FnMut(String),
    mut cancel: watch::Receiver<bool>,
) -> Result<RunOutcome, ChatError> {
    let mut resume = match spec.resume {
        None => Resume::New,
        Some(_) if spec.access.is_some() => {
            spec.resume = None;
            Resume::Failed
        }
        Some(_) if !can_resume(cli) => {
            spec.resume = None;
            Resume::Unsupported
        }
        Some(_) => Resume::Resumed,
    };
    let mut launch = cancel.clone();
    let mut reading = Reading::default();
    let run = async {
        if run_once(cli, spec, &mut reading, &mut on_text, &mut launch).await? {
            return Ok(());
        }
        warn!("{} could not resume its session.", cli.name);
        spec.resume = None;
        resume = Resume::Failed;
        run_once(cli, spec, &mut reading, &mut on_text, &mut launch)
            .await?
            .then_some(())
            .ok_or_else(failed)
    };
    // One deadline for verification, both attempts, pipe drains and process exit.
    // Dropping the run on cancellation/error kills the child (kill_on_drop).
    let result = agent_process::unless_cancelled(
        &mut cancel,
        timeout(Duration::from_secs(TIMEOUT_SECS), run),
    )
    .await;
    let stop = match result {
        _ if *cancel.borrow() => "cancelled",
        None => "cancelled",
        Some(Ok(result)) => {
            result?;
            "end_turn"
        }
        Some(Err(_)) => {
            return Err(ChatError::Invalid(format!(
                "{} ran for 30 minutes and was stopped.",
                cli.name
            )))
        }
    };
    Ok(RunOutcome {
        stop: stop.into(),
        // Cancellation may skip the final session check. Never expose a granted id.
        session: reading.session.filter(|_| spec.access.is_none()),
        resume,
        reported: reading.reported,
    })
}

#[cfg(test)]
mod tests;
