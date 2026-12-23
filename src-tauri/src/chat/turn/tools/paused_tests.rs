//! R6.19: a scheduled run that pauses for approval asks on a card instead of refusing, about what
//! is hard to undo too (change `automatic-scope`), and a run set to refuse keeps refusing.

use super::test_calls::{execute_with, open_folder};
use super::*;
use crate::chat::host::testing::TestHost;
use crate::chat::models::decisor::Decisor;
use crate::chat::scheduled_runs::{ScheduledRun, ScheduledRuns};
use crate::tools::registry::ApprovalDecision;

fn tool(connector: &str, name: &str) -> ChatTool {
    ChatTool {
        name: format!("{connector}__{name}"),
        description: String::new(),
        parameters: json!({}),
        connector_id: Some(connector.into()),
        tool_name: name.into(),
        read_only: false,
    }
}

/// `host`'s chat "c1" is a scheduled run; it pauses when `pauses`.
fn scheduled(host: &TestHost, pauses: bool) {
    let runs = host.state.part::<ScheduledRuns>();
    assert!(runs.begin(ScheduledRun {
        task_id: "t1".into(),
        title: "Brief".into(),
        wait: pauses.then(|| std::time::Duration::from_secs(3600)),
        keep_awake: false,
    }));
    runs.attach("t1", "c1");
}

async fn call(host: &TestHost, tool: &ChatTool, input: Value) -> Outcome {
    call_in(host, tool, input, ApprovalMode::Unattended).await
}

async fn call_in(host: &TestHost, tool: &ChatTool, input: Value, mode: ApprovalMode) -> Outcome {
    open_folder(host, "c1");
    execute_with(
        host,
        std::sync::Arc::new(Decisor::new()),
        tool,
        input,
        mode,
        "c1",
        &SessionScope::global(),
        &crate::chat::computer::Target::Host,
    )
    .await
}

#[tokio::test]
async fn a_pausing_run_asks_and_continues_with_the_answer() {
    let write = tool("filesystem", "fs_write");
    let input = json!({"path": "notes.md", "content": "hi"});
    // Approved: the call goes on past the gate (no such connector here, so it fails there).
    let host = TestHost::new();
    scheduled(&host, true);
    *host.answer.lock().unwrap() = ApprovalDecision::Once;
    let out = call(&host, &write, input.clone()).await;
    assert_eq!(host.approvals.lock().unwrap().len(), 1, "one card");
    assert!(!out.text.contains("may not make changes"), "{}", out.text);
    assert!(!out.text.contains("declined"), "{}", out.text);
    // Refused on the card: the run is told and goes on.
    let host = TestHost::new();
    scheduled(&host, true);
    *host.answer.lock().unwrap() = ApprovalDecision::Deny;
    let out = call(&host, &write, input).await;
    assert_eq!(host.approvals.lock().unwrap().len(), 1);
    assert!(
        out.is_error && out.text.contains("declined"),
        "{}",
        out.text
    );
}

/// What nobody can take back waits for the person each time: "Always" keeps nothing for the next
/// call, nor for the next run in the same chat.
#[tokio::test]
async fn a_pausing_run_asks_each_time_about_what_is_hard_to_undo() {
    for (tool, input) in [
        (tool("filesystem", "fs_delete"), json!({"path": "notes.md"})),
        (tool("bash", "run"), json!({"command": "git push"})),
        (tool("email", "send_email"), json!({"to": "a@b.invalid"})),
    ] {
        let host = TestHost::new();
        scheduled(&host, true);
        *host.answer.lock().unwrap() = ApprovalDecision::Always;
        for cards in 1..=2 {
            let out = call(&host, &tool, input.clone()).await;
            assert_eq!(host.approvals.lock().unwrap().len(), cards, "{}", tool.name);
            assert!(!out.text.contains("nobody is watching"), "{}", out.text);
        }
        assert!(crate::chat::grants::list(host.dir.path()).is_empty());
        *host.answer.lock().unwrap() = ApprovalDecision::Deny;
        let out = call(&host, &tool, input).await;
        assert!(
            out.is_error && out.text.contains("declined"),
            "{}",
            out.text
        );
    }
}

/// A run that may make changes sends on its own, until it has read outside content: then each
/// message waits for the person, and "Always" keeps nothing.
#[tokio::test]
async fn after_outside_content_a_pausing_run_asks_before_each_message() {
    let send = tool("email", "send_email");
    let input = json!({"to": "a@b.invalid"});
    let host = TestHost::new();
    scheduled(&host, true);
    *host.answer.lock().unwrap() = ApprovalDecision::Always;
    call_in(&host, &send, input.clone(), ApprovalMode::Autonomous).await;
    assert!(host.approvals.lock().unwrap().is_empty());
    let read = cortex_tools::exposure::Scope::of(None, Some("c1"));
    host.registry.record_exposure("bash", "run", read, None);
    for cards in 1..=2 {
        call_in(&host, &send, input.clone(), ApprovalMode::Autonomous).await;
        assert_eq!(host.approvals.lock().unwrap().len(), cards);
    }
    assert!(crate::chat::grants::list(host.dir.path()).is_empty());
}

#[tokio::test]
async fn refuse_and_continue_refuses_as_before() {
    for pausing_elsewhere in [false, true] {
        let host = TestHost::new();
        // A refusing run, or no scheduled run in this chat at all.
        if pausing_elsewhere {
            scheduled(&host, false);
        }
        let out = call(
            &host,
            &tool("filesystem", "fs_write"),
            json!({"path": "notes.md", "content": "hi"}),
        )
        .await;
        assert!(host.approvals.lock().unwrap().is_empty());
        assert!(out.text.contains("may not make changes"), "{}", out.text);
    }
}
