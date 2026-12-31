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
    let mut said = String::new();
    let mut on_text = |t: String| said.push_str(&t);
    let mut answer = Answer::default();
    let mut r = Reading::default();
    for line in [
        r#"{"type":"system","subtype":"init","session_id":"abc"}"#,
        "a line that is not JSON",
        r#"{"type":"assistant","message":{"content":[{"type":"tool_use","name":"Read"}]}}"#,
        r#"{"type":"assistant","message":{"content":[{"type":"text","text":"One."}]}}"#,
        r#"{"type":"assistant","message":{"content":[{"type":"text","text":"Two."}]}}"#,
        r#"{"type":"result","is_error":false,"result":"Two.","session_id":"abc","total_cost_usd":0.5,"usage":{"input_tokens":10,"output_tokens":5,"cache_read_input_tokens":100}}"#,
    ] {
        if let Some(text) = r.line(Output::ClaudeStream, line) {
            answer
                .push(&text, true, |_, s| Ok(s.into()), &mut on_text)
                .unwrap();
        }
    }
    answer.finish(&mut on_text);
    assert_eq!(said, "One.\n\nTwo.");
    assert_eq!(r.session.as_deref(), Some("abc"));
    assert_eq!(r.reported.tokens, Some(115));
    assert_eq!(r.reported.cost, Cost::usd(0.5));

    let mut r = Reading::default();
    let mut said = String::new();
    for line in [
        r#"{"type":"thread.started","thread_id":"t-9"}"#,
        r#"{"type":"item.completed","item":{"id":"i0","type":"reasoning","text":"hmm"}}"#,
        r#"{"type":"item.completed","item":{"id":"i1","type":"agent_message","text":"Done."}}"#,
        r#"{"type":"turn.completed","usage":{"input_tokens":30,"cached_input_tokens":20,"output_tokens":7}}"#,
    ] {
        if let Some(text) = r.line(Output::CodexJson, line) {
            said.push_str(&text);
        }
    }
    assert_eq!(said, "Done.");
    assert_eq!(r.session.as_deref(), Some("t-9"));
    assert_eq!(r.reported.tokens, Some(37));
    assert_eq!(r.reported.cost, None);
}

#[test]
fn fragmented_answers_are_filtered_before_paragraph_breaks() {
    // Simulate Access::filter's contract: keep a possible prefix for the next chunk.
    fn filter(pending: &mut String, text: &str) -> Result<String, ChatError> {
        pending.push_str(text);
        if pending.contains("fixture") {
            return Err(failed());
        }
        let keep = (1.."fixture".len())
            .rev()
            .find(|&n| pending.ends_with(&"fixture"[..n]))
            .unwrap_or(0);
        Ok(pending.drain(..pending.len() - keep).collect())
    }
    for output in [Output::ClaudeStream, Output::CodexJson] {
        for (last, blocked) in [("ure", true), ("ion", false)] {
            let mut answer = Answer::default();
            let mut reading = Reading::default();
            let mut shown = String::new();
            let mut emit = |text: String| shown.push_str(&text);
            for part in ["Hello 🌍 fi", "xt", last] {
                let line = if output == Output::ClaudeStream {
                    serde_json::json!({"type":"assistant","message":{"content":[{"type":"text","text":part}]}})
                } else {
                    serde_json::json!({"type":"item.completed","item":{"type":"agent_message","text":part}})
                };
                let text = reading.line(output, &line.to_string()).unwrap();
                let result = answer.push(&text, true, filter, &mut emit);
                assert_eq!(result.is_err(), blocked && part == last);
            }
            if !blocked {
                answer.finish(&mut emit);
            }
            assert_eq!(
                shown,
                if blocked {
                    "Hello 🌍 "
                } else {
                    "Hello 🌍 fi\n\nxt\n\nion"
                }
            );
        }
    }
}

#[test]
fn structured_errors_are_terminal_and_never_become_answers() {
    for (output, error) in [
        (
            Output::CodexJson,
            r#"{"type":"turn.failed","error":{"message":"fixture"}}"#,
        ),
        (
            Output::ClaudeStream,
            r#"{"type":"result","is_error":true,"result":"fixture"}"#,
        ),
        (
            Output::ClaudeStream,
            r#"{"type":"result","subtype":"error_during_execution","result":"fixture"}"#,
        ),
        (
            Output::ClaudeStream,
            r#"{"type":"assistant","error":"authentication_failed","message":{"content":[{"type":"text","text":"fixture"}]}}"#,
        ),
    ] {
        let mut r = Reading::default();
        assert!(r.line(output, error).is_none());
        assert!(r.failed && r.result.is_none());
        assert!(r
            .line(output, r#"{"type":"result","result":"fixture"}"#)
            .is_none());
        assert!(r.failed && r.result.is_none());
    }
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
    let open = fakes::open();
    let run = fakes::past_busy(|| {
        text.lock().unwrap().clear();
        let sink = text.clone();
        let spec = RunSpec {
            access: None,
            pass: &open,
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
    let calls = fakes::calls(&bin.path().join("calls.jsonl"));
    assert_eq!(calls.len(), 4);
    assert_eq!(
        calls[2]["args"],
        serde_json::json!(args(cli, &prompt.latest, Some("gone")))
    );
    assert_eq!(
        calls[3]["args"],
        serde_json::json!(args(cli, &prompt.full, None))
    );
}

/// Codex 0.179 sends these while it retries, then goes on with the turn.
#[test]
fn a_codex_reconnection_is_not_the_end_of_the_turn() {
    let mut r = Reading::default();
    let retry = r#"{"type":"error","message":"Reconnecting... 2/5 (stream disconnected)"}"#;
    assert!(r.line(Output::CodexJson, retry).is_none());
    assert!(!r.failed && r.result.is_none());
    let answer = r#"{"type":"item.completed","item":{"type":"agent_message","text":"Done."}}"#;
    assert_eq!(r.line(Output::CodexJson, answer).as_deref(), Some("Done."));
}

#[test]
fn only_the_exact_session_is_reported_missing() {
    let codex = "Error: thread/resume: thread/resume failed: no rollout found for thread id s1";
    for (output, line, missing) in [
        (
            Output::ClaudeStream,
            "No conversation found with session ID: s1".into(),
            true,
        ),
        (
            Output::ClaudeStream,
            "No conversation found with session ID: s12".into(),
            false,
        ),
        (Output::CodexJson, codex.to_owned(), true),
        (Output::CodexJson, format!("{codex} (code -32600)"), true),
        (Output::CodexJson, format!("{codex}2 (code -32600)"), false),
        (Output::CodexJson, format!("note: {codex}"), false),
        (
            Output::CodexJson,
            "Error: Not logged in. Run `codex login`".into(),
            false,
        ),
        (Output::Text, codex.to_owned(), false),
    ] {
        assert_eq!(says_missing(output, &line, "s1"), missing, "{line}");
    }
    assert!(!says_missing(
        Output::ClaudeStream,
        "No conversation found with session ID: ",
        ""
    ));
}

/// The exact shapes Claude Code 2.1 and Codex 0.179 give a session they no longer have.
#[cfg(unix)]
#[tokio::test]
async fn a_missing_session_as_current_programs_report_it_starts_again() {
    use crate::chat::agent_process::fakes;
    let Some(python) = fakes::python() else {
        return;
    };
    for (reference, body) in [
        (
            "agentcli/claude-code",
            r#"
import json, sys
def out(m): print(json.dumps(m), flush=True)
if "--resume" in sys.argv:
    text = "No conversation found with session ID: gone"
    out({"type": "result", "subtype": "error_during_execution", "is_error": True, "num_turns": 0, "session_id": "gone", "total_cost_usd": 0, "errors": [text]})
    sys.stderr.write(text + "\n")
    sys.exit(1)
out({"type": "system", "subtype": "init", "session_id": "fresh"})
out({"type": "result", "subtype": "success", "is_error": False, "result": "Got: " + sys.argv[sys.argv.index("-p") + 1], "session_id": "fresh"})
"#,
        ),
        (
            "agentcli/codex",
            r#"
import json, sys
def out(m): print(json.dumps(m), flush=True)
if "resume" in sys.argv:
    sys.stderr.write("WARNING: " + "x" * 2000 + "\nError: thread/resume: thread/resume failed: no rollout found for thread id gone (code -32600)\n")
    sys.exit(1)
out({"type": "thread.started", "thread_id": "fresh"})
out({"type": "error", "message": "Reconnecting... 2/5"})
out({"type": "item.completed", "item": {"type": "agent_message", "text": "Got: " + sys.argv[-1]}})
"#,
        ),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let program = fakes::script(dir.path(), "cli", &python, body);
        let prompt = Prompt {
            latest: "now".into(),
            full: "history then now".into(),
        };
        let cli = find(reference).unwrap();
        let (run, text) = run_fake(cli, &program, dir.path(), &prompt, Some("gone")).await;
        assert_eq!(run.resume, Resume::Failed, "{reference}");
        assert_eq!(run.session.as_deref(), Some("fresh"));
        assert_eq!(text, "Got: history then now");
    }
}

/// What Claude Code 2.1.355 and Codex 0.179 print without a sign-in or with one that no longer
/// works, and the exit code Gemini CLI's source gives it. Nothing they say is passed on.
#[cfg(unix)]
#[tokio::test]
async fn a_missing_sign_in_is_told_apart_and_nothing_else_is() {
    use crate::chat::agent_process::{fakes, signed_out_of};
    let Some(python) = fakes::python() else {
        return;
    };
    let claude = |error: &str| {
        format!(
            r#"
import json, sys
print(json.dumps({{"type": "system", "subtype": "init", "session_id": "s"}}))
print(json.dumps({{"type": "assistant", "error": "{error}", "message": {{"content": [{{"type": "text", "text": "Not logged in · private"}}]}}}}))
sys.exit(1)
"#
        )
    };
    let codex = |message: &str| {
        format!(
            r#"
import json, sys
print(json.dumps({{"type": "thread.started", "thread_id": "s"}}))
print(json.dumps({{"type": "turn.failed", "error": {{"message": "{message}"}}}}))
sys.exit(1)
"#
        )
    };
    let stderr = |line: &str, code: i32| {
        format!("import sys\nsys.stderr.write('WARNING: private\\n{line}\\n')\nsys.exit({code})\n")
    };
    let not_logged_in = "Error: Not logged in. Run `codex login` or set CODEX_API_KEY.";
    let expired = "Your access token could not be refreshed because your refresh token has expired. Please log out and sign in again.";
    for (reference, body, signed_out) in [
        (
            "agentcli/claude-code",
            claude("authentication_failed"),
            true,
        ),
        ("agentcli/claude-code", claude("rate_limit"), false),
        ("agentcli/claude-code", stderr(not_logged_in, 1), false),
        ("agentcli/codex", stderr(not_logged_in, 1), true),
        ("agentcli/codex", stderr("Error: Not logged", 1), false),
        ("agentcli/codex", codex(expired), true),
        ("agentcli/codex", codex("private: sign in again."), false),
        ("agentcli/gemini", stderr("private", 41), true),
        ("agentcli/gemini", stderr("private", 1), false),
    ] {
        for resume in [None, Some("s")] {
            let dir = tempfile::tempdir().unwrap();
            let program = fakes::script(dir.path(), "cli", &python, &body);
            let prompt = Prompt {
                latest: "now".into(),
                full: "history".into(),
            };
            let spec = RunSpec {
                access: None,
                pass: &crate::chat::agent_process::fakes::open(),
                program: &program,
                args: &[],
                cwd: dir.path(),
                prompt: &prompt,
                resume,
            };
            let (_tx, rx) = watch::channel(false);
            let cli = find(reference).unwrap();
            let run = fakes::past_busy(|| drive(cli, spec, |_| panic!("no answer"), rx.clone()));
            let error = run.await.unwrap_err();
            let hint = signed_out_of(cli.name, &error).map(|e| e.to_string());
            if signed_out {
                let hint = hint.expect(&body);
                assert!(hint.contains(cli.name) && !hint.contains("private"));
            } else {
                assert!(hint.is_none(), "{body}");
                assert_eq!(error.to_string(), "The agent refused the request.");
            }
        }
    }
}

/// Codex's diagnostics are read on every run, so a helper it leaves behind may hold them open.
#[cfg(unix)]
#[tokio::test]
async fn a_helper_holding_stderr_does_not_fail_an_answered_run() {
    use crate::chat::agent_process::fakes;
    let Some(python) = fakes::python() else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let program = fakes::script(
        dir.path(),
        "cli",
        &python,
        r#"
import json, subprocess
subprocess.Popen(["sleep", "8"], stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL)
print(json.dumps({"type": "item.completed", "item": {"type": "agent_message", "text": "Done."}}))
"#,
    );
    let prompt = Prompt {
        latest: "now".into(),
        full: "history".into(),
    };
    let cli = find("agentcli/codex").unwrap();
    let start = std::time::Instant::now();
    let (_, text) = run_fake(cli, &program, dir.path(), &prompt, None).await;
    assert_eq!(text, "Done.");
    assert!(start.elapsed() < Duration::from_secs(5));
}

#[cfg(unix)]
#[tokio::test]
async fn failures_never_retry_with_history_or_publish_diagnostics() {
    use crate::chat::agent_process::fakes;
    let Some(python) = fakes::python() else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let program = fakes::script(
        dir.path(),
        "cli",
        &python,
        r#"
import json, sys
with open('calls.jsonl', 'a') as log:
    log.write(json.dumps(sys.argv) + '\n')
if '--json' in sys.argv:
    print(json.dumps({'type':'item.completed','item':{'type':'agent_message','text':'partial'}}))
    print(json.dumps({'type':'turn.failed','error':{'message':'fixture failure'}}))
    sys.exit(0)
mode = sys.argv[sys.argv.index('-p') + 1]
if mode == 'wrong-id':
    sys.stderr.write('No conversation found with session ID: other\n')
    sys.exit(1)
if mode == 'wrong-exit':
    sys.stderr.write('No conversation found with session ID: login\n')
    sys.exit(2)
if mode == 'noisy':
    sys.stderr.write('fixture' * 50000 + '\nNo conversation found with session ID: login\n')
    sys.exit(1)
if mode == 'blank':
    print('')
    sys.stderr.write('No conversation found with session ID: login\n')
    sys.exit(1)
print('fixture raw diagnostic')
if mode == 'mixed':
    sys.stderr.write('No conversation found with session ID: login\n')
    sys.exit(1)
sys.stderr.write('fixture authentication failure\n')
if mode == 'partial':
    print(json.dumps({'type':'assistant', 'message':{'content':[{'type':'text','text':'partial'}]}}))
if mode == 'structured':
    print(json.dumps({'type':'result', 'is_error':True, 'result':'fixture failed'}))
    sys.exit(0)
if mode == 'fallback':
    print(json.dumps({'type':'result', 'result':'fixture fallback'}))
sys.exit(1)
"#,
    );
    for (index, mode) in [
        "empty",
        "partial",
        "structured",
        "fallback",
        "wrong-id",
        "wrong-exit",
        "noisy",
        "blank",
        "mixed",
        "codex",
    ]
    .into_iter()
    .enumerate()
    {
        let cli = find(if mode == "codex" {
            "agentcli/codex"
        } else {
            "agentcli/claude-code"
        })
        .unwrap();
        let prompt = Prompt {
            latest: mode.into(),
            full: "history".into(),
        };
        let spec = RunSpec {
            access: None,
            pass: &crate::chat::agent_process::fakes::open(),
            program: &program,
            args: &[],
            cwd: dir.path(),
            prompt: &prompt,
            resume: Some("login"),
        };
        let (_tx, rx) = watch::channel(false);
        let shown = std::cell::RefCell::new(String::new());
        let run = fakes::past_busy(|| {
            drive(
                cli,
                spec,
                |text| shown.borrow_mut().push_str(&text),
                rx.clone(),
            )
        });
        let error = timeout(Duration::from_secs(5), run)
            .await
            .unwrap()
            .unwrap_err();
        assert_eq!(error.to_string(), "The agent refused the request.");
        assert_eq!(
            shown.into_inner(),
            if matches!(mode, "partial" | "codex") {
                "partial"
            } else {
                ""
            }
        );
        let calls = fakes::calls(&dir.path().join("calls.jsonl"));
        assert_eq!(calls.len(), index + 1);
        assert!(!calls[index].to_string().contains("history"));
    }
}

#[tokio::test(start_paused = true)]
async fn stdout_eof_limits_both_stalled_exit_and_inherited_stderr() {
    use std::future::{pending, ready};
    for inherited in [true, false] {
        let diagnostic = async {
            if inherited {
                pending::<()>().await;
            }
            Said::Nothing
        };
        let start = tokio::time::Instant::now();
        let result = finish_process(ready(Ok(())), diagnostic, pending()).await;
        assert!(result.is_err());
        assert!((Duration::from_secs(5)..Duration::from_secs(6)).contains(&start.elapsed()));
    }
}

#[tokio::test]
async fn cancellation_before_launch_never_opens_the_program() {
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
        resume: Some("login"),
    };
    let (_tx, rx) = watch::channel(true);
    let result = drive(
        find("agentcli/claude-code").unwrap(),
        spec,
        |_| panic!(),
        rx,
    )
    .await
    .unwrap();
    assert_eq!(result.stop, "cancelled");
}

#[cfg(unix)]
#[tokio::test]
async fn cancelling_after_stdout_eof_interrupts_the_exit_wait() {
    use crate::chat::agent_process::fakes;
    let Some(python) = fakes::python() else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let program = fakes::script(
        dir.path(),
        "cli",
        &python,
        r#"
import os, time
os.close(1)
open('closed', 'w').close()
time.sleep(30)
"#,
    );
    let prompt = Prompt {
        latest: "now".into(),
        full: "history".into(),
    };
    let spec = RunSpec {
        access: None,
        pass: &crate::chat::agent_process::fakes::open(),
        program: &program,
        args: &[],
        cwd: dir.path(),
        prompt: &prompt,
        resume: None,
    };
    let (tx, rx) = watch::channel(false);
    let cancel = async {
        while !dir.path().join("closed").exists() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        tx.send(true).unwrap();
    };
    let drive = fakes::past_busy(|| {
        drive(
            find("agentcli/gemini").unwrap(),
            spec,
            |_| panic!(),
            rx.clone(),
        )
    });
    let (result, ()) = timeout(Duration::from_secs(3), async {
        tokio::join!(drive, cancel)
    })
    .await
    .unwrap();
    assert_eq!(result.unwrap().stop, "cancelled");
}

#[cfg(unix)]
#[tokio::test]
async fn cancellation_keeps_already_reported_login_usage_and_session() {
    use crate::chat::agent_process::fakes;
    let Some(python) = fakes::python() else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let program = fakes::script(
        dir.path(),
        "cli",
        &python,
        r#"
import json, time
print(json.dumps({'type':'thread.started','thread_id':'login'}))
print(json.dumps({'type':'turn.completed','usage':{'input_tokens':42}}))
print(json.dumps({'type':'item.completed','item':{'type':'agent_message','text':'partial'}}), flush=True)
time.sleep(30)
"#,
    );
    let prompt = Prompt {
        latest: "now".into(),
        full: "history".into(),
    };
    let spec = RunSpec {
        access: None,
        pass: &crate::chat::agent_process::fakes::open(),
        program: &program,
        args: &[],
        cwd: dir.path(),
        prompt: &prompt,
        resume: Some("login"),
    };
    let (tx, rx) = watch::channel(false);
    let run = fakes::past_busy(|| {
        drive(
            find("agentcli/codex").unwrap(),
            spec,
            |text| {
                assert_eq!(text, "partial");
                tx.send(true).unwrap();
            },
            rx.clone(),
        )
    });
    let result = timeout(Duration::from_secs(3), run).await.unwrap().unwrap();
    assert_eq!(result.stop, "cancelled");
    assert_eq!(result.session.as_deref(), Some("login"));
    assert_eq!(result.reported.tokens, Some(42));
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
