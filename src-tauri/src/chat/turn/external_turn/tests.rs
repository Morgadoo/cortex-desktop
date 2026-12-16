//! Whole turns of a fake ACP agent in a real code task: where it runs, the session it resumes or
//! starts again, what it reports, its approvals and what its process is given.

use std::sync::Arc;

use serde_json::Value;

use crate::chat::acp::{self, AcpAgent};
use crate::chat::agent_process::{fakes, Resume};
use crate::chat::code::{self, CodeTask, Waiting};
use crate::chat::engine::{turn, ChatEvent, TurnRequest};
use crate::chat::host::testing::TestHost;
use crate::chat::host::Host;

/// A fake ACP agent. Its first argument is its log, the second how it behaves: `load` (it can
/// load sessions), `noload` (it cannot), `refuse` (it says it can, then refuses), `silent` (it
/// reports no usage). A prompt with "please write" asks permission first.
const FAKE_ACP: &str = r#"
import json, os, sys, uuid
log, mode = sys.argv[1], sys.argv[2]
def note(m):
    with open(log, "a") as f: f.write(json.dumps(m) + "\n")
def send(m): sys.stdout.write(json.dumps(m) + "\n"); sys.stdout.flush()
def upd(s, u): send({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": s, "update": u}})
note({"start": True, "argv": sys.argv, "cwd": os.getcwd(), "env": dict(os.environ)})
sid, loaded, pending = None, False, None
def answer(pid, text):
    if mode != "silent":
        upd(sid, {"sessionUpdate": "usage_update", "used": 900, "size": 200000, "cost": {"amount": 0.25 if loaded else 0.10, "currency": "USD"}})
        upd(sid, {"sessionUpdate": "token_usage", "usage": {"totalTokens": 300, "inputTokens": 250, "outputTokens": 50}})
    upd(sid, {"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "Answer to: " + text}})
    send({"jsonrpc": "2.0", "id": pid, "result": {"stopReason": "end_turn"}})
for line in sys.stdin:
    m = json.loads(line)
    meth = m.get("method")
    if meth == "initialize":
        send({"jsonrpc": "2.0", "id": m["id"], "result": {"protocolVersion": 1, "agentCapabilities": {"loadSession": mode in ("load", "refuse", "silent")}}})
    elif meth == "session/new":
        sid = "s-" + uuid.uuid4().hex[:8]
        note({"new": m["params"], "session": sid})
        send({"jsonrpc": "2.0", "id": m["id"], "result": {"sessionId": sid}})
    elif meth == "session/load":
        note({"load": m["params"]})
        if mode == "refuse":
            send({"jsonrpc": "2.0", "id": m["id"], "error": {"code": -32002, "message": "Session not found"}})
            continue
        sid, loaded = m["params"]["sessionId"], True
        upd(sid, {"sessionUpdate": "user_message_chunk", "content": {"type": "text", "text": "OLD QUESTION"}})
        upd(sid, {"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "OLD REPLAY"}})
        send({"jsonrpc": "2.0", "id": m["id"], "result": None})
    elif meth == "session/prompt":
        text = m["params"]["prompt"][0]["text"]
        note({"prompt": text, "session": m["params"]["sessionId"]})
        if "please write" in text:
            pending = (m["id"], text)
            send({"jsonrpc": "2.0", "id": 99, "method": "session/request_permission", "params": {"sessionId": sid, "toolCall": {"toolCallId": "t1", "title": "Write notes.md"}, "options": [{"optionId": "yes", "kind": "allow_once"}, {"optionId": "no", "kind": "reject_once"}]}})
        else:
            answer(m["id"], text)
    elif m.get("id") == 99 and pending:
        note({"permission": m["result"]["outcome"]})
        answer(*pending)
"#;

const SECRET: &str = "sekrit-value-77";

/// A repository whose tasks get a copied `.env` and a port, a task in it, and the fake agent.
struct World {
    host: Arc<TestHost>,
    base: tempfile::TempDir,
    task: CodeTask,
    log: std::path::PathBuf,
}

fn git(dir: &std::path::Path, args: &[&str]) {
    let ok = std::process::Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@t")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@t")
        .status()
        .unwrap()
        .success();
    assert!(ok, "git {args:?}");
}

const AGENT: &str = "acp/fake";

impl World {
    fn new(mode: &str) -> Option<Self> {
        std::process::Command::new("git")
            .arg("--version")
            .output()
            .ok()?;
        let python = fakes::python()?;
        let host = Arc::new(TestHost::new());
        let base = tempfile::tempdir().unwrap();
        let root = base.path().canonicalize().unwrap();
        let repo = root.join("app");
        std::fs::create_dir_all(&repo).unwrap();
        git(&repo, &["init", "-q", "-b", "main"]);
        std::fs::write(repo.join("a.txt"), "a\n").unwrap();
        std::fs::write(repo.join(".gitignore"), ".env\n").unwrap();
        std::fs::write(repo.join(".worktreeinclude"), ".env\n").unwrap();
        std::fs::write(repo.join("cortex.json"), r#"{"ports": ["api"]}"#).unwrap();
        git(&repo, &["add", "."]);
        git(&repo, &["commit", "-qm", "first"]);
        std::fs::write(repo.join(".env"), format!("API_KEY={SECRET}\n")).unwrap();
        let config = host.dir.path().to_path_buf();
        let script = root.join("agent.py");
        std::fs::write(&script, FAKE_ACP).unwrap();
        let log = root.join("calls.jsonl");
        acp::save(
            &config,
            &[AcpAgent {
                id: "fake".into(),
                name: "Fake agent".into(),
                command: python.to_string_lossy().into_owned(),
                args: vec![
                    script.to_string_lossy().into_owned(),
                    log.to_string_lossy().into_owned(),
                    mode.into(),
                ],
            }],
        )
        .unwrap();
        let approved = vec![repo.clone()];
        *host.code_folders.lock().unwrap() = approved.clone();
        let added = code::add_repo(
            &config,
            &approved,
            &code::PickedFolders::default(),
            repo.to_str().unwrap(),
        )
        .unwrap();
        let task = code::create_task_run_by(
            &config,
            &root.join("worktrees"),
            &approved,
            &added.id,
            "Fix it",
            AGENT,
        )
        .unwrap();
        Some(Self {
            host,
            base,
            task,
            log,
        })
    }

    async fn send(&self, text: &str) -> Result<bool, String> {
        let request = TurnRequest {
            conversation_id: self.task.conversations[0].clone(),
            text: text.into(),
            model: AGENT.into(),
            ..TurnRequest::default()
        };
        let cancel = self.host.state.begin(&request.conversation_id).unwrap();
        let host: Arc<dyn Host> = self.host.clone();
        let outcome = turn(&host, &request, cancel).await;
        self.host.state.finish(&request.conversation_id);
        outcome.map_err(String::from)
    }

    fn task(&self) -> CodeTask {
        code::load_task(self.host.dir.path(), &self.task.id).unwrap()
    }

    fn calls(&self) -> Vec<Value> {
        fakes::calls(&self.log)
    }

    fn notices(&self) -> Vec<String> {
        self.host
            .events()
            .into_iter()
            .filter_map(|e| match e {
                ChatEvent::Notice { text, .. } => Some(text),
                _ => None,
            })
            .collect()
    }

    fn worktree(&self) -> std::path::PathBuf {
        std::path::PathBuf::from(&self.task.worktree)
            .canonicalize()
            .unwrap()
    }
}

fn same(path: &Value, dir: &std::path::Path) -> bool {
    std::path::Path::new(path.as_str().unwrap_or_default())
        .canonicalize()
        .is_ok_and(|p| p == dir)
}

#[tokio::test]
async fn an_acp_task_runs_in_its_worktree_and_resumes_its_session() {
    let Some(w) = World::new("load") else {
        return;
    };
    w.send("Hello").await.unwrap();
    let calls = w.calls();
    // The agent's process and its session are in the task's worktree.
    assert!(
        same(&calls[0]["cwd"], &w.worktree()),
        "{:?}",
        calls[0]["cwd"]
    );
    assert!(same(&calls[1]["new"]["cwd"], &w.worktree()));
    let first = calls[1]["session"].as_str().unwrap().to_string();
    let task = w.task();
    let session = code::agent_session(&task, &w.task.conversations[0], AGENT).unwrap();
    assert_eq!(session.session_id, first);
    assert_eq!(session.resume, Resume::New);
    assert_eq!(task.agent_usage.tokens, Some(300));
    assert!((task.agent_usage.costs[0].amount - 0.10).abs() < 1e-9);

    // The next turn (the stored id is read from the task's file, as after a restart) loads that
    // session and sends only the new message; the replayed history is not shown again.
    w.send("Go on").await.unwrap();
    let calls = w.calls();
    let load = calls.iter().find(|c| c.get("load").is_some()).unwrap();
    assert_eq!(load["load"]["sessionId"], first.as_str());
    assert!(same(&load["load"]["cwd"], &w.worktree()));
    let prompt = calls
        .iter()
        .rev()
        .find(|c| c.get("prompt").is_some())
        .unwrap();
    assert_eq!(prompt["prompt"], "Go on");
    assert_eq!(prompt["session"], first.as_str());
    assert!(!w.host.streamed_text().contains("OLD REPLAY"));
    assert!(w.notices().iter().all(|n| !n.contains("resume")));
    let task = w.task();
    let session = code::agent_session(&task, &w.task.conversations[0], AGENT).unwrap();
    assert_eq!(session.resume, Resume::Resumed);
    // The session's cumulative 0.25 adds 0.15 to the 0.10 already counted.
    assert!((task.agent_usage.costs[0].amount - 0.25).abs() < 1e-9);
    assert_eq!(task.agent_usage.tokens, Some(600));
    assert_eq!(task.agent_usage.runs, 2);
}

#[tokio::test]
async fn an_agent_that_cannot_resume_starts_again_with_a_summary() {
    for (mode, says) in [
        ("noload", "cannot resume sessions"),
        ("refuse", "could not resume its earlier session"),
    ] {
        let Some(w) = World::new(mode) else {
            return;
        };
        w.send("Hello").await.unwrap();
        let first = w.calls()[1]["session"].as_str().unwrap().to_string();
        w.send("Go on").await.unwrap();
        let calls = w.calls();
        let prompt = calls
            .iter()
            .rev()
            .find(|c| c.get("prompt").is_some())
            .unwrap();
        let text = prompt["prompt"].as_str().unwrap();
        // A new session, whose prompt holds the chat so far and the new message.
        assert_ne!(prompt["session"], first.as_str(), "{mode}");
        assert!(
            text.contains("Hello") && text.contains("Answer to: Hello"),
            "{text}"
        );
        assert!(text.trim_end().ends_with("Go on"), "{text}");
        assert!(
            w.notices()
                .iter()
                .any(|n| n.starts_with("Fake agent ") && n.contains(says)),
            "{mode}: {:?}",
            w.notices()
        );
        let task = w.task();
        let session = code::agent_session(&task, &w.task.conversations[0], AGENT).unwrap();
        assert_eq!(session.session_id, prompt["session"].as_str().unwrap());
        let expected = if mode == "noload" {
            Resume::Unsupported
        } else {
            Resume::Failed
        };
        assert_eq!(session.resume, expected);
    }
}

#[tokio::test]
async fn an_agent_that_reports_nothing_leaves_the_cost_unknown() {
    let Some(w) = World::new("silent") else {
        return;
    };
    w.send("Hello").await.unwrap();
    w.send("Again").await.unwrap();
    let usage = w.task().agent_usage;
    assert_eq!((usage.runs, usage.unmeasured), (2, 2));
    assert_eq!(usage.tokens, None);
    assert!(usage.costs.is_empty());
}

#[tokio::test]
async fn an_agent_permission_request_waits_on_the_user() {
    let Some(w) = World::new("load") else {
        return;
    };
    w.send("please write notes").await.unwrap();
    // The request went through the host's gate, which marks the task waiting around the card
    // (in the app, `task_slots` turns that into "Precisa de ti").
    assert_eq!(
        w.host.approvals.lock().unwrap().as_slice(),
        ["Write notes.md"]
    );
    assert_eq!(
        w.host.waits.lock().unwrap().as_slice(),
        [Some(Waiting::Approval), None]
    );
    // The test host refuses, so the agent was told no.
    let calls = w.calls();
    let answer = calls
        .iter()
        .find(|c| c.get("permission").is_some())
        .unwrap();
    assert_eq!(answer["permission"]["optionId"], "no");
}

#[tokio::test]
async fn the_agent_gets_none_of_the_task_secrets() {
    let Some(w) = World::new("load") else {
        return;
    };
    // The task does have a copied .env and a port for its own processes.
    assert!(!w.task.environment.hidden.is_empty());
    assert!(!w.task.environment.ports.is_empty());
    let files = w.task.environment.files.clone().unwrap();
    w.send("Hello").await.unwrap();
    let start = &w.calls()[0];
    let env = start["env"].as_object().unwrap();
    for name in env.keys() {
        let upper = name.to_ascii_uppercase();
        assert!(
            upper != "PORT" && !upper.starts_with("CORTEX_") && upper != "API_KEY",
            "{name}"
        );
    }
    let everything = format!("{} {}", start["env"], start["argv"]);
    assert!(!everything.contains(SECRET));
    assert!(!everything.contains(&files));
    let port = w.task.environment.ports[0].port.to_string();
    assert!(!env.values().any(|v| v.as_str() == Some(port.as_str())));
}

#[tokio::test]
async fn a_task_is_refused_an_agent_that_is_not_there() {
    let Some(w) = World::new("load") else {
        return;
    };
    let config = w.host.dir.path();
    let before = code::list_tasks(config, None).len();
    let repo = code::list_repos(config)[0].clone();
    let refused = code::create_task_run_by(
        config,
        &w.base.path().join("worktrees"),
        &[std::path::PathBuf::from(&repo.path)],
        &repo.id,
        "Other",
        "acp/nobody",
    );
    assert!(refused.is_err());
    assert_eq!(code::list_tasks(config, None).len(), before);
    // The one made with the fake agent records it, and its turns use it whatever the composer
    // chose, until the user hands the task back to Cortex.
    assert_eq!(w.task.agent.as_deref(), Some(AGENT));
    assert_eq!(
        code::model_for(&w.task, "anthropic/claude-haiku-5-5"),
        AGENT
    );
    assert!(code::set_task_agent(config, &w.task.id, Some("acp/nobody")).is_err());
    let back = code::set_task_agent(config, &w.task.id, None).unwrap();
    assert_eq!(back.agent, None);
    assert_eq!(
        code::model_for(&back, "anthropic/claude-haiku-5-5"),
        "anthropic/claude-haiku-5-5"
    );
    let again = code::set_task_agent(config, &w.task.id, Some(AGENT)).unwrap();
    assert_eq!(again.agent.as_deref(), Some(AGENT));
}
