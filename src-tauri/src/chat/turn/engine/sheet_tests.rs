//! Whole turns in which the assistant makes and changes sheets with formulas.

use std::sync::Arc;

use rig_core::test_utils::MockCompletionModel;
use serde_json::{json, Value};

use super::turn_tests::{calls, request, run, says};
use super::*;
use crate::chat::host::testing::TestHost;

/// The results of the turn's calls, in order.
fn results(host: &TestHost) -> Vec<Value> {
    host.events()
        .iter()
        .filter_map(|e| match e {
            ChatEvent::ToolEnd { output, .. } => serde_json::from_str(output).ok(),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn a_sheet_s_result_names_the_cells_that_give_an_error_and_nothing_else() {
    let host = Arc::new(TestHost::new());
    let sheet = |content: &str| json!({"kind":"sheet", "title":"Budget", "content":content});
    let model = MockCompletionModel::from_stream_turns(vec![
        calls(
            builtins::CANVAS,
            sheet("Item,Cost\nTiles,300\nTotal,=SOMA(B2:B2)"),
        ),
        calls(
            builtins::CANVAS,
            sheet("Item,Cost\nTiles,300\nTotal,=SUM(B2:B2)"),
        ),
        says("Made."),
    ]);
    host.model("mock/main", model.erase());
    run(&host, &request("Make a budget", ApprovalMode::Auto))
        .await
        .unwrap();
    let results = results(&host);
    assert_eq!(
        results[0]["errors"],
        json!(["B3 #NAME? (SOMA is not available)"])
    );
    let keys: Vec<&String> = results[1].as_object().unwrap().keys().collect();
    assert_eq!(keys, ["id", "kind", "title", "version"]);
}

#[tokio::test]
async fn a_changed_cell_is_checked_too() {
    let host = Arc::new(TestHost::new());
    let made = canvas::write_kind(
        host.dir.path(),
        "chat-1",
        None,
        Some("Budget"),
        "Item,Cost\nTiles,300\nTotal,=SUM(B2:B2)",
        "assistant",
        Some("sheet"),
    )
    .unwrap();
    let model = MockCompletionModel::from_stream_turns(vec![
        calls(
            builtins::CANVAS,
            json!({"id":made.id, "edits":[{"op":"set_cells","range":"B3","values":[["=B2/0"]]}]}),
        ),
        says("Changed."),
    ]);
    host.model("mock/main", model.erase());
    run(&host, &request("Change it", ApprovalMode::Auto))
        .await
        .unwrap();
    let results = results(&host);
    assert_eq!(results[0]["errors"], json!(["B3 #DIV/0!"]));
    assert_eq!(results[0]["edits"], 1);
}
