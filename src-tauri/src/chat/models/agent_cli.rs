//! Coding agents that run as command-line programs (Claude Code, Codex, Gemini CLI) as models
//! a chat can use, as LobeHub, Osaurus and OpenBot offer. A turn runs the program once,
//! non-interactively, in the chat's folder (or a folder of its own); its answer streams into the
//! chat. Claude Code and Codex print JSON events, from which the answer, the session id (to
//! resume with `--resume` / `exec resume` next time) and the usage they report are read; Gemini
//! CLI prints text and cannot resume. The program works with its own tools, login and permission
//! settings; Cortex's tools are not offered to it. The turn itself is `turn/external_turn.rs`.

use crate::chat::error::ChatError;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use log::warn;
use rig_core::completion::Message;
use serde_json::Value;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, BufReader};
use tokio::sync::watch;

use super::agent_process::{self, Cost, Prompt, Reported, Resume, RunOutcome, RunSpec};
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
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|dir| dir.join(program))
        .find(|p| is_executable(p))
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
#[derive(Debug, Default)]
struct Reading {
    /// The answer streamed so far.
    text: String,
    /// Lines that were not the program's JSON, kept in case nothing else is an answer.
    raw: String,
    session: Option<String>,
    reported: Reported,
    /// A `result` line's answer, used when no message streamed.
    result: Option<String>,
    /// An error the program reported in its events.
    error: Option<String>,
}

impl Reading {
    fn say(&mut self, chunk: String, on_text: &mut impl FnMut(String)) {
        if chunk.is_empty() {
            return;
        }
        self.text.push_str(&chunk);
        on_text(chunk);
    }

    /// A whole message: a later one starts a new paragraph.
    fn message(&mut self, text: &str, on_text: &mut impl FnMut(String)) {
        if text.is_empty() {
            return;
        }
        let gap = if self.text.is_empty() { "" } else { "\n\n" };
        self.say(format!("{gap}{text}"), on_text);
    }

    /// One line of Claude Code's `stream-json` or Codex's `--json` output.
    fn line(&mut self, output: Output, line: &str, on_text: &mut impl FnMut(String)) {
        let Ok(v) = serde_json::from_str::<Value>(line.trim()) else {
            if !line.trim().is_empty() {
                self.raw.push_str(line);
                self.raw.push('\n');
            }
            return;
        };
        match (output, v["type"].as_str().unwrap_or_default()) {
            (Output::ClaudeStream, "system") | (Output::CodexJson, "thread.started") => {
                if let Some(id) = v["session_id"].as_str().or(v["thread_id"].as_str()) {
                    self.session = Some(id.to_string());
                }
            }
            (Output::ClaudeStream, "assistant") => {
                let text: String = v["message"]["content"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|c| c["type"] == "text")
                    .filter_map(|c| c["text"].as_str())
                    .collect();
                self.message(&text, on_text);
            }
            (Output::ClaudeStream, "result") => self.claude_result(&v),
            (Output::CodexJson, "item.completed") => {
                let item = &v["item"];
                let kind = item["type"].as_str().or(item["item_type"].as_str());
                if matches!(kind, Some("agent_message" | "assistant_message")) {
                    self.message(item["text"].as_str().unwrap_or_default(), on_text);
                }
            }
            (Output::CodexJson, "turn.completed") => {
                // Cached input is part of input_tokens.
                let u = &v["usage"];
                let parts = ["input_tokens", "output_tokens"].map(|k| u[k].as_u64());
                if parts.iter().any(Option::is_some) {
                    let n: u64 = parts.iter().flatten().sum();
                    self.reported.tokens = Some(self.reported.tokens.unwrap_or(0) + n);
                }
            }
            (Output::CodexJson, "turn.failed" | "error") => {
                self.error = v["error"]["message"]
                    .as_str()
                    .or(v["message"].as_str())
                    .map(str::to_string);
            }
            _ => {}
        }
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
            self.reported.tokens = Some(parts.iter().flatten().sum());
        }
        let text = v["result"].as_str().map(str::to_string);
        if v["is_error"] == true {
            self.error = text;
        } else {
            self.result = text;
        }
    }
}

/// One run of the program: what it said, and how it ended.
struct Once {
    reading: Reading,
    cancelled: bool,
    succeeded: bool,
    stderr: String,
}

/// Streams plain text as it comes, whole UTF-8 characters only; returns whether it was cut short
/// (cancelled, or out of time).
async fn read_text(
    stdout: &mut tokio::process::ChildStdout,
    reading: &mut Reading,
    on_text: &mut impl FnMut(String),
    cancel: &mut watch::Receiver<bool>,
    deadline: std::pin::Pin<&mut tokio::time::Sleep>,
) -> Result<Option<Cut>, ChatError> {
    let mut deadline = deadline;
    let mut buf = vec![0u8; 4096];
    let mut pending: Vec<u8> = Vec::new();
    loop {
        tokio::select! {
            read = stdout.read(&mut buf) => {
                let n = read.map_err(ChatError::internal)?;
                if n == 0 {
                    return Ok(None);
                }
                pending.extend_from_slice(&buf[..n]);
                // A split character waits for its other bytes.
                let valid = match std::str::from_utf8(&pending) {
                    Ok(_) => pending.len(),
                    Err(e) => e.valid_up_to(),
                };
                let chunk = String::from_utf8_lossy(&pending[..valid]).into_owned();
                pending.drain(..valid);
                reading.say(chunk, on_text);
            }
            () = agent_process::wait_cancel(cancel) => return Ok(Some(Cut::Cancelled)),
            () = &mut deadline => return Ok(Some(Cut::TimedOut)),
        }
    }
}

/// Why a run stopped before the program ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Cut {
    Cancelled,
    TimedOut,
}

/// Reads the program's JSON lines; returns whether it was cut short.
async fn read_lines(
    output: Output,
    stdout: tokio::process::ChildStdout,
    reading: &mut Reading,
    on_text: &mut impl FnMut(String),
    cancel: &mut watch::Receiver<bool>,
    deadline: std::pin::Pin<&mut tokio::time::Sleep>,
) -> Result<Option<Cut>, ChatError> {
    let mut deadline = deadline;
    let mut lines = BufReader::new(stdout).lines();
    let cut = loop {
        tokio::select! {
            line = lines.next_line() => match line.map_err(ChatError::internal)? {
                Some(line) => reading.line(output, &line, on_text),
                None => break None,
            },
            () = agent_process::wait_cancel(cancel) => break Some(Cut::Cancelled),
            () = &mut deadline => break Some(Cut::TimedOut),
        }
    };
    // Nothing streamed: the result line's answer, else what the program printed that was not its
    // JSON (an older or newer format), so a format change loses the session, not the answer.
    if reading.text.is_empty() {
        let fallback = reading
            .result
            .take()
            .unwrap_or_else(|| std::mem::take(&mut reading.raw));
        reading.say(fallback, on_text);
    }
    Ok(cut)
}

async fn run_once(
    cli: &Cli,
    spec: &RunSpec<'_>,
    args: Vec<String>,
    on_text: &mut impl FnMut(String),
    cancel: &mut watch::Receiver<bool>,
) -> Result<Once, ChatError> {
    let mut child = agent_process::command(spec.program, &args, spec.cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| ChatError::Invalid(format!("{} could not start: {e}", cli.name)))?;
    let mut stdout = child
        .stdout
        .take()
        .ok_or_else(|| ChatError::Invalid("no output".into()))?;
    let mut stderr = child
        .stderr
        .take()
        .ok_or_else(|| ChatError::Invalid("no output".into()))?;
    let errors = tokio::spawn(async move {
        let mut text = String::new();
        let _ = stderr.read_to_string(&mut text).await;
        text
    });
    let mut reading = Reading::default();
    let deadline = tokio::time::sleep(std::time::Duration::from_secs(TIMEOUT_SECS));
    tokio::pin!(deadline);
    let cut = if cli.output == Output::Text {
        read_text(&mut stdout, &mut reading, on_text, cancel, deadline).await?
    } else {
        read_lines(cli.output, stdout, &mut reading, on_text, cancel, deadline).await?
    };
    if cut.is_some() {
        let _ = child.kill().await;
    }
    let status = child.wait().await.ok();
    let mut stderr = errors.await.unwrap_or_default();
    if cut == Some(Cut::TimedOut) {
        stderr = format!("{} ran for 30 minutes and was stopped.", cli.name);
    } else if let Some(e) = reading.error.take() {
        stderr = format!("{e}\n{stderr}");
    }
    Ok(Once {
        reading,
        cancelled: cut == Some(Cut::Cancelled),
        succeeded: cut.is_none() && status.is_some_and(|s| s.success()),
        stderr,
    })
}

/// Runs one turn with the program: resuming the stored session when the program can (with the
/// new message only), else a new session with the whole chat. A resume that ends with no answer
/// and a failure (the session is gone) runs once more as a new session; the failed attempt
/// produced nothing.
pub(in crate::chat) async fn drive(
    cli: &Cli,
    spec: RunSpec<'_>,
    mut on_text: impl FnMut(String),
    mut cancel: watch::Receiver<bool>,
) -> Result<RunOutcome, ChatError> {
    let (mut once, mut resume) = match spec.resume {
        Some(id) if can_resume(cli) => {
            let args = args(cli, &spec.prompt.latest, Some(id));
            (
                run_once(cli, &spec, args, &mut on_text, &mut cancel).await?,
                Resume::Resumed,
            )
        }
        stored => {
            let args = args(cli, &spec.prompt.full, None);
            let resume = if stored.is_some() {
                Resume::Unsupported
            } else {
                Resume::New
            };
            (
                run_once(cli, &spec, args, &mut on_text, &mut cancel).await?,
                resume,
            )
        }
    };
    if resume == Resume::Resumed
        && !once.cancelled
        && !once.succeeded
        && once.reading.text.trim().is_empty()
    {
        warn!(
            "{} could not resume its session: {}",
            cli.name,
            agent_process::tail(&once.stderr, 300)
        );
        let args = args(cli, &spec.prompt.full, None);
        once = run_once(cli, &spec, args, &mut on_text, &mut cancel).await?;
        resume = Resume::Failed;
    }
    if !once.cancelled && once.reading.text.trim().is_empty() {
        let detail = agent_process::tail(&once.stderr, 600);
        warn!("{} gave no answer: {detail}", cli.name);
        return Err(if detail.is_empty() {
            ChatError::Invalid(format!("{} gave no answer.", cli.name))
        } else {
            ChatError::Invalid(format!("{} gave no answer: {detail}", cli.name))
        });
    }
    Ok(RunOutcome {
        stop: if once.cancelled {
            "cancelled".into()
        } else {
            "end_turn".into()
        },
        session: once.reading.session,
        resume,
        reported: once.reading.reported,
    })
}

#[cfg(test)]
mod tests;
