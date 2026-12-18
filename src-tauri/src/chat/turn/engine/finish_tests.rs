//! Whole turns whose model stops without an answer (change `harness-uplift-1`): an empty reply
//! or an announced step is not the end of a coding session's turn, and a run nobody watches
//! checks its work once before it ends.

use std::sync::Arc;

use rig_core::test_utils::{MockCompletionModel, MockStreamEvent};
use serde_json::json;

use super::turn_tests::{calls, end, request, run, says};
use super::*;
use crate::chat::host::testing::TestHost;

const NOTE: &str = "Note from the app";

fn plan() -> Vec<MockStreamEvent> {
    calls(builtins::UPDATE_PLAN, json!({ "steps": ["Look", "Fix"] }))
}

/// A host whose model makes `turns`, and a request for a run nobody watches.
fn unwatched(
    turns: Vec<Vec<MockStreamEvent>>,
) -> (Arc<TestHost>, MockCompletionModel, TurnRequest) {
    let host = Arc::new(TestHost::new());
    let model = MockCompletionModel::from_stream_turns(turns);
    host.model("mock/main", model.clone().erase());
    let mut asked = request("Create kv.proto with a `value` field.", ApprovalMode::Auto);
    asked.unwatched = Some(Unwatched::Worktree);
    (host, model, asked)
}

fn history(model: &MockCompletionModel, request: usize) -> String {
    serde_json::to_string(&model.requests()[request].chat_history).unwrap()
}

fn texts(host: &TestHost) -> Vec<String> {
    store::load_conversation(host.dir.path(), "chat-1")
        .unwrap()
        .messages
        .iter()
        .map(context::message_text)
        .collect()
}

#[tokio::test]
async fn an_announced_step_is_asked_for_and_is_not_the_answer() {
    let (host, model, asked) = unwatched(vec![
        plan(),
        says("Now the crucial test:"),
        plan(),
        says("Done: kv.proto has the field."),
        says("Checked: it is all there."),
    ]);
    assert_eq!(run(&host, &asked).await, Ok(false));
    assert_eq!(model.requests().len(), 5);
    // The request after the announcement said so; the one after that did not, and nothing of
    // it was saved.
    assert!(history(&model, 2).contains("announced a step"));
    assert!(!history(&model, 3).contains(NOTE));
    let saved = texts(&host);
    assert!(saved.iter().all(|text| !text.contains(NOTE)), "{saved:?}");
    assert_eq!(saved.last().unwrap(), "Checked: it is all there.");
}

#[tokio::test]
async fn an_empty_reply_is_dropped_and_the_turn_goes_on() {
    let (host, model, asked) =
        unwatched(vec![plan(), vec![end()], says("Done."), says("Checked.")]);
    assert_eq!(run(&host, &asked).await, Ok(false));
    assert!(history(&model, 2).contains("Your last reply was empty"));
    let saved = store::load_conversation(host.dir.path(), "chat-1").unwrap();
    // prompt, call, result, "Done.", the check, "Checked.": no empty message between.
    assert_eq!(saved.messages.len(), 6, "{:?}", saved.messages);
    assert!(saved
        .messages
        .iter()
        .all(|m| !matches!(m, Message::Assistant(_)) || !format!("{m:?}").contains("\"\"")));
}

#[tokio::test]
async fn a_run_nobody_watches_checks_its_work_once() {
    let (host, model, asked) = unwatched(vec![plan(), says("Done."), says("Still done.")]);
    assert_eq!(run(&host, &asked).await, Ok(false));
    assert_eq!(model.requests().len(), 3, "one check, not one per reply");
    let saved = texts(&host);
    let check = &saved[saved.len() - 2];
    assert!(check.starts_with("[Automatic check"), "{check}");
    assert!(
        check.ends_with("The task:\nCreate kv.proto with a `value` field."),
        "{check}"
    );
    assert!(history(&model, 2).contains("exactly as the task writes it"));
    assert_eq!(saved.last().unwrap(), "Still done.");
}

#[tokio::test]
async fn a_model_that_keeps_announcing_ends_the_turn_all_the_same() {
    let mut turns = vec![plan()];
    turns.extend((0..6).map(|_| says("Let me look...")));
    let (host, model, mut asked) = unwatched(turns);
    asked.unwatched = None;
    asked.workdir = None;
    // In a chat the reply is the answer, whatever its last character.
    assert_eq!(run(&host, &asked).await, Ok(false));
    assert_eq!(model.requests().len(), 2);

    let mut turns = vec![plan()];
    turns.extend((0..6).map(|_| says("Let me look...")));
    let (host, model, asked) = unwatched(turns);
    assert_eq!(run(&host, &asked).await, Ok(false));
    // The call, three notes' worth of replies, and the fourth is let through.
    assert_eq!(
        model.requests().len(),
        1 + cortex_kernel::finish::MAX_NUDGES + 1
    );
}

/// A reply cut short after part of it streamed: where nobody watched it stream, the call is
/// made again and the whole reply is the answer; in a chat the person saw the part, so the
/// turn ends with the error as before.
#[tokio::test]
async fn a_reply_cut_short_is_asked_for_again_where_nobody_watched_it() {
    let cut = || vec![MockStreamEvent::text("Half of an ans")];
    let (host, model, asked) = unwatched(vec![cut(), says("The whole answer."), says("Checked.")]);
    assert_eq!(run(&host, &asked).await, Ok(false));
    assert_eq!(model.requests().len(), 3);
    let saved = texts(&host);
    assert!(
        saved.iter().all(|text| !text.contains("Half of")),
        "{saved:?}"
    );
    assert_eq!(saved.last().unwrap(), "Checked.");

    let (host, model, mut asked) = unwatched(vec![cut(), says("never asked for")]);
    asked.unwatched = None;
    assert!(run(&host, &asked).await.is_err());
    assert_eq!(model.requests().len(), 1);
}
