//! R6.19: a scheduled run that pauses for approval asks on a card instead of refusing, still
//! refuses what is hard to undo (R6.4), and a run set to refuse keeps refusing.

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
    open_folder(host, "c1");
    execute_with(
        host,
        std::sync::Arc::new(Decisor::new()),
        tool,
        input,
        ApprovalMode::Unattended,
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

#[tokio::test]
async fn a_pausing_run_still_refuses_what_is_hard_to_undo() {
    let host = TestHost::new();
    scheduled(&host, true);
    *host.answer.lock().unwrap() = ApprovalDecision::Once;
    let out = call(
        &host,
        &tool("filesystem", "fs_delete"),
        json!({"path": "notes.md"}),
    )
    .await;
    assert!(host.approvals.lock().unwrap().is_empty(), "no card");
    assert!(
        out.is_error && out.text.contains("nobody is watching"),
        "{}",
        out.text
    );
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
