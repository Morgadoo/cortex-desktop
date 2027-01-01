//! Agents that speak the Agent Client Protocol (ACP) as models a chat can use.
//! A turn starts the agent,
//! loads the session it kept for the chat (`session/load`, when the agent can) or opens a new one
//! in the chat's folder, and sends the prompt over JSON-RPC on stdio; its message and thoughts
//! stream back, its tool calls show as notes, its permission requests go to the user, and the
//! usage it reports is read. The turn itself, with the chat and its code task, is
//! `turn/external_turn.rs`.

use crate::chat::error::ChatError;
use std::path::{Path, PathBuf};

use crate::tools::registry::ApprovalDecision;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::io::{AsyncWriteExt, BufReader};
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
    /// Only PATH discovery supplies this flag. A custom command can override any known ID.
    #[serde(skip_deserializing, skip_serializing_if = "std::ops::Not::not")]
    pub detected: bool,
}

/// Agents found on PATH without setup.
const KNOWN: &[(&str, &str, &str, &[&str])] = &[
    ("claude-code", "Claude Agent (ACP)", "claude-agent-acp", &[]),
    ("codex", "Codex (ACP)", "codex-acp", &[]),
    ("gemini", "Gemini CLI (ACP)", "gemini", &["--acp"]),
    ("goose", "goose (ACP)", "goose", &["acp"]),
    ("opencode", "OpenCode (ACP)", "opencode", &["acp"]),
    ("qwen", "Qwen Code (ACP)", "qwen", &["--acp"]),
    ("mistral-vibe", "Mistral Vibe (ACP)", "vibe-acp", &[]),
];

/// The name Cortex gives a known agent, whatever a custom agent with the same id is called.
pub(super) fn known_name(reference: &str) -> Option<&'static str> {
    let id = reference.strip_prefix(VENDOR)?.strip_prefix('/')?;
    KNOWN.iter().find(|a| a.0 == id).map(|a| a.1)
}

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
        return (p.is_file() && super::agent_cli::is_executable(p)).then(|| p.to_path_buf());
    }
    let path = agent_process::search_path()?;
    std::env::split_paths(&path)
        .filter(|dir| dir.is_absolute())
        .flat_map(|d| {
            [
                #[cfg(not(windows))]
                d.join(program),
                d.join(format!("{program}.exe")),
                d.join(format!("{program}.cmd")),
                #[cfg(windows)]
                d.join(program),
            ]
        })
        .find(|p| p.is_file() && super::agent_cli::is_executable(p))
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
                detected: true,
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
    Plan(String),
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
        "plan" => {
            let steps = update["entries"]
                .as_array()?
                .iter()
                .filter_map(|entry| {
                    let mark = match entry["status"].as_str() {
                        Some("completed") => "✓",
                        Some("in_progress") => "▶",
                        _ => "○",
                    };
                    Some(format!("{mark} {}", entry["content"].as_str()?))
                })
                .collect::<Vec<_>>()
                .join("\n");
            (!steps.is_empty()).then(|| Event::Plan(fenced("", &steps)))
        }
        "tool_call" => Some(Event::Tool(
            update["title"].as_str().unwrap_or("A tool").to_string(),
            update["rawInput"].clone(),
        )),
        _ => None,
    }
}

fn fenced(language: &str, body: &str) -> String {
    let longest = body
        .split(|c| c != '`')
        .map(str::len)
        .max()
        .unwrap_or_default();
    let fence = "`".repeat(3.max(longest + 1));
    format!("\n\n{fence}{language}\n{body}\n{fence}\n\n")
}

fn diffs(update: &Value) -> impl Iterator<Item = Event> + '_ {
    update["content"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| {
            if item["type"] != "diff" {
                return None;
            }
            let path = item["path"].as_str()?;
            let old = item["oldText"].as_str().unwrap_or_default();
            let new = item["newText"].as_str()?;
            let patch = similar::TextDiff::configure()
                .timeout(std::time::Duration::from_millis(250))
                .diff_lines(old, new)
                .unified_diff()
                .header(path, path)
                .to_string();
            (!patch.is_empty()).then(|| Event::Text(fenced("diff", &patch)))
        })
}

/// A one-time choice must never select a lasting option.
fn pick_option(options: &Value, decision: ApprovalDecision) -> Option<String> {
    let opts = options.as_array()?;
    let kinds: &[&str] = match decision {
        ApprovalDecision::Always => &["allow_always", "allow_once"],
        ApprovalDecision::Once => &["allow_once"],
        ApprovalDecision::Deny => &["reject_once"],
    };
    kinds.iter().find_map(|k| {
        opts.iter().find(|o| o["kind"] == *k)?["optionId"]
            .as_str()
            .map(String::from)
    })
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
const AUTH: u64 = 5;

#[derive(Default)]
struct Session {
    id: Option<String>,
    resume: Resume,
    methods: Vec<Value>,
    attempted: bool,
    pending: Value,
    reported: Reported,
}

impl Session {
    /// Keep the interrupted request intact across authentication, including a load or prompt.
    async fn reply<A, Fut>(
        &mut self,
        spec: &RunSpec<'_>,
        msg: &Value,
        sign_in: &A,
    ) -> Result<Value, ChatError>
    where
        A: Fn(Vec<String>) -> Fut,
        Fut: std::future::Future<Output = Option<usize>>,
    {
        let id = msg["id"].as_u64();
        let result = &msg["result"];
        let new = json!({"jsonrpc":"2.0","id":NEW,"method":"session/new","params":{"cwd":spec.cwd.to_string_lossy(),"mcpServers":[]}});
        if let Some(err) = msg.get("error") {
            // A rejected grant must not silently switch to another account.
            if err["code"] == -32000
                && spec.access.is_none()
                && !self.attempted
                && !self.methods.is_empty()
            {
                self.attempted = true;
                let labels = self
                    .methods
                    .iter()
                    .map(|m| {
                        let name = m["name"].as_str().unwrap_or_default();
                        match m["description"].as_str() {
                            Some(d) if !d.is_empty() => format!("{name} — {d}"),
                            _ => name.to_owned(),
                        }
                    })
                    .collect();
                let Some(method) = sign_in(labels).await.and_then(|i| self.methods.get(i)) else {
                    return Ok(Value::Null);
                };
                return Ok(
                    json!({"jsonrpc":"2.0","id":AUTH,"method":"authenticate","params":{"methodId":method["id"]}}),
                );
            }
            // A permission or transport failure is not consent to resend history.
            if id == Some(LOAD) && missing_session(err) {
                self.resume = Resume::Failed;
                self.pending = new;
                return Ok(self.pending.clone());
            }
            // The protocol's "authentication required", when no sign-in it offers here helped.
            return Err(if err["code"] == -32000 && spec.access.is_none() {
                agent_process::signed_out()
            } else {
                agent_process::refused()
            });
        }
        self.pending = match id {
            Some(AUTH) => return Ok(self.pending.clone()),
            Some(INITIALIZE) => {
                self.methods = result["authMethods"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|m| {
                        // Only agent-managed login uses `authenticate`. We offer no terminal.
                        (m.get("type").is_none() || m["type"] == "agent")
                            && m["id"].as_str().is_some_and(|s| !s.is_empty())
                            && m["name"].as_str().is_some_and(|s| !s.is_empty())
                    })
                    .cloned()
                    .collect();
                match spec.resume {
                    Some(stored) if result["agentCapabilities"]["loadSession"] == true => {
                        json!({"jsonrpc":"2.0", "id":LOAD,"method":"session/load","params":{"sessionId":stored,"cwd":spec.cwd.to_string_lossy(),"mcpServers":[]}})
                    }
                    Some(_) => {
                        self.resume = Resume::Unsupported;
                        new
                    }
                    None => new,
                }
            }
            Some(LOAD | NEW) => {
                let (session, text) = if id == Some(LOAD) {
                    self.resume = Resume::Resumed;
                    (spec.resume, &spec.prompt.latest)
                } else {
                    (result["sessionId"].as_str(), &spec.prompt.full)
                };
                let session = session
                    .ok_or_else(|| ChatError::Invalid("The agent opened no session.".into()))?;
                self.id = Some(session.into());
                json!({"jsonrpc":"2.0","id":PROMPT,"method":"session/prompt","params":{"sessionId":session,"prompt":[{"type":"text","text":text}]}})
            }
            _ => unreachable!("only handshake responses reach reply"),
        };
        Ok(self.pending.clone())
    }
}

/// The protocol's "resource not found" answer to `session/load`. Agents word it differently
/// ("Session not found", "Resource not found: <id>").
fn missing_session(err: &Value) -> bool {
    err["code"] == -32002
        && err["message"]
            .as_str()
            .is_some_and(|m| m.to_ascii_lowercase().contains("not found"))
}

/// Check cancellation before each write, including when a blocked pipe becomes
/// writable during shutdown. A partial frame must be abandoned with the child:
/// appending a session/cancel notification would corrupt the JSON stream.
async fn send(
    msg: Value,
    stdin: &mut (impl tokio::io::AsyncWrite + Unpin),
    cancel: &mut watch::Receiver<bool>,
) -> Result<(), ChatError> {
    let frame = format!("{msg}\n");
    let mut remaining = frame.as_bytes();
    while !remaining.is_empty() {
        let written = agent_process::unless_cancelled(cancel, stdin.write(remaining))
            .await
            .ok_or_else(agent_process::closed)?
            .map_err(|e| ChatError::Invalid(format!("The agent stopped listening: {e}")))?;
        if written == 0 {
            return Err(agent_process::closed());
        }
        remaining = &remaining[written..];
    }
    Ok(())
}

/// Runs one prompt with an agent program: initialize, then load the stored session when there is
/// one and the agent can (else a new session with the whole chat), then prompt; streams events to
/// `on_event` and asks `permit` about permission requests. The history an agent replays while it
/// loads a session is not passed on: the chat already shows it.
pub(in crate::chat) async fn drive<F, P, Fut, A, AuthFut>(
    spec: RunSpec<'_>,
    mut on_event: F,
    permit: P,
    sign_in: A,
    mut cancel: watch::Receiver<bool>,
) -> Result<RunOutcome, ChatError>
where
    F: FnMut(Event),
    P: Fn(Value) -> Fut,
    Fut: std::future::Future<Output = ApprovalDecision>,
    A: Fn(Vec<String>) -> AuthFut,
    AuthFut: std::future::Future<Output = Option<usize>>,
{
    let mut child = spec
        .spawn(spec.args, agent_process::Driver::Acp, &mut cancel)
        .await?;
    let mut stdin = child
        .stdin
        .take()
        .ok_or_else(|| ChatError::Invalid("no input".into()))?;
    let mut lines = BufReader::new(
        child
            .stdout
            .take()
            .ok_or_else(|| ChatError::Invalid("no output".into()))?,
    );
    let mut text = String::new();
    let mut thought = String::new();
    let mut emit = |mut event: Event| -> Result<(), ChatError> {
        if let Some(access) = spec.access {
            match &mut event {
                Event::Text(s) => *s = access.filter(&mut text, s)?,
                Event::Thought(s) => *s = access.filter(&mut thought, s)?,
                // A plan always starts a new paragraph in the conversation.
                Event::Plan(_) if !text.is_empty() => {
                    on_event(Event::Text(std::mem::take(&mut text)))
                }
                Event::Plan(_) | Event::Tool(..) => (),
            }
        }
        if !matches!(&event, Event::Text(s) | Event::Thought(s) if s.is_empty()) {
            on_event(event);
        }
        Ok(())
    };
    send(json!({"jsonrpc": "2.0", "id": INITIALIZE, "method": "initialize", "params": {"protocolVersion": 1, "clientCapabilities": {"fs": {"readTextFile": false, "writeTextFile": false}, "terminal": false}}}), &mut stdin, &mut cancel).await?;
    let mut session = Session::default();
    let mut expected = INITIALIZE;
    let deadline = tokio::time::sleep(std::time::Duration::from_secs(TIMEOUT_SECS));
    tokio::pin!(deadline);
    let stop = loop {
        let line = tokio::select! {
            biased;
            () = agent_process::wait_cancel(&mut cancel) => {
                if let Some(s) = &session.id {
                    let stop = json!({"jsonrpc": "2.0", "method": "session/cancel", "params": {"sessionId": s}});
                    let _ = stdin.write_all(format!("{stop}\n").as_bytes()).await;
                }
                tokio::time::sleep(std::time::Duration::from_millis(300)).await;
                break Ok("cancelled".to_string());
            }
            () = &mut deadline => break Err(ChatError::Invalid("The agent ran for 30 minutes and was stopped.".into())),
            l = agent_process::next_frame(&mut lines) => l?,
        };
        let Some(line) = line else {
            return Err(agent_process::closed());
        };
        let Ok(msg) = serde_json::from_str::<Value>(line.trim()) else {
            continue;
        };
        // Check decoded fields before auth choices, permission cards, audit, errors or session IDs.
        if let Some(access) = spec.access {
            access.check_json(&msg)?;
        }
        // Answers to our requests.
        if msg.get("method").is_none() {
            if msg["id"] != expected {
                continue;
            }
            if expected == PROMPT && msg.get("error").is_none() {
                if let Some(n) = msg["result"]["usage"]["totalTokens"].as_u64() {
                    session.reported.tokens = Some(n);
                }
                break Ok(msg["result"]["stopReason"]
                    .as_str()
                    .unwrap_or("end_turn")
                    .to_owned());
            }
            let next = session.reply(&spec, &msg, &sign_in).await?;
            let Some(id) = next["id"].as_u64() else {
                break Ok("cancelled".into());
            };
            expected = id;
            spec.may_go()?;
            send(next, &mut stdin, &mut cancel).await?;
            continue;
        }
        let method = msg["method"].as_str().unwrap_or_default();
        match (method, msg.get("id")) {
            ("session/update", None) => {
                let update = &msg["params"]["update"];
                if expected != PROMPT || add_usage(update, &mut session.reported) {
                    continue;
                }
                if let Some(e) = update_event(update) {
                    emit(e)?;
                }
                if matches!(update["sessionUpdate"].as_str(), Some("tool_call" | "tool_call_update")) {
                    diffs(update).try_for_each(&mut emit)?;
                }
            }
            ("session/request_permission", Some(id)) => {
                // OpenCode supplies its proposed edit here, before the user decides.
                if expected == PROMPT {
                    diffs(&msg["params"]["toolCall"]).try_for_each(&mut emit)?;
                }
                let allowed = permit(msg["params"].clone()).await;
                if *cancel.borrow() {
                    continue;
                }
                spec.may_go()?;
                let outcome = match pick_option(&msg["params"]["options"], allowed) {
                    Some(option) => json!({"outcome": "selected", "optionId": option}),
                    None => json!({"outcome": "cancelled"}),
                };
                send(json!({"jsonrpc": "2.0", "id": id, "result": {"outcome": outcome}}), &mut stdin, &mut cancel).await?;
            }
            // We offered no file system or terminal; anything else is not supported.
            (_, Some(id)) => send(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": "Not supported by this client"}}), &mut stdin, &mut cancel).await?,
            _ => {}
        }
    };
    let _ = child.kill().await;
    if stop.as_deref().is_ok_and(|s| s != "cancelled") && !*cancel.borrow() {
        if !thought.is_empty() {
            on_event(Event::Thought(thought));
        }
        if !text.is_empty() {
            on_event(Event::Text(text));
        }
    }
    stop.map(|stop| RunOutcome {
        stop,
        session: session.id,
        resume: session.resume,
        reported: session.reported,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_missing_resource_is_a_missing_session() {
        for (code, message, missing) in [
            (-32002, "Session not found", true),
            (-32002, "Resource not found: s1", true),
            (-32002, "Permission denied", false),
            (-32603, "Session not found", false),
        ] {
            let error = json!({"code": code, "message": message});
            assert_eq!(missing_session(&error), missing, "{code} {message}");
        }
    }

    #[tokio::test]
    async fn cancellation_wins_when_a_blocked_prompt_becomes_writable() {
        use tokio::io::AsyncReadExt;
        let (tx, mut cancel) = watch::channel(false);
        let (mut stdin, mut reader) = tokio::io::duplex(16);
        let prompt = json!({"method":"session/prompt", "params":{"text":"x".repeat(128)}});
        {
            let write = send(prompt, &mut stdin, &mut cancel);
            tokio::pin!(write);
            tokio::select! {
                biased;
                _ = &mut write => panic!("the prompt should fill the pipe"),
                () = std::future::ready(()) => {}
            }
            tx.send(true).unwrap();
            let mut prefix = [0; 16];
            reader.read_exact(&mut prefix).await.unwrap();
            tokio::select! {
                biased;
                result = &mut write => assert!(result.is_err()),
                () = std::future::ready(()) => panic!("the cancelled write stalled"),
            }
        }
        assert!(send(json!({"id":1}), &mut stdin, &mut cancel)
            .await
            .is_err());
        drop(stdin);
        let mut tail = Vec::new();
        assert_eq!(reader.read_to_end(&mut tail).await.unwrap(), 0);
    }

    #[tokio::test]
    async fn authentication_is_optional_cancellable_and_bounded() {
        let prompt = agent_process::Prompt {
            full: "full".into(),
            latest: "latest".into(),
        };
        let spec = RunSpec {
            access: None,
            pass: &crate::chat::agent_process::fakes::open(),
            program: Path::new("agent"),
            args: &[],
            cwd: Path::new("."),
            prompt: &prompt,
            resume: None,
        };
        let init = json!({"id":INITIALIZE,"result":{"authMethods":[
            {"type":"terminal","id":"term","name":"Terminal"},
            {"id":"browser","name":"Browser","description":"Continue"}
        ]}});
        let required =
            json!({"id":NEW,"error":{"code":-32000,"message":"Authentication required"}});
        for choice in [None, Some(0)] {
            let mut session = Session::default();
            let choose = |labels: Vec<String>| {
                assert_eq!(labels, ["Browser — Continue"]);
                std::future::ready(choice)
            };
            let new = session.reply(&spec, &init, &choose).await.unwrap();
            assert_eq!(new["method"], "session/new");
            let auth = session.reply(&spec, &required, &choose).await.unwrap();
            if choice.is_none() {
                assert!(auth.is_null());
                continue;
            }
            assert_eq!(auth["params"], json!({"methodId":"browser"}));
            let retry = session
                .reply(&spec, &json!({"id":AUTH,"result":{}}), &choose)
                .await
                .unwrap();
            assert_eq!(retry, new);
            let error = session.reply(&spec, &required, &choose).await.unwrap_err();
            assert!(agent_process::signed_out_of("Vibe", &error).is_some());
        }
    }

    #[test]
    fn custom_agent_overrides_discovery_without_becoming_detected() {
        let dir = tempfile::tempdir().unwrap();
        let custom: AcpAgent = serde_json::from_value(
            json!({"id":"opencode", "command":"custom", "name":"Custom", "detected":true}),
        )
        .unwrap();
        save(dir.path(), &[custom]).unwrap();
        let agents = all(dir.path());
        let matching: Vec<_> = agents.iter().filter(|a| a.id == "opencode").collect();
        assert_eq!(matching.len(), 1);
        assert_eq!(matching[0].command, "custom");
        assert!(!matching[0].detected);
        assert!(agents.iter().skip(1).all(|a| a.detected));
    }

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
        assert_eq!(
            pick_option(&options, ApprovalDecision::Once).as_deref(),
            Some("a0")
        );
        assert_eq!(
            pick_option(&options, ApprovalDecision::Deny).as_deref(),
            Some("r0")
        );
        assert_eq!(pick_option(&json!([]), ApprovalDecision::Once), None);
        let always = json!([{"optionId":"a1", "kind":"allow_always"}]);
        assert_eq!(pick_option(&always, ApprovalDecision::Once), None);
        assert_eq!(pick_option(&always, ApprovalDecision::Deny), None);
        let once = json!([{"optionId":"a0", "kind":"allow_once"}]);
        assert_eq!(
            pick_option(&once, ApprovalDecision::Always).as_deref(),
            Some("a0")
        );
        let dir = tempfile::tempdir().unwrap();
        save(
            dir.path(),
            &[AcpAgent {
                id: "mine".into(),
                name: "Mine".into(),
                command: "/opt/mine".into(),
                detected: false,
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
                detected: false,
                args: vec![]
            }]
        )
        .is_err());
    }

    /// The chat may not be given to the program any more: turned on before it starts, or while it
    /// opens its session.
    #[cfg(unix)]
    #[tokio::test]
    async fn a_program_is_not_started_or_told_the_chat_once_private_is_on() {
        use crate::chat::egress::{only_while, set_private};
        let Some(python) = ["python3", "python"].iter().find_map(|p| locate(p)) else {
            return;
        };
        let dir = tempfile::tempdir().unwrap();
        let (place, on) = (
            dir.path().join("chat/providers.json"),
            dir.path().join("on"),
        );
        set_private(dir.path(), true);
        std::fs::copy(&place, &on).unwrap();
        set_private(dir.path(), false);
        let script = dir.path().join("agent.py");
        std::fs::write(
            &script,
            r#"
import json, shutil, sys
for line in sys.stdin:
    m = json.loads(line)
    open("got", "a").write(m["method"] + "\n")
    if m["method"] == "session/new": shutil.copy("on", "chat/providers.json")
    result = {"sessionId": "s1", "stopReason": "end_turn", "agentCapabilities": {}}
    print(json.dumps({"jsonrpc": "2.0", "id": m["id"], "result": result}), flush=True)
"#,
        )
        .unwrap();
        let args = [script.to_string_lossy().into_owned()];
        let prompt = agent_process::Prompt {
            full: "MARKER".into(),
            latest: "MARKER".into(),
        };
        let pass = crate::chat::connect::program_pass(dir.path());
        let run = || {
            let (_tx, rx) = watch::channel(false);
            let spec = RunSpec {
                access: None,
                pass: &pass,
                program: &python,
                args: &args,
                cwd: dir.path(),
                prompt: &prompt,
                resume: None,
            };
            let deny = |_| std::future::ready(ApprovalDecision::Deny);
            async move {
                let sign_in = |_| std::future::ready(None);
                drive(spec, |_| {}, deny, sign_in, rx).await.map(|_| ())
            }
        };
        let got = || std::fs::read_to_string(dir.path().join("got")).unwrap_or_default();
        let private = Err(crate::chat::connect::PRIVATE_CHAT.to_string());
        let said = |ended: Result<(), ChatError>| ended.map_err(|why| why.to_string());
        assert_eq!(said(run().await), private);
        assert_eq!(got(), "initialize\nsession/new\n");
        assert_eq!(said(run().await), private);
        assert_eq!(
            got(),
            "initialize\nsession/new\n",
            "it was not started again"
        );
        // Nor with Private off, once what the chat holds is confidential.
        set_private(dir.path(), false);
        assert!(only_while(|| false, run()).await.is_err());
        assert_eq!(got(), "initialize\nsession/new\n");
    }

    /// Private is turned on while the card waits: the agent does not get the yes.
    #[cfg(unix)]
    #[tokio::test]
    async fn a_yes_given_after_private_is_on_does_not_reach_the_agent() {
        let Some(python) = ["python3", "python"].iter().find_map(|p| locate(p)) else {
            return;
        };
        let dir = tempfile::tempdir().unwrap();
        let script = dir.path().join("agent.py");
        std::fs::write(
            &script,
            r#"
import json, sys
for line in sys.stdin:
    m = json.loads(line)
    open("got", "a").write(m.get("method", "answer") + "\n")
    if m.get("method") == "session/prompt":
        out = {"id": 99, "method": "session/request_permission", "params": {"toolCall": {}, "options": [{"optionId": "yes", "name": "Allow", "kind": "allow_once"}]}}
    elif "method" not in m: out = {"id": 3, "result": {"stopReason": "end_turn"}}
    else: out = {"id": m["id"], "result": {"sessionId": "s1", "protocolVersion": 1, "agentCapabilities": {}}}
    print(json.dumps({"jsonrpc": "2.0", **out}), flush=True)
"#,
        )
        .unwrap();
        let args = [script.to_string_lossy().into_owned()];
        let prompt = agent_process::Prompt {
            full: "hello".into(),
            latest: "hello".into(),
        };
        let pass = crate::chat::connect::program_pass(dir.path());
        let (_tx, rx) = watch::channel(false);
        let spec = RunSpec {
            access: None,
            pass: &pass,
            program: &python,
            args: &args,
            cwd: dir.path(),
            prompt: &prompt,
            resume: None,
        };
        let yes = |_| {
            crate::chat::egress::set_private(dir.path(), true);
            std::future::ready(ApprovalDecision::Once)
        };
        let ended = drive(spec, |_| {}, yes, |_| std::future::ready(None), rx).await;
        let why = ended.map(|_| ()).unwrap_err().to_string();
        assert_eq!(why, crate::chat::connect::PRIVATE_CHAT);
        let got = std::fs::read_to_string(dir.path().join("got")).unwrap();
        assert_eq!(got, "initialize\nsession/new\nsession/prompt\n");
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
                access: None,
                pass: &crate::chat::agent_process::fakes::open(),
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
                async { ApprovalDecision::Once }
            },
            |_| async { None },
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
