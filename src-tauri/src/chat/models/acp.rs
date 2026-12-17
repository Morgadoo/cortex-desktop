//! Agents that speak the Agent Client Protocol (ACP, from Zed) as models a chat can use, as
//! OpenBot offers: Claude Code (`claude-code-acp`), Codex (`codex-acp`), Gemini CLI
//! (`gemini --experimental-acp`) or any agent the user adds by command. A turn starts the agent,
//! loads the session it kept for the chat (`session/load`, when the agent can) or opens a new one
//! in the chat's folder, and sends the prompt over JSON-RPC on stdio; its message and thoughts
//! stream back, its tool calls show as notes, its permission requests go to the user, and the
//! usage it reports is read. The turn itself, with the chat and its code task, is
//! `turn/external_turn.rs`.

use crate::chat::error::ChatError;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use log::warn;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::sync::watch;

use super::agent_process::{self, Cost, Reported, Resume, RunOutcome, RunSpec};
use crate::chat::providers::ModelView;
use crate::chat::store;

pub const VENDOR: &str = "acp";
const TIMEOUT_SECS: u64 = 30 * 60;

/// An ACP agent: how to start it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AcpAgent {
    pub id: String,
    pub name: String,
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
}

/// Agents found on PATH without setup.
const KNOWN: &[(&str, &str, &str, &[&str])] = &[
    ("claude-code", "Claude Code (ACP)", "claude-code-acp", &[]),
    ("codex", "Codex (ACP)", "codex-acp", &[]),
    (
        "gemini",
        "Gemini CLI (ACP)",
        "gemini",
        &["--experimental-acp"],
    ),
];

fn path(config_dir: &Path) -> PathBuf {
    store::chat_dir(config_dir).join("acp-agents.json")
}

/// The user's own ACP agents.
pub(in crate::chat::models) fn load(config_dir: &Path) -> Vec<AcpAgent> {
    crate::chat::at_rest::read_to_string(path(config_dir))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

pub(crate) fn save(config_dir: &Path, agents: &[AcpAgent]) -> Result<(), ChatError> {
    for a in agents {
        if !store::valid_id(&a.id) || a.name.trim().is_empty() || a.command.trim().is_empty() {
            return Err(ChatError::Invalid(
                "An ACP agent needs a name and a command.".into(),
            ));
        }
    }
    store::write_json(&path(config_dir), &agents)
        .map_err(String::from)
        .map_err(ChatError::Invalid)
}

fn locate(program: &str) -> Option<PathBuf> {
    let p = Path::new(program);
    if p.is_absolute() {
        return p.is_file().then(|| p.to_path_buf());
    }
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .flat_map(|d| {
            [
                d.join(program),
                d.join(format!("{program}.exe")),
                d.join(format!("{program}.cmd")),
            ]
        })
        .find(|p| p.is_file())
}

/// Every ACP agent that can start: the user's, then the known ones installed.
pub(crate) fn all(config_dir: &Path) -> Vec<AcpAgent> {
    let mut out = load(config_dir);
    for (id, name, program, args) in KNOWN {
        if !out.iter().any(|a| a.id == *id) && locate(program).is_some() {
            out.push(AcpAgent {
                id: (*id).into(),
                name: (*name).into(),
                command: (*program).into(),
                args: args.iter().map(|s| s.to_string()).collect(),
            });
        }
    }
    out
}

pub(in crate::chat) fn models(config_dir: &Path) -> Vec<ModelView> {
    all(config_dir)
        .into_iter()
        .map(|a| ModelView {
            reference: format!("{VENDOR}/{}", a.id),
            vendor: VENDOR.into(),
            provider_label: "ACP agents".into(),
            id: a.id,
            name: a.name,
            reasoning: false,
            tools: false,
            context_window: None,
        })
        .collect()
}

pub fn find(config_dir: &Path, reference: &str) -> Option<AcpAgent> {
    let id = reference.strip_prefix(VENDOR)?.strip_prefix('/')?;
    all(config_dir).into_iter().find(|a| a.id == id)
}

/// What a turn hears from the agent.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Text(String),
    Thought(String),
    /// A tool call it started: its title, and its input (`rawInput`) when it sent one, for the
    /// activity log.
    Tool(String, Value),
}

/// The text of an ACP content block.
fn content_text(v: &Value) -> Option<String> {
    (v["type"] == "text")
        .then(|| v["text"].as_str().map(str::to_string))
        .flatten()
}

/// One `session/update` notification as an event.
pub(in crate::chat::models) fn update_event(update: &Value) -> Option<Event> {
    match update["sessionUpdate"].as_str()? {
        "agent_message_chunk" => content_text(&update["content"]).map(Event::Text),
        "agent_thought_chunk" => content_text(&update["content"]).map(Event::Thought),
        "tool_call" => Some(Event::Tool(
            update["title"].as_str().unwrap_or("A tool").to_string(),
            update["rawInput"].clone(),
        )),
        _ => None,
    }
}

/// The option a permission answer picks: the first `allow_once` (or `allow_always`) when
/// allowed, the first `reject_once` (or `reject_always`) when not.
pub(in crate::chat::models) fn pick_option(options: &Value, allow: bool) -> Option<String> {
    let opts = options.as_array()?;
    let kinds: &[&str] = if allow {
        &["allow_once", "allow_always"]
    } else {
        &["reject_once", "reject_always"]
    };
    kinds
        .iter()
        .find_map(|k| opts.iter().find(|o| o["kind"] == *k))
        .and_then(|o| o["optionId"].as_str())
        .map(str::to_string)
}

/// The program that starts `agent`, or why it cannot start.
pub(in crate::chat) fn program(agent: &AcpAgent) -> Result<PathBuf, ChatError> {
    locate(&agent.command).ok_or_else(|| {
        ChatError::Invalid(format!(
            "{} is not installed: `{}` was not found.",
            agent.name, agent.command
        ))
    })
}

/// What a usage notification adds to the run's report: ACP's `usage_update` carries the
/// session's cumulative cost, `token_usage` one model call's tokens. `usage_update.used` is the
/// context window's fill, not spending, and is ignored.
fn add_usage(update: &Value, reported: &mut Reported) -> bool {
    match update["sessionUpdate"].as_str() {
        Some("usage_update") => {
            if let Some(cost) = update.get("cost").and_then(Cost::from_json) {
                reported.session_cost = Some(cost);
            }
            true
        }
        Some("token_usage") => {
            if let Some(n) = update["usage"]["totalTokens"].as_u64() {
                reported.tokens = Some(reported.tokens.unwrap_or(0) + n);
            }
            true
        }
        _ => false,
    }
}

// The ids of our requests.
const INITIALIZE: u64 = 1;
const NEW: u64 = 2;
const PROMPT: u64 = 3;
const LOAD: u64 = 4;

/// Runs one prompt with an agent program: initialize, then load the stored session when there is
/// one and the agent can (else a new session with the whole chat), then prompt; streams events to
/// `on_event` and asks `permit` about permission requests. The history an agent replays while it
/// loads a session is not passed on: the chat already shows it.
pub(in crate::chat) async fn drive<F, P, Fut>(
    spec: RunSpec<'_>,
    mut on_event: F,
    permit: P,
    mut cancel: watch::Receiver<bool>,
) -> Result<RunOutcome, ChatError>
where
    F: FnMut(Event),
    P: Fn(Value) -> Fut,
    Fut: std::future::Future<Output = bool>,
{
    let mut child = agent_process::command(spec.program, spec.args, spec.cwd)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| ChatError::Invalid(format!("The agent could not start: {e}")))?;
    let mut stdin = child
        .stdin
        .take()
        .ok_or_else(|| ChatError::Invalid("no input".into()))?;
    let mut lines = BufReader::new(
        child
            .stdout
            .take()
            .ok_or_else(|| ChatError::Invalid("no output".into()))?,
    )
    .lines();
    let stderr = child.stderr.take();
    let errors = tokio::spawn(async move {
        let mut text = String::new();
        if let Some(mut e) = stderr {
            let _ = tokio::io::AsyncReadExt::read_to_string(&mut e, &mut text).await;
        }
        text
    });
    let send =
        async |msg: Value, stdin: &mut tokio::process::ChildStdin| -> Result<(), ChatError> {
            stdin
                .write_all(format!("{msg}\n").as_bytes())
                .await
                .map_err(|e| ChatError::Invalid(format!("The agent stopped listening: {e}")))
        };
    let cwd_text = spec.cwd.to_string_lossy().to_string();
    let new_session = json!({"jsonrpc": "2.0", "id": NEW, "method": "session/new", "params": {"cwd": cwd_text, "mcpServers": []}});
    let prompt = |session: &str, text: &str| json!({"jsonrpc": "2.0", "id": PROMPT, "method": "session/prompt", "params": {"sessionId": session, "prompt": [{"type": "text", "text": text}]}});
    send(json!({"jsonrpc": "2.0", "id": INITIALIZE, "method": "initialize", "params": {"protocolVersion": 1, "clientCapabilities": {"fs": {"readTextFile": false, "writeTextFile": false}, "terminal": false}}}), &mut stdin).await?;
    let mut session: Option<String> = None;
    let mut resume = Resume::New;
    let mut loading = false;
    let mut reported = Reported::default();
    let deadline = tokio::time::sleep(std::time::Duration::from_secs(TIMEOUT_SECS));
    tokio::pin!(deadline);
    let stop = loop {
        let line = tokio::select! {
            l = lines.next_line() => l.map_err(ChatError::internal)?,
            () = agent_process::wait_cancel(&mut cancel) => {
                if let Some(s) = &session {
                    let _ = send(json!({"jsonrpc": "2.0", "method": "session/cancel", "params": {"sessionId": s}}), &mut stdin).await;
                }
                tokio::time::sleep(std::time::Duration::from_millis(300)).await;
                break Ok("cancelled".to_string());
            }
            () = &mut deadline => break Err(ChatError::Invalid("The agent ran for 30 minutes and was stopped.".into())),
        };
        let Some(line) = line else {
            let detail = agent_process::tail(&errors.await.unwrap_or_default(), 500);
            return Err(if detail.is_empty() {
                ChatError::Invalid("The agent closed before answering.".into())
            } else {
                ChatError::Invalid(format!("The agent closed before answering: {detail}"))
            });
        };
        let Ok(msg) = serde_json::from_str::<Value>(line.trim()) else {
            continue;
        };
        // Answers to our requests.
        if msg.get("method").is_none() {
            let id = msg["id"].as_u64();
            if let Some(err) = msg.get("error") {
                // A session that will not load: a new one, with the whole chat.
                if id == Some(LOAD) {
                    warn!(
                        "the agent could not load its session: {}",
                        err["message"].as_str().unwrap_or("error")
                    );
                    loading = false;
                    resume = Resume::Failed;
                    send(new_session.clone(), &mut stdin).await?;
                    continue;
                }
                break Err(ChatError::Invalid(format!(
                    "The agent refused: {}",
                    err["message"].as_str().unwrap_or("error")
                )));
            }
            match id {
                Some(INITIALIZE) => {
                    let can_load = msg["result"]["agentCapabilities"]["loadSession"] == true;
                    match spec.resume {
                        Some(stored) if can_load => {
                            loading = true;
                            send(json!({"jsonrpc": "2.0", "id": LOAD, "method": "session/load", "params": {"sessionId": stored, "cwd": cwd_text, "mcpServers": []}}), &mut stdin).await?;
                        }
                        Some(_) => {
                            resume = Resume::Unsupported;
                            send(new_session.clone(), &mut stdin).await?;
                        }
                        None => send(new_session.clone(), &mut stdin).await?,
                    }
                }
                Some(LOAD) => {
                    loading = false;
                    resume = Resume::Resumed;
                    let s = spec.resume.unwrap_or_default().to_string();
                    send(prompt(&s, &spec.prompt.latest), &mut stdin).await?;
                    session = Some(s);
                }
                Some(NEW) => {
                    let s = msg["result"]["sessionId"]
                        .as_str()
                        .ok_or_else(|| ChatError::Invalid("The agent opened no session.".into()))?
                        .to_string();
                    send(prompt(&s, &spec.prompt.full), &mut stdin).await?;
                    session = Some(s);
                }
                Some(PROMPT) => {
                    if let Some(n) = msg["result"]["usage"]["totalTokens"].as_u64() {
                        // The turn's own total wins over the calls added up.
                        reported.tokens = Some(n);
                    }
                    break Ok(msg["result"]["stopReason"]
                        .as_str()
                        .unwrap_or("end_turn")
                        .to_string());
                }
                _ => {}
            }
            continue;
        }
        let method = msg["method"].as_str().unwrap_or_default();
        match (method, msg.get("id")) {
            ("session/update", None) => {
                let update = &msg["params"]["update"];
                if loading || add_usage(update, &mut reported) {
                    continue;
                }
                if let Some(e) = update_event(update) {
                    on_event(e);
                }
            }
            ("session/request_permission", Some(id)) => {
                let allowed = permit(msg["params"].clone()).await;
                let outcome = match pick_option(&msg["params"]["options"], allowed) {
                    Some(option) => json!({"outcome": "selected", "optionId": option}),
                    None => json!({"outcome": "cancelled"}),
                };
                send(json!({"jsonrpc": "2.0", "id": id, "result": {"outcome": outcome}}), &mut stdin).await?;
            }
            // We offered no file system or terminal; anything else is not supported.
            (_, Some(id)) => send(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": "Not supported by this client"}}), &mut stdin).await?,
            _ => {}
        }
    };
    let _ = child.kill().await;
    stop.map(|stop| RunOutcome {
        stop,
        session,
        resume,
        reported,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn updates_and_permissions() {
        assert_eq!(
            update_event(
                &json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "Hi"}})
            ),
            Some(Event::Text("Hi".into()))
        );
        assert_eq!(
            update_event(
                &json!({"sessionUpdate": "agent_thought_chunk", "content": {"type": "text", "text": "hmm"}})
            ),
            Some(Event::Thought("hmm".into()))
        );
        assert_eq!(
            update_event(
                &json!({"sessionUpdate": "tool_call", "toolCallId": "1", "title": "Read main.rs"})
            ),
            Some(Event::Tool("Read main.rs".into(), Value::Null))
        );
        assert_eq!(
            update_event(&json!({"sessionUpdate": "plan", "entries": []})),
            None
        );
        let options = json!([{"optionId": "a1", "kind": "allow_always"}, {"optionId": "a0", "kind": "allow_once"}, {"optionId": "r0", "kind": "reject_once"}]);
        assert_eq!(pick_option(&options, true).as_deref(), Some("a0"));
        assert_eq!(pick_option(&options, false).as_deref(), Some("r0"));
        assert_eq!(pick_option(&json!([]), true), None);
        let dir = tempfile::tempdir().unwrap();
        save(
            dir.path(),
            &[AcpAgent {
                id: "mine".into(),
                name: "Mine".into(),
                command: "/opt/mine".into(),
                args: vec![],
            }],
        )
        .unwrap();
        assert_eq!(load(dir.path())[0].name, "Mine");
        assert!(save(
            dir.path(),
            &[AcpAgent {
                id: "x".into(),
                name: " ".into(),
                command: "c".into(),
                args: vec![]
            }]
        )
        .is_err());
    }

    /// A stand-in agent that speaks the protocol: answers, thinks, asks permission once.
    #[cfg(unix)]
    #[tokio::test]
    async fn a_session_streams_and_asks_permission() {
        let Some(python) = ["python3", "python"].iter().find_map(|p| locate(p)) else {
            return;
        };
        let dir = tempfile::tempdir().unwrap();
        let script = dir.path().join("agent.py");
        std::fs::write(&script, r#"
import json, sys
def send(m): sys.stdout.write(json.dumps(m) + "\n"); sys.stdout.flush()
def upd(s, u): send({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": s, "update": u}})
for line in sys.stdin:
    m = json.loads(line)
    if m.get("method") == "initialize": send({"jsonrpc": "2.0", "id": m["id"], "result": {"protocolVersion": 1, "agentCapabilities": {}}})
    elif m.get("method") == "session/new": send({"jsonrpc": "2.0", "id": m["id"], "result": {"sessionId": "s1"}}); cwd = m["params"]["cwd"]
    elif m.get("method") == "session/prompt":
        pid = m["id"]; text = m["params"]["prompt"][0]["text"]
        upd("s1", {"sessionUpdate": "agent_thought_chunk", "content": {"type": "text", "text": "Thinking"}})
        upd("s1", {"sessionUpdate": "tool_call", "toolCallId": "t1", "title": "Write notes.md", "kind": "edit"})
        send({"jsonrpc": "2.0", "id": 99, "method": "session/request_permission", "params": {"sessionId": "s1", "toolCall": {"toolCallId": "t1", "title": "Write notes.md"}, "options": [{"optionId": "yes", "name": "Allow", "kind": "allow_once"}, {"optionId": "no", "name": "Reject", "kind": "reject_once"}]}})
    elif m.get("id") == 99:
        choice = m["result"]["outcome"].get("optionId")
        upd("s1", {"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "You said: " + text + ". "}})
        upd("s1", {"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "Permission: " + str(choice) + " in " + cwd}})
        send({"jsonrpc": "2.0", "id": pid, "result": {"stopReason": "end_turn"}})
"#).unwrap();
        let (_tx, rx) = watch::channel(false);
        let mut events = Vec::new();
        let asked = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let asked2 = asked.clone();
        let args = [script.to_string_lossy().into_owned()];
        let prompt = agent_process::Prompt {
            full: "hello".into(),
            latest: "hello".into(),
        };
        let run = drive(
            RunSpec {
                program: &python,
                args: &args,
                cwd: dir.path(),
                prompt: &prompt,
                resume: None,
            },
            |e| events.push(e),
            move |p: Value| {
                asked2.lock().unwrap().push(
                    p["toolCall"]["title"]
                        .as_str()
                        .unwrap_or_default()
                        .to_string(),
                );
                async { true }
            },
            rx,
        )
        .await
        .unwrap();
        assert_eq!(run.stop, "end_turn");
        assert_eq!(run.session.as_deref(), Some("s1"));
        assert_eq!(run.resume, Resume::New);
        assert_eq!(run.reported, Reported::default());
        assert_eq!(asked.lock().unwrap().as_slice(), ["Write notes.md"]);
        assert_eq!(events[0], Event::Thought("Thinking".into()));
        assert_eq!(events[1], Event::Tool("Write notes.md".into(), Value::Null));
        let text: String = events
            .iter()
            .filter_map(|e| {
                if let Event::Text(t) = e {
                    Some(t.as_str())
                } else {
                    None
                }
            })
            .collect();
        assert!(
            text.starts_with("You said: hello. Permission: yes in "),
            "{text}"
        );
    }
}
