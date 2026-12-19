//! A whole turn whose model repeats the same failing call (change `dogfood-fixes-1`): it is told
//! at the third failure, and the turn ends at the fifth with an answer that says so.

use std::sync::Arc;

use rig_core::test_utils::MockCompletionModel;
use serde_json::json;

use super::turn_tests::{calls, request, run, says};
use super::*;
use crate::chat::host::testing::TestHost;

#[tokio::test]
async fn five_successful_calls_warn_and_nudge_without_stopping() {
    let host = Arc::new(TestHost::new());
    let mut turns: Vec<_> = (0..5)
        .map(|_| calls(builtins::UPDATE_PLAN, json!({"steps": ["Read"]})))
        .collect();
    turns.push(says("Finished."));
    let model = MockCompletionModel::from_stream_turns(turns);
    host.model("mock/main", model.clone().erase());
    run(&host, &request("Work", ApprovalMode::Auto))
        .await
        .unwrap();
    let saved = store::load_conversation(host.dir.path(), "chat-1").unwrap();
    assert_eq!(model.requests().len(), 6);
    assert!(format!("{:?}", model.requests()[5].chat_history).contains("same arguments 5 times"));
    assert_eq!(
        saved
            .notices
            .iter()
            .filter(|(_, s)| s.contains("five times"))
            .count(),
        1
    );
    assert!(saved.limit_stop.is_none());
}

#[tokio::test]
async fn the_same_failing_call_is_nudged_then_stopped() {
    let host = Arc::new(TestHost::new());
    let doc = canvas::write(
        host.dir.path(),
        "chat-1",
        None,
        None,
        "# Trip\nMonday.",
        "assistant",
    )
    .unwrap();
    let edit = json!({ "id": doc.id, "edits": [{ "op": "replace", "find": "Sunday", "with": "Tuesday" }] });
    let mut turns: Vec<_> = (0..8)
        .map(|_| calls(builtins::CANVAS, edit.clone()))
        .collect();
    turns.push(says("never reached"));
    host.model(
        "mock/main",
        MockCompletionModel::from_stream_turns(turns).erase(),
    );

    assert_eq!(
        run(&host, &request("Make it Tuesday", ApprovalMode::Ask)).await,
        Ok(false)
    );
    let ends: Vec<String> = host
        .events()
        .into_iter()
        .filter_map(|e| match e {
            ChatEvent::ToolEnd { output, .. } => Some(output),
            _ => None,
        })
        .collect();
    assert_eq!(ends.len(), 5, "stopped at the fifth: {ends:?}");
    let saved = store::load_conversation(host.dir.path(), "chat-1").unwrap();
    // The model read the nudge with the third result.
    let results: Vec<String> = saved
        .messages
        .iter()
        .filter_map(|m| match m {
            Message::User { content } => content.iter().find_map(|c| match c {
                rig_core::completion::message::UserContent::ToolResult(r) => {
                    Some(format!("{:?}", r.content))
                }
                _ => None,
            }),
            _ => None,
        })
        .collect();
    assert!(!results[1].contains("Note from the app"), "{results:?}");
    assert!(results[2].contains("Note from the app"), "{results:?}");
    // The turn ends with an answer that says why, not on a bare tool result.
    let last = saved.messages.last().unwrap();
    assert!(matches!(last, Message::Assistant(_)), "{last:?}");
    assert!(
        serde_json::to_string(last).unwrap().contains("I stopped"),
        "{last:?}"
    );
}
