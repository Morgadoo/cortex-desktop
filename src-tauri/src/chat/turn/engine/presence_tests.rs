//! Runs nobody watches (change `automatic-scope`, D6): what would ask is refused and nothing
//! reaches its destination, a routine's result says what it did not do, and a worker has the
//! presence of the run it works for.

use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::Arc;

use rig_core::test_utils::{MockCompletionModel, MockStreamEvent};
use serde_json::json;

use super::classification_tests::HERE;
use super::policy_tests::repository;
use super::turn_tests::{calls, request, run, says, tool_ends};
use super::*;
use crate::chat::host::testing::TestHost;
use crate::chat::scheduled_runs::{ScheduledRun, ScheduledRuns, StepLeftOut};
use crate::chat::tasks::{problem_of, with_left_out, RunProblem};
use crate::tools::connectors::bash::BashConnector;
use crate::tools::registry::testing::FakeConnector;
use crate::tools::registry::ApprovalDecision;

/// A chat whose model takes `steps`, one after the other.
fn chat(steps: Vec<Vec<MockStreamEvent>>) -> (Arc<TestHost>, MockCompletionModel) {
    let host = Arc::new(TestHost::new());
    let model = MockCompletionModel::from_stream_turns(steps);
    host.model("mock/main", model.clone().erase());
    host.model(HERE, model.clone().erase());
    (host, model)
}

/// "chat-1" is a run of the routine "t1", which waits for the person when `pauses`.
fn routine(host: &TestHost, pauses: bool) -> Arc<ScheduledRuns> {
    let runs = host.state.part::<ScheduledRuns>();
    assert!(runs.begin(ScheduledRun {
        task_id: "t1".into(),
        title: "Release".into(),
        wait: pauses.then(|| std::time::Duration::from_secs(3600)),
        keep_awake: false,
    }));
    runs.attach("t1", "chat-1");
    runs
}

fn git(repo: &Path, args: &[&str]) -> String {
    let done = cortex_machines::task_shell::host_git_at(repo)
        .args(args)
        .output()
        .unwrap();
    assert!(done.status.success(), "git {args:?}: {done:?}");
    String::from_utf8(done.stdout).unwrap()
}

/// A repository with somewhere to push to, whose commands nothing isolates; `None` without git.
fn published(host: &TestHost, base: &Path) -> Option<(PathBuf, PathBuf)> {
    let repo = repository(host, base)?;
    let remote = base.join("remote.git");
    git(&repo, &["init", "-q", "--bare", remote.to_str().unwrap()]);
    git(
        &repo,
        &["remote", "add", "origin", remote.to_str().unwrap()],
    );
    git(&repo, &["config", "user.name", "t"]);
    git(&repo, &["config", "user.email", "t@t"]);
    let mut without = sandbox::unsandboxed_for_test().lock().unwrap();
    without.push(host.dir.path().to_path_buf());
    host.registry
        .register(BashConnector::for_tests(host.dir.path(), base));
    Some((repo, remote))
}

/// "Allow changes" edits, commits in a chat that may work on this computer, and does not push: the
/// run's result says so by itself, even when the model answers that it published.
#[tokio::test]
async fn a_routine_commits_and_leaves_the_push_to_the_person() {
    let command = |c: &str| calls("bash__run", json!({ "command": c }));
    let (host, _) = chat(vec![
        command("echo b >> a.txt && git commit -qam second"),
        command("git push origin HEAD"),
        command("echo c > ready.txt"),
        calls(builtins::LIST_TODOS, json!({})),
        says("Published."),
        says("Nothing more."),
    ]);
    let base = tempfile::tempdir().unwrap();
    let Some((repo, remote)) = published(&host, base.path()) else {
        return;
    };
    let runs = routine(&host, false);
    super::unattended_tests::save_routine(&host, true);
    let key = crate::chat::grants::WITHOUT_ISOLATION;
    crate::chat::grants::grant(host.dir.path(), "chat-1", key, None);
    let mut asked = request("Release it", ApprovalMode::Autonomous);
    asked.workdir = Some(repo.to_string_lossy().into_owned());
    run(&host, &asked).await.unwrap();

    let ends = tool_ends(&host);
    let failed: Vec<bool> = ends.iter().map(|(_, failed)| *failed).collect();
    assert_eq!(failed, [false, true, true, false], "{ends:?}");
    assert!(ends[1].0.contains("publishes"), "{ends:?}");
    // Nothing isolates these commands, and the first one's output is content from outside.
    assert!(ends[2].0.contains("read content from outside"), "{ends:?}");
    for (told, _) in &ends[1..3] {
        assert!(told.contains("nobody is watching"), "{ends:?}");
    }
    assert!(host.approvals.lock().unwrap().is_empty(), "no card");
    assert_eq!(git(&repo, &["rev-list", "--count", "HEAD"]).trim(), "2");
    let remote = format!("--git-dir={}", remote.display());
    assert_eq!(git(&repo, &[&remote, "for-each-ref"]), "");

    let left_out = runs.left_out("t1");
    assert_eq!(left_out, [StepLeftOut::Publish, StepLeftOut::AfterReading]);
    let chat = store::load_conversation(host.dir.path(), "chat-1").unwrap();
    let steps = problem_of(&chat.messages, true, false);
    assert!(steps.is_some());
    // The same where a later step worked, so that the steps alone would call it a clean run.
    for problem in [steps, None] {
        assert_eq!(
            with_left_out(problem, &left_out, &chat.messages),
            Some(RunProblem::LeftOut {
                step: StepLeftOut::Publish,
                failed: true
            })
        );
    }
}

/// In a Code folder "Allow changes" edits files, but a command on this computer waits for the
/// person's yes in that chat, and the run says what was left out.
#[tokio::test]
async fn a_routine_needs_a_yes_before_a_command_on_this_computer() {
    let edit = json!({ "path": "b.txt", "content": "b" });
    let (host, _) = chat(vec![
        calls("filesystem__fs_write", edit),
        calls("bash__run", json!({ "command": "touch ran.txt" })),
        says("Done."),
        says("Nothing more."),
    ]);
    let base = tempfile::tempdir().unwrap();
    let Some((repo, _)) = published(&host, base.path()) else {
        return;
    };
    let files = FakeConnector::new("filesystem").listing(&["fs_write"]);
    host.registry.register(files);
    host.registry.set_connector_enabled("filesystem", true);
    let runs = routine(&host, false);
    super::unattended_tests::save_routine(&host, true);
    let mut asked = request("Tidy up", ApprovalMode::Autonomous);
    asked.workdir = Some(repo.to_string_lossy().into_owned());
    run(&host, &asked).await.unwrap();
    let ends = tool_ends(&host);
    assert!(!ends[0].1 && ends[1].1, "{ends:?}");
    assert!(ends[1].0.contains("runs on your computer"), "{ends:?}");
    assert!(ends[1].0.contains("nobody is watching"), "{ends:?}");
    assert!(host.approvals.lock().unwrap().is_empty(), "no card");
    assert!(!repo.join("ran.txt").exists());
    assert_eq!(runs.left_out("t1"), [StepLeftOut::Isolation]);
}

/// Without "Allow changes" the model is told what the person can change, and so is the person.
#[tokio::test]
async fn a_routine_without_changes_says_what_would_let_it() {
    let (host, _) = chat(vec![
        calls(builtins::DELETE_TODO, json!({ "id": "x" })),
        calls(
            "filesystem__fs_write",
            json!({ "path": "a.txt", "content": "x" }),
        ),
        says("Done."),
    ]);
    let files = FakeConnector::new("filesystem").listing(&["fs_write"]);
    let reached = files.state();
    host.registry.register(files);
    let runs = routine(&host, false);
    let base = tempfile::tempdir().unwrap();
    let Some(repo) = repository(&host, base.path()) else {
        return;
    };
    let mut asked = request("Tidy up", ApprovalMode::Unattended);
    asked.workdir = Some(repo.to_string_lossy().into_owned());
    run(&host, &asked).await.unwrap();
    let ends = tool_ends(&host);
    assert!(ends[0].0.contains("nobody is watching"), "{ends:?}");
    assert!(ends[1].0.contains("the user can allow changes"), "{ends:?}");
    assert!(reached.invoked().is_empty());
    assert_eq!(
        runs.left_out("t1"),
        [StepLeftOut::Delete, StepLeftOut::Changes]
    );
}

/// A worker's call that asks waits for the routine's card when the routine pauses, and is
/// otherwise refused and said in the routine's result.
#[tokio::test]
async fn a_worker_waits_for_the_card_of_the_routine_it_works_for() {
    let brief = json!({ "tasks": [{ "title": "File it", "instructions": "File the issue" }] });
    let form = json!({ "url": "https://example.invalid", "method": "POST" });
    for pauses in [true, false] {
        let (host, model) = chat(vec![
            calls(builtins::DELEGATE, brief.clone()),
            calls("browser__fetch", form.clone()),
            says("I tried to file the issue and this is all there is to report about it."),
            says("Done."),
        ]);
        let browser = FakeConnector::new("browser").listing(&["fetch"]);
        let filed = browser.state();
        host.registry.register(browser);
        let runs = routine(&host, pauses);
        *host.answer.lock().unwrap() = ApprovalDecision::Once;
        let asked = request("File what broke", ApprovalMode::Unattended);
        run(&host, &asked).await.unwrap();
        let told = serde_json::to_string(&model.requests()[2].chat_history).unwrap();
        assert_eq!(filed.invoked().len(), usize::from(pauses), "{told}");
        let cards = host.approvals.lock().unwrap().clone();
        if pauses {
            assert_eq!(cards, ["browser__fetch"]);
            assert!(runs.left_out("t1").is_empty());
        } else {
            assert!(cards.is_empty(), "{cards:?}");
            assert!(told.contains("the user can allow it where"), "{told}");
            assert_eq!(runs.left_out("t1"), [StepLeftOut::SendNotAllowed]);
        }
    }
}

/// `-p --code` on this computer without `--ask`: Automatic, and nobody to answer. Without a
/// sandbox its commands are refused with that reason, never as if the person had declined.
#[tokio::test]
async fn code_from_the_command_line_is_told_that_nobody_can_answer() {
    let mut steps = vec![
        calls("bash__run", json!({ "command": "echo b > b.txt" })),
        calls("bash__run", json!({ "command": "ls" })),
    ];
    // Such a run is asked to check its work, and waits long for a model with no answer.
    let summary = "The command was refused, so `b.txt` was not written.\nNothing else is left.";
    steps.extend((0..8).map(|_| says(summary)));
    let (host, _) = chat(steps);
    host.nobody.store(true, Ordering::SeqCst);
    let base = tempfile::tempdir().unwrap();
    let Some((repo, _)) = published(&host, base.path()) else {
        return;
    };
    let mut asked = request("Work here", ApprovalMode::Auto);
    asked.workdir = Some(repo.to_string_lossy().into_owned());
    asked.unwatched = Some(Unwatched::Worktree);
    run(&host, &asked).await.unwrap();
    let ends = tool_ends(&host);
    let (told, failed) = &ends[0];
    assert!(
        *failed && told.contains("runs on your computer") && told.contains("nobody is watching"),
        "{told}"
    );
    assert!(!ends[1].1, "a command that only reads: {ends:?}");
    assert!(host.approvals.lock().unwrap().is_empty());
    assert!(!repo.join("b.txt").exists());
}

/// Only the command line says that a run is inside a disposable container: a request from the
/// window that claims it is a request like any other.
#[test]
fn a_request_from_the_window_cannot_say_nobody_watches() {
    let request: TurnRequest = serde_json::from_value(json!({
        "conversationId": "chat-1",
        "text": "Go on",
        "model": "mock/main",
        "approval": "auto",
        "unwatched": "container",
        "unattendedContainer": true,
        "approveAll": true,
    }))
    .unwrap();
    assert_eq!(request.unwatched, None);
}

/// What the rules let run still stops at the checks that stand on their own: nothing leaves
/// after confidential content was read, and nothing leaves without its sealed receipt.
#[tokio::test]
async fn an_allowed_call_is_still_refused_by_the_other_checks() {
    let send = || calls("email__send_email", json!({ "body": "hello" }));
    let (host, _) = chat(vec![
        send(),
        calls(builtins::READ_CHAT, json!({ "id": "other" })),
        send(),
        says("Done."),
    ]);
    let mail = FakeConnector::new("email").listing(&["send_email"]);
    let sent = mail.state();
    host.registry.register(mail);
    let dir = host.dir.path();
    let mut other = Conversation::new("other".into(), None, Some("mock/main".into()));
    other.messages = vec![Message::user("Question"), Message::assistant("Private")];
    other.confidential = true;
    store::save_conversation(dir, &other).unwrap();
    let runs = host.state.part::<ScheduledRuns>();
    runs.begin_message(
        "chat-1",
        crate::chat::scheduled_runs::Message {
            act_outside: true,
            ..Default::default()
        },
    );
    let mut asked = request("Send the news", ApprovalMode::Autonomous);
    asked.model = HERE.into();
    run(&host, &asked).await.unwrap();
    let ends = tool_ends(&host);
    assert!(!ends[0].1 && !ends[1].1 && ends[2].1, "{ends:?}");
    assert!(
        ends[2].0.contains(crate::chat::artifact_gate::KEPT_IN),
        "{ends:?}"
    );
    assert_eq!(sent.invoked().len(), 1);

    let (host, _) = chat(vec![
        calls(
            builtins::VIDEO_EVIDENCE,
            json!({ "url": "https://video.example.invalid/one" }),
        ),
        says("Done."),
    ]);
    let site = crate::chat::grants::site("video.example.invalid");
    crate::chat::grants::grant(host.dir.path(), "chat-1", &site, None);
    let mut asked = request("Watch this video", ApprovalMode::Auto);
    asked.only_tools = Some(vec![builtins::VIDEO_EVIDENCE.into()]);
    run(&host, &asked).await.unwrap();
    let (told, failed) = tool_ends(&host).remove(0);
    assert!(failed && told.contains("Nothing was sent"), "{told}");
    assert!(host.approvals.lock().unwrap().is_empty(), "allowed before");
}
