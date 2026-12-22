//! Turns that make an app (change `one-prompt-loop`): before the turn ends the app is opened out
//! of sight, and what it showed goes back to the model with a question about what is missing.

use std::sync::Arc;

use rig_core::test_utils::{MockCompletionModel, MockStreamEvent};
use serde_json::json;

use super::turn_tests::{calls, request, run, says};
use super::*;
use crate::chat::canvas::trial::Look;
use crate::chat::host::testing::TestHost;

const COMPARE: &str = "What would the person who asked miss first?";
const AGAIN: &str = "how the app opens after your changes";

/// A host where `looks` trials work, and whose model makes `turns`.
fn host(
    looks: Vec<Look>,
    turns: Vec<Vec<MockStreamEvent>>,
) -> (Arc<TestHost>, MockCompletionModel) {
    let host = Arc::new(TestHost::new());
    *host.looks.lock().unwrap() = looks;
    let model = MockCompletionModel::from_stream_turns(turns);
    host.model("mock/main", model.clone().erase());
    (host, model)
}

fn seen(model: &MockCompletionModel, request: usize) -> String {
    serde_json::to_string(&model.requests()[request].chat_history).unwrap()
}

fn clock() -> Vec<MockStreamEvent> {
    let page = json!({ "kind": "app", "title": "Clock", "content": "<html><b id=t>12</b></html>" });
    calls(builtins::CANVAS, page)
}

/// The id the engine gave the one app of the chat.
fn made(host: &TestHost) -> String {
    crate::chat::outputs::all(host.dir.path())[0].id.clone()
}

#[tokio::test]
async fn an_app_is_looked_at_and_held_against_the_request_before_the_turn_ends() {
    let broken = Look {
        reports: vec![json!({ "error": "tick is not defined", "line": 3 })],
        pictures: vec![vec![1, 2, 3]],
        ..Look::default()
    };
    let turns = vec![clock(), says("Here is it."), says("The clock is ready.")];
    let (host, model) = host(vec![broken], turns);
    let ask = request("Make me a clock.", ApprovalMode::Auto);
    assert_eq!(run(&host, &ask).await, Ok(false));
    assert_eq!(*host.tried.lock().unwrap(), vec![Vec::<Value>::new()]);
    assert_eq!(model.requests().len(), 3, "one more reply, once");
    let last = seen(&model, 2);
    assert!(last.contains("tick is not defined (line 3)"), "{last}");
    assert!(last.contains(COMPARE), "{last}");
    assert!(last.contains("AQID"), "the picture goes with the result");
    assert!(host.approvals.lock().unwrap().is_empty(), "nobody is asked");
}

#[tokio::test]
async fn an_app_that_changed_is_looked_at_again_a_few_times_at_most() {
    let looks = (0..6).map(|_| Look::default()).collect();
    let (host, _) = host(looks, Vec::new());
    let dir = host.config_dir().unwrap();
    let app = canvas::write_kind(
        &dir,
        "chat-1",
        None,
        Some("Clock"),
        "<b>0</b>",
        "assistant",
        Some("app"),
    )
    .unwrap();
    let mut turns = Vec::new();
    for n in 0..5 {
        let edit = json!({ "op": "replace", "find": format!("<b>{n}</b>"), "with": format!("<b>{}</b>", n + 1) });
        turns.push(calls(
            builtins::CANVAS,
            json!({ "id": app.id, "edits": [edit] }),
        ));
        turns.push(says("Changed."));
    }
    let model = MockCompletionModel::from_stream_turns(turns);
    host.model("mock/main", model.clone().erase());
    let ask = request("Make the number bigger.", ApprovalMode::Auto);
    assert_eq!(run(&host, &ask).await, Ok(false));
    assert_eq!(host.tried.lock().unwrap().len(), 3);
    let after_a_look = seen(&model, 2);
    assert!(after_a_look.contains(AGAIN), "{after_a_look}");
    assert!(
        !after_a_look.contains(COMPARE),
        "a small change is not held against a whole request"
    );
}

#[tokio::test]
async fn the_model_uses_the_app_with_its_own_steps() {
    let (host, model) = host(
        (0..2).map(|_| Look::default()).collect(),
        vec![clock(), says("Here is it."), says("Ready.")],
    );
    let ask = request("Make me a clock.", ApprovalMode::Auto);
    run(&host, &ask).await.unwrap();
    let id = made(&host);
    drop(model);
    // A later turn did not make this app: it cannot be tried there.
    let steps = json!({ "id": id, "try": [{ "click": "Start" }] });
    let model = MockCompletionModel::from_stream_turns(vec![
        calls(builtins::CANVAS, steps),
        says("It cannot be tried."),
    ]);
    host.model("mock/main", model.clone().erase());
    run(&host, &request("Try it.", ApprovalMode::Auto))
        .await
        .unwrap();
    assert!(seen(&model, 1).contains("Only an app made or changed in this turn"));
    assert_eq!(host.tried.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn nothing_is_looked_at_where_no_app_was_made_or_none_can_be_opened() {
    let note = json!({ "kind": "document", "title": "Notes", "content": "# Notes" });
    let turns = vec![calls(builtins::CANVAS, note), says("Written.")];
    let (written, model) = host(vec![Look::default()], turns);
    let ask = request("Write my notes.", ApprovalMode::Auto);
    run(&written, &ask).await.unwrap();
    assert_eq!(model.requests().len(), 2);
    assert!(written.tried.lock().unwrap().is_empty());

    let (elsewhere, model) = host(Vec::new(), vec![clock(), says("Here is it.")]);
    let ask = request("Make me a clock.", ApprovalMode::Auto);
    run(&elsewhere, &ask).await.unwrap();
    assert_eq!(
        model.requests().len(),
        2,
        "the turn ends as before where apps cannot be tried"
    );
}
