use super::*;

#[test]
fn references_and_command_lines() {
    assert_eq!(find("agentcli/codex").map(|c| c.name), Some("Codex"));
    assert!(find("agentcli/other").is_none());
    assert!(find("openai/codex").is_none());
    let claude = find("agentcli/claude-code").unwrap();
    assert_eq!(
        args(claude, "hi", None),
        ["-p", "hi", "--output-format", "stream-json", "--verbose"]
    );
    assert_eq!(
        args(claude, "hi", Some("s1")),
        [
            "-p",
            "hi",
            "--output-format",
            "stream-json",
            "--verbose",
            "--resume",
            "s1"
        ]
    );
    let codex = find("agentcli/codex").unwrap();
    assert_eq!(
        args(codex, "hi", None),
        ["exec", "--json", "--skip-git-repo-check", "hi"]
    );
    assert_eq!(
        args(codex, "hi", Some("t1")),
        [
            "exec",
            "--json",
            "--skip-git-repo-check",
            "resume",
            "t1",
            "hi"
        ]
    );
    let gemini = find("agentcli/gemini").unwrap();
    assert_eq!(args(gemini, "hi", None), ["-p", "hi"]);
    assert!(can_resume(claude) && can_resume(codex) && !can_resume(gemini));
}

#[test]
fn the_prompt_carries_the_conversation() {
    let mut c = Conversation::new("x".into(), None, None);
    c.messages.push(Message::user("Write a parser"));
    let p = prompt(&c);
    assert_eq!(
        (p.full.as_str(), p.latest.as_str()),
        ("Write a parser", "Write a parser")
    );
    c.messages.push(Message::assistant("Done: parser.rs"));
    c.messages.push(Message::user("Now add tests"));
    let p = prompt(&c);
    assert!(p.full.contains("Write a parser") && p.full.contains("Done: parser.rs"));
    assert!(p.full.trim_end().ends_with("Now add tests"));
    assert_eq!(p.latest, "Now add tests");
}

#[test]
fn output_lines_are_read_leniently() {
    let mut said = Vec::new();
    let mut on_text = |t: String| said.push(t);
    let mut r = Reading::default();
    for line in [
        r#"{"type":"system","subtype":"init","session_id":"abc"}"#,
        "a line that is not JSON",
        r#"{"type":"assistant","message":{"content":[{"type":"tool_use","name":"Read"}]}}"#,
        r#"{"type":"assistant","message":{"content":[{"type":"text","text":"One."}]}}"#,
        r#"{"type":"assistant","message":{"content":[{"type":"text","text":"Two."}]}}"#,
        r#"{"type":"result","is_error":false,"result":"Two.","session_id":"abc","total_cost_usd":0.5,"usage":{"input_tokens":10,"output_tokens":5,"cache_read_input_tokens":100}}"#,
    ] {
        r.line(Output::ClaudeStream, line, &mut on_text);
    }
    assert_eq!(r.text, "One.\n\nTwo.");
    assert_eq!(r.session.as_deref(), Some("abc"));
    assert_eq!(r.reported.tokens, Some(115));
    assert_eq!(r.reported.cost, Cost::usd(0.5));

    let mut r = Reading::default();
    for line in [
        r#"{"type":"thread.started","thread_id":"t-9"}"#,
        r#"{"type":"item.completed","item":{"id":"i0","type":"reasoning","text":"hmm"}}"#,
        r#"{"type":"item.completed","item":{"id":"i1","type":"agent_message","text":"Done."}}"#,
        r#"{"type":"turn.completed","usage":{"input_tokens":30,"cached_input_tokens":20,"output_tokens":7}}"#,
    ] {
        r.line(Output::CodexJson, line, &mut on_text);
    }
    assert_eq!(r.text, "Done.");
    assert_eq!(r.session.as_deref(), Some("t-9"));
    assert_eq!(r.reported.tokens, Some(37));
    assert_eq!(r.reported.cost, None);
}

/// A fake `claude`: logs its arguments, folder and environment next to itself, answers in
/// `stream-json`, and fails a resume of the session "gone".
#[cfg(unix)]
const FAKE_CLAUDE: &str = r#"
import json, os, sys
a = sys.argv[1:]
log = os.path.join(os.path.dirname(os.path.abspath(__file__)), "calls.jsonl")
with open(log, "a") as f:
    f.write(json.dumps({"args": a, "cwd": os.getcwd(), "env": dict(os.environ)}) + "\n")
resume = a[a.index("--resume") + 1] if "--resume" in a else None
if resume == "gone":
    sys.stderr.write("No conversation found with session ID: gone\n")
    sys.exit(1)
sid = resume or "sess-new"
prompt = a[a.index("-p") + 1]
def out(m): print(json.dumps(m), flush=True)
out({"type": "system", "subtype": "init", "session_id": sid})
out({"type": "assistant", "message": {"content": [{"type": "text", "text": "Got: " + prompt}]}})
out({"type": "result", "subtype": "success", "is_error": False, "result": "Got: " + prompt, "session_id": sid, "total_cost_usd": 0.25, "usage": {"input_tokens": 100, "output_tokens": 20}})
"#;

#[cfg(unix)]
async fn run_fake(
    cli: &Cli,
    program: &Path,
    cwd: &Path,
    prompt: &Prompt,
    resume: Option<&str>,
) -> (RunOutcome, String) {
    use crate::chat::agent_process::fakes;
    let (_tx, rx) = watch::channel(false);
    let text = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
    let run = fakes::past_busy(|| {
        text.lock().unwrap().clear();
        let sink = text.clone();
        let spec = RunSpec {
            program,
            args: &[],
            cwd,
            prompt,
            resume,
        };
        drive(
            cli,
            spec,
            move |t| sink.lock().unwrap().push_str(&t),
            rx.clone(),
        )
    })
    .await
    .unwrap();
    let text = text.lock().unwrap().clone();
    (run, text)
}

#[cfg(unix)]
#[tokio::test]
async fn a_program_session_is_resumed_or_started_again() {
    use crate::chat::agent_process::fakes;
    let Some(python) = fakes::python() else {
        return;
    };
    let bin = tempfile::tempdir().unwrap();
    let work = tempfile::tempdir().unwrap();
    let claude = fakes::script(bin.path(), "claude", &python, FAKE_CLAUDE);
    let cli = find("agentcli/claude-code").unwrap();
    let prompt = Prompt {
        full: "Earlier: hello\n\nNow: go on".into(),
        latest: "go on".into(),
    };

    // A first run: a new session with the whole chat; its id, cost and tokens are read.
    let (run, text) = run_fake(cli, &claude, work.path(), &prompt, None).await;
    assert_eq!(run.resume, Resume::New);
    assert_eq!(run.session.as_deref(), Some("sess-new"));
    assert_eq!(run.reported.cost, Cost::usd(0.25));
    assert_eq!(run.reported.tokens, Some(120));
    assert!(text.starts_with("Got: Earlier: hello"), "{text}");

    // The next run resumes it, with only the new message.
    let (run, text) = run_fake(cli, &claude, work.path(), &prompt, Some("sess-new")).await;
    assert_eq!(run.resume, Resume::Resumed);
    assert_eq!(text, "Got: go on");
    let calls = fakes::calls(&bin.path().join("calls.jsonl"));
    let last = &calls.last().unwrap()["args"];
    assert!(last.as_array().unwrap().iter().any(|a| a == "--resume"));
    // The program ran in the folder it was given.
    let cwd = std::path::PathBuf::from(calls[0]["cwd"].as_str().unwrap());
    assert_eq!(
        cwd.canonicalize().unwrap(),
        work.path().canonicalize().unwrap()
    );

    // A session that is gone: run once more as a new session, with the whole chat.
    let (run, text) = run_fake(cli, &claude, work.path(), &prompt, Some("gone")).await;
    assert_eq!(run.resume, Resume::Failed);
    assert_eq!(run.session.as_deref(), Some("sess-new"));
    assert!(text.starts_with("Got: Earlier: hello"), "{text}");
}

#[cfg(unix)]
#[tokio::test]
async fn a_text_program_reports_nothing() {
    use crate::chat::agent_process::fakes;
    let Some(python) = fakes::python() else {
        return;
    };
    let bin = tempfile::tempdir().unwrap();
    let gemini = fakes::script(
        bin.path(),
        "gemini",
        &python,
        "import sys\nprint('Plain answer to ' + sys.argv[2])\n",
    );
    let cli = find("agentcli/gemini").unwrap();
    let prompt = Prompt {
        full: "all of it".into(),
        latest: "this".into(),
    };
    let (run, text) = run_fake(cli, &gemini, bin.path(), &prompt, Some("old")).await;
    assert_eq!(text.trim(), "Plain answer to all of it");
    assert_eq!(run.resume, Resume::Unsupported);
    assert_eq!(run.session, None);
    assert_eq!(run.reported, Reported::default());
}
