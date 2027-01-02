//! Whole turns of a fake ACP agent in a real code task: where it runs, the session it resumes or
//! starts again, what it reports, its approvals and what its process is given.

use std::sync::Arc;

use serde_json::Value;

use crate::chat::acp::{self, AcpAgent};
use crate::chat::agent_process::{fakes, Reported, Resume, RunOutcome};
use crate::chat::code::{self, CodeTask, Waiting};
use crate::chat::engine::{turn, ChatEvent, TurnRequest};
use crate::chat::host::testing::TestHost;
use crate::chat::host::Host;
use crate::chat::store;

/// A fake ACP agent. Its first argument is its log, the second how it behaves: `load` (it can
/// load sessions), `noload` (it cannot), `refuse` (it says it can, then refuses), `silent` (it
/// reports no usage). A prompt with "please write" asks permission first, and one that ends in
/// "please wait" says what it used and is never done.
const FAKE_ACP: &str = r#"
import json, os, sys, uuid
log, mode = sys.argv[1], sys.argv[2]
def note(m):
    with open(log, "a") as f: f.write(json.dumps(m) + "\n")
def send(m): sys.stdout.write(json.dumps(m) + "\n"); sys.stdout.flush()
def upd(s, u): send({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": s, "update": u}})
note({"start": True, "argv": sys.argv, "cwd": os.getcwd(), "env": dict(os.environ)})
sid, loaded, pending = None, False, None
authenticated = False
def answer(pid, text, ends=True):
    if mode != "silent":
        upd(sid, {"sessionUpdate": "usage_update", "used": 900, "size": 200000, "cost": {"amount": 0.25 if loaded else 0.10, "currency": "USD"}})
        upd(sid, {"sessionUpdate": "token_usage", "usage": {"totalTokens": 300, "inputTokens": 250, "outputTokens": 50}})
    upd(sid, {"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "Answer to: " + text}})
    if ends: send({"jsonrpc": "2.0", "id": pid, "result": {"stopReason": "end_turn"}})
for line in sys.stdin:
    m = json.loads(line)
    meth = m.get("method")
    if meth == "initialize":
        send({"jsonrpc": "2.0", "id": m["id"], "result": {"protocolVersion": 1, "agentCapabilities": {"loadSession": mode in ("load", "refuse", "silent", "auth", "internal", "denied", "transient", "expired")}, "authMethods": [] if mode == "expired" else [{"id":"a", "name":"First"}, {"id":"b", "name":"Browser"}]}})
    elif meth == "authenticate":
        note({"auth": m["params"]})
        authenticated = m["params"]["methodId"] == "b"
        send({"jsonrpc":"2.0", "id":m["id"], "result":{}})
    elif meth == "session/new":
        sid = "s-" + uuid.uuid4().hex[:8]
        note({"new": m["params"], "session": sid})
        send({"jsonrpc": "2.0", "id": m["id"], "result": {"sessionId": sid}})
    elif meth == "session/load":
        note({"load": m["params"]})
        errors = {"expired": (-32000, "private"), "internal": (-32603, "Session not found"), "denied": (-32002, "Permission denied"), "transient": (-32001, "Busy")}
        if mode in errors:
            code, reason = errors[mode]
            send({"jsonrpc":"2.0", "id":m["id"], "error":{"code":code,"message":reason}})
            continue
        if mode == "auth" and not authenticated:
            send({"jsonrpc":"2.0", "id":m["id"], "error":{"code":-32000,"message":"Authentication required"}})
            continue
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
        if text.endswith("please break"):
            upd(sid, {"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "Half an answer"}})
            send({"jsonrpc": "2.0", "id": m["id"], "error": {"code": -32603, "message": "gone"}})
            continue
        if text.endswith("please wait"):
            answer(m["id"], text, False)
            continue
        if authenticated:
            upd(sid, {"sessionUpdate":"plan", "entries":[{"status":"in_progress", "content":"Edit notes"}]})
            upd(sid, {"sessionUpdate":"tool_call", "toolCallId":"edit", "title":"Edit", "content":[{"type":"diff", "path":"new.md", "newText":"created\n"}]})
            upd(sid, {"sessionUpdate":"tool_call_update", "toolCallId":"edit", "content":[{"type":"diff", "path":"notes.md", "oldText":"before\n", "newText":"after\n"}]})
            upd(sid, {"sessionUpdate":"plan", "entries":[{"status":"completed", "content":"Edit notes"}]})
        if "please write" in text:
            pending = (m["id"], text)
            call = {"toolCallId": uuid.uuid4().hex, "title": "Write notes.md", "content":[{"type":"diff", "path":"notes.md", "oldText":None, "newText":"proposed\n"}]}
            send({"jsonrpc": "2.0", "id": 99, "method": "session/request_permission", "params": {"sessionId": sid, "toolCall": call, "options": [{"optionId": "yes", "kind": "allow_once"}, {"optionId": "no", "kind": "reject_once"}, {"optionId":"keep", "kind":"allow_always"}]}})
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
    let ok = cortex_machines::task_shell::host_git_at(dir)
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
                detected: false,
                command: python.to_string_lossy().into_owned(),
                args: vec![
                    script.to_string_lossy().into_owned(),
                    log.to_string_lossy().into_owned(),
                    mode.into(),
                ],
            }],
        )
        .unwrap();
        let approved = vec![repo.clone().into()];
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

    /// The turns in the traces, oldest first.
    fn traced(&self) -> Vec<crate::chat::traces::RunRow> {
        let filter = crate::chat::traces::RunFilter {
            limit: 10,
            ..Default::default()
        };
        let mut runs = crate::chat::traces::runs(self.host.dir.path(), &filter);
        runs.reverse();
        runs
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
async fn cancelled_acp_never_starts_an_exchange_or_opens_a_permission_card() {
    let (_tx, mut rx) = tokio::sync::watch::channel(true);
    let drive = async { panic!("a cancelled turn started ACP") };
    assert!(super::drive_acp(drive, &mut rx).await.unwrap().is_none());

    let test = Arc::new(TestHost::new());
    let host: Arc<dyn Host> = test.clone();
    let agent = AcpAgent {
        id: "fake".into(),
        name: "Fake".into(),
        command: "fake".into(),
        args: vec![],
        detected: false,
    };
    let (asked, dir) = (in_chat("chat"), test.dir.path());
    let decision = super::permit_until_cancelled(&host, dir, &asked, &agent, Value::Null, rx).await;
    assert_eq!(decision, crate::tools::registry::ApprovalDecision::Deny);
    assert!(test.approvals.lock().unwrap().is_empty());
}

#[tokio::test(start_paused = true)]
async fn a_stalled_acp_exchange_has_a_bounded_shutdown() {
    use tokio::time::{Duration, Instant};
    let (tx, mut rx) = tokio::sync::watch::channel(false);
    let stalled = async {
        tx.send(true).unwrap();
        std::future::pending().await
    };
    let start = Instant::now();
    assert!(super::drive_acp(stalled, &mut rx).await.unwrap().is_none());
    assert!(start.elapsed() <= Duration::from_secs(2));

    let (_tx, mut rx) = tokio::sync::watch::channel(false);
    let start = Instant::now();
    assert!(super::drive_acp(std::future::pending(), &mut rx)
        .await
        .is_err());
    assert!((Duration::from_secs(1800)..Duration::from_secs(1801)).contains(&start.elapsed()));
}

#[tokio::test(start_paused = true)]
async fn acp_shutdown_only_keeps_a_cancelled_outcome() {
    for stop in ["cancelled", "end_turn"] {
        let (tx, mut rx) = tokio::sync::watch::channel(false);
        let outcome = RunOutcome {
            stop: stop.into(),
            session: Some("login".into()),
            resume: Resume::Resumed,
            reported: Reported {
                tokens: Some(12),
                ..Default::default()
            },
        };
        let drive = async {
            tx.send(true).unwrap();
            tokio::time::sleep(std::time::Duration::from_millis(300)).await;
            Ok(outcome.clone())
        };
        let result = super::drive_acp(drive, &mut rx).await.unwrap();
        assert_eq!(result, (stop == "cancelled").then_some(outcome));
    }
}

#[tokio::test(start_paused = true)]
async fn dropping_a_stalled_sign_in_closes_its_question() {
    let test = Arc::new(TestHost::new());
    let host: Arc<dyn Host> = test.clone();
    let (_tx, rx) = tokio::sync::watch::channel(false);
    let asked = in_chat("chat");
    let sign_in = super::sign_in(&host, &asked, "Fake", vec!["Browser".into()], rx);
    assert!(
        tokio::time::timeout(std::time::Duration::from_secs(1), sign_in)
            .await
            .is_err()
    );
    let events = test.events();
    let [ChatEvent::Question { call_id, .. }, ChatEvent::ToolEnd {
        call_id: closed, ..
    }] = events.as_slice()
    else {
        panic!("expected a question and its close event");
    };
    assert_eq!(call_id, closed);
    assert!(!test.state.answer(call_id, "0".into()));
}

#[tokio::test]
async fn provider_turns_keep_usage_but_never_share_sessions_with_a_login() {
    use super::Sessions;
    let Some(w) = World::new("load") else { return };
    let chat = &w.task.conversations[0];
    w.send("First").await.unwrap();
    let task = w.task();
    assert!(Sessions::Login.stored(Some(&task), chat, AGENT).is_some());
    assert!(Sessions::Provider
        .stored(Some(&task), chat, AGENT)
        .is_none());

    let mut outcome = RunOutcome {
        stop: "end_turn".into(),
        session: Some("fixture-provider-id".into()),
        resume: Resume::Resumed,
        reported: Reported {
            tokens: Some(40),
            ..Default::default()
        },
    };
    Sessions::Provider.finish(&mut outcome);
    assert_eq!(outcome.resume, Resume::New);
    assert!(outcome.session.is_none());
    let host: Arc<dyn Host> = w.host.clone();
    super::keep(
        &host,
        w.host.dir.path(),
        &task,
        chat,
        AGENT,
        "Fake",
        &outcome,
    );
    let task = w.task();
    assert!(Sessions::Login.stored(Some(&task), chat, AGENT).is_none());
    assert!(!serde_json::to_string(&task.agent_sessions)
        .unwrap()
        .contains("fixture-provider-id"));
    assert_eq!(task.agent_usage.tokens, Some(340));
    w.send("Back to login").await.unwrap();
    assert!(w.calls().iter().all(|call| call.get("load").is_none()));
    assert!(Sessions::Login
        .stored(Some(&w.task()), chat, AGENT)
        .is_some());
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
    // Each turn has its own part in the traces, which add up to the same.
    let runs = w.traced();
    assert_eq!(runs.len(), 2);
    let costs: Vec<_> = runs.iter().map(|r| (r.cost * 100.0).round()).collect();
    assert_eq!(costs, [10.0, 15.0]);
    for run in runs {
        assert_eq!((run.tokens, run.estimate), (Some(300), Some(0.0)));
        assert!(run.millis.is_some() && run.outcome.is_some());
    }
}

#[tokio::test]
async fn an_unrelated_load_error_never_resends_history() {
    for mode in ["internal", "denied", "transient"] {
        let Some(w) = World::new(mode) else { return };
        w.send("Hello").await.unwrap();
        let before = w.calls().len();
        assert!(w.send("Go on").await.is_err(), "{mode}");
        let calls = w.calls();
        let later = &calls[before..];
        assert!(later.iter().any(|c| c.get("load").is_some()));
        assert!(later
            .iter()
            .all(|c| c.get("new").is_none() && c.get("prompt").is_none()));
    }
}

/// It is on screen, and the engine's own replies keep theirs.
#[tokio::test]
async fn what_an_agent_said_before_it_failed_stays_in_the_chat() {
    let Some(w) = World::new("load") else { return };
    assert!(w.send("please break").await.is_err());
    let chat = store::load_conversation(w.host.dir.path(), &w.task.conversations[0]).unwrap();
    let last = chat.messages.last().map(crate::chat::context::message_text);
    assert_eq!(last.as_deref(), Some("Half an answer"));
    // It ended before it was asked what it used: that is not known, and its time is.
    let runs = w.traced();
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].outcome.as_deref(), Some("error"));
    assert_eq!((runs[0].tokens, runs[0].estimate), (None, None));
    assert!(runs[0].millis.is_some());
}

/// What it had reported by the time the person pressed Stop counts; the rest is not known.
#[tokio::test]
async fn a_stopped_agent_keeps_what_it_had_reported() {
    for (mode, tokens, cost) in [("load", Some(300), Some(0.10)), ("silent", None, None)] {
        let Some(w) = World::new(mode) else { return };
        let stop = async {
            while !w.host.streamed_text().contains("please wait") {
                tokio::time::sleep(std::time::Duration::from_millis(20)).await;
            }
            assert!(w.host.state.cancel(&w.task.conversations[0]));
        };
        let (stopped, ()) = tokio::join!(w.send("please wait"), stop);
        assert!(stopped.unwrap());
        let runs = w.traced();
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].outcome.as_deref(), Some("cancelled"));
        assert!(runs[0].millis.is_some());
        assert_eq!(runs[0].tokens, tokens);
        assert_eq!(runs[0].cost, cost.unwrap_or_default());
        assert_eq!(runs[0].estimate, cost.map(|_| 0.0));
    }
}

#[tokio::test]
async fn a_refused_session_does_not_block_the_next_message() {
    let Some(w) = World::new("internal") else {
        return;
    };
    w.send("Hello").await.unwrap();
    let error = w.send("Go on").await.unwrap_err();
    assert_eq!(error.to_string(), super::RESUME_REFUSED);
    let before = w.calls().len();
    w.send("And now").await.unwrap();
    let calls = w.calls();
    let later = &calls[before..];
    assert!(later.iter().all(|c| c.get("load").is_none()));
    let prompt = later.iter().find_map(|c| c["prompt"].as_str()).unwrap();
    assert!(prompt.contains("Hello") && prompt.contains("And now"));
}

#[tokio::test]
async fn a_signed_out_agent_is_named_and_keeps_its_session() {
    let Some(w) = World::new("expired") else {
        return;
    };
    w.send("Hello").await.unwrap();
    for _ in 0..2 {
        let before = w.calls().len();
        let error = w.send("Go on").await.unwrap_err();
        assert_eq!(
            error,
            "You are not signed in to Fake agent. Sign in to it, then send your message again."
        );
        // The session is still there: after signing in, the chat goes on with it.
        assert!(w.calls()[before..].iter().any(|c| c.get("load").is_some()));
    }
}

/// The page lists these sentences by hand, and its catalog is built from that list.
#[test]
fn what_the_chat_says_about_a_lost_session_is_translated() {
    use crate::chat::ui_language::untranslated;
    let notices = [Resume::Unsupported, Resume::Failed]
        .map(|resume| super::fallback_notice("{0}", resume).unwrap());
    for text in notices
        .iter()
        .map(String::as_str)
        .chain([super::RESUME_REFUSED])
    {
        assert_eq!(untranslated(text), Vec::<&str>::new(), "{text}");
    }
    assert!(!untranslated("A sentence the page does not list.").is_empty());
}

#[tokio::test]
async fn an_agent_that_cannot_resume_starts_again_with_a_summary() {
    for (mode, says) in [
        ("noload", "cannot pick up where it left off"),
        ("refuse", "could not pick up where it left off"),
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
    assert_eq!(w.traced().len(), 2);
    for run in w.traced() {
        assert_eq!((run.tokens, run.estimate), (None, None), "not known");
        assert!(run.millis.is_some());
    }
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
    assert!(w.host.streamed_text().contains("+proposed"));
}

#[tokio::test]
async fn sign_in_retries_load_and_streams_plans_and_diffs() {
    let Some(w) = World::new("auth") else { return };
    w.send("Hello").await.unwrap();
    let choose = async {
        loop {
            for event in w.host.events() {
                if let ChatEvent::Question {
                    call_id, options, ..
                } = event
                {
                    assert!(call_id.starts_with("acp-auth:"));
                    assert_eq!(options, ["First", "Browser"]);
                    assert!(w.host.state.answer(&call_id, "1".into()));
                    return;
                }
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    };
    tokio::time::timeout(std::time::Duration::from_secs(15), async {
        let (sent, ()) = tokio::join!(w.send("Edit"), choose);
        sent.unwrap();
    })
    .await
    .unwrap();
    let calls = w.calls();
    let loads: Vec<_> = calls.iter().filter_map(|m| m.get("load")).collect();
    assert_eq!(loads.len(), 2);
    assert_eq!(loads[0], loads[1]);
    assert!(calls.iter().any(|m| m["auth"]["methodId"] == "b"));
    let text = w.host.streamed_text();
    for part in [
        "▶ Edit notes",
        "✓ Edit notes",
        "```diff",
        "new.md",
        "+created",
        "notes.md",
        "-before",
        "+after",
        "Answer to: Edit",
    ] {
        assert!(text.contains(part), "{text}");
    }
}

#[tokio::test]
async fn grants_do_not_cross_agents_chats_or_inputs() {
    use crate::tools::registry::ApprovalDecision::{Always, Deny};
    let test = Arc::new(TestHost::new());
    let host: Arc<dyn Host> = test.clone();
    let dir = test.dir.path();
    let mut agent = AcpAgent {
        id: "one".into(),
        name: "Demo".into(),
        command: "demo".into(),
        args: vec![],
        detected: false,
    };
    let action =
        |path: &str| serde_json::json!({"toolCall":{"title":"Edit", "rawInput":{"path":path}}});
    *test.answer.lock().unwrap() = Always;
    assert_eq!(
        super::permit(&host, dir, "chat", &agent, action("a"), false).await,
        Always
    );
    *test.answer.lock().unwrap() = Deny;
    assert_eq!(
        super::permit(&host, dir, "chat", &agent, action("b"), false).await,
        Deny
    );
    assert_eq!(
        super::permit(&host, dir, "other", &agent, action("a"), false).await,
        Deny
    );
    agent.id = "two".into();
    assert_eq!(
        super::permit(&host, dir, "chat", &agent, action("a"), false).await,
        Deny
    );
}

fn in_chat(id: &str) -> TurnRequest {
    TurnRequest {
        conversation_id: id.into(),
        ..TurnRequest::default()
    }
}

/// A program that wants a sign-in does not wait for one in a run that nobody watches.
#[tokio::test(start_paused = true)]
async fn a_sign_in_is_not_asked_when_nobody_is_there() {
    let test = Arc::new(TestHost::new());
    let host: Arc<dyn Host> = test.clone();
    let (_tx, rx) = tokio::sync::watch::channel(false);
    let asked = TurnRequest {
        approval: crate::chat::tools::ApprovalMode::Autonomous,
        ..in_chat("chat")
    };
    let sign_in = super::sign_in(&host, &asked, "Fake", vec!["Browser".into()], rx);
    let waited = std::time::Duration::from_secs(1);
    assert_eq!(tokio::time::timeout(waited, sign_in).await, Ok(None));
    assert!(test.events.lock().unwrap().is_empty(), "no question");
}

/// Where nobody can answer, a program's question is answered at once and shows no card.
#[tokio::test]
async fn a_program_is_refused_at_once_when_nobody_is_there() {
    let test = Arc::new(TestHost::new());
    let host: Arc<dyn Host> = test.clone();
    let agent = AcpAgent {
        id: "one".into(),
        name: "Demo".into(),
        command: "demo".into(),
        args: vec![],
        detected: false,
    };
    let action = serde_json::json!({ "toolCall": { "title": "Edit" } });
    let said = super::permit(&host, test.dir.path(), "chat", &agent, action, true).await;
    assert_eq!(said, crate::tools::registry::ApprovalDecision::Deny);
    assert!(test.approvals.lock().unwrap().is_empty());
}

#[tokio::test]
async fn always_survives_new_process_until_revoked() {
    use crate::chat::grants;
    use crate::tools::registry::ApprovalDecision;
    let Some(w) = World::new("load") else { return };
    *w.host.answer.lock().unwrap() = ApprovalDecision::Always;
    w.send("please write").await.unwrap();
    *w.host.answer.lock().unwrap() = ApprovalDecision::Deny;
    w.send("please write").await.unwrap();
    assert_eq!(w.host.approvals.lock().unwrap().len(), 1);
    let dir = w.host.dir.path();
    grants::revoke(dir, &grants::list(dir)[0].id).unwrap();
    w.send("please write").await.unwrap();
    let calls = w.calls();
    let choices: Vec<_> = calls
        .iter()
        .filter_map(|m| m["permission"]["optionId"].as_str())
        .collect();
    assert_eq!(choices, ["keep", "keep", "no"]);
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
        &[std::path::Path::new(&repo.path).into()],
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
