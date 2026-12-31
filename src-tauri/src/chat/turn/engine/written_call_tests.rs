//! Turns whose reply is a tool call written as text (change `harness-final-answer-and-trials`).

use std::sync::Arc;

use rig_core::test_utils::MockStreamEvent;
use serde_json::json;

use super::turn_tests::{calls, host_with, request, run, saved, says};
use super::*;
use crate::chat::host::testing::TestHost;

const CALL: &str = "I repeat the test with more room:[called tool canvas with {\"id\":\"a\"}]";
const GOOD: &str = "The page shows the hour in large figures. Open it with one click.";
const MISSING: &str = "The final summary is missing";

fn page() -> Vec<MockStreamEvent> {
    let page = json!({ "kind": "document", "title": "Opening hours", "content": "# Hours" });
    calls(builtins::CANVAS, page)
}

fn last(host: &TestHost) -> String {
    context::message_text(saved(host).messages.last().unwrap())
}

/// A turn of two steps, the second without tools, whose model goes on with `more`.
async fn at_the_last_step(
    more: Vec<Vec<MockStreamEvent>>,
) -> (Arc<TestHost>, rig_core::test_utils::MockCompletionModel) {
    let turns = [vec![page()], more].concat();
    let (host, model) = host_with(turns);
    let mut ask = request("Write our opening hours.", ApprovalMode::Auto);
    ask.max_steps = Some(2);
    run(&host, &ask).await.unwrap();
    (host, model)
}

#[tokio::test]
async fn a_written_call_at_the_end_is_asked_for_once_more() {
    let (host, model) = at_the_last_step(vec![says(CALL), says(GOOD)]).await;
    assert_eq!(last(&host), GOOD);
    let requests = model.requests();
    assert_eq!(requests.len(), 3);
    let again = serde_json::to_string(&requests[2].chat_history).unwrap();
    assert!(again.contains("a tool call written as text"), "{again}");
    assert!(requests[2].tools.is_empty());
    let kept = serde_json::to_string(&saved(&host).messages).unwrap();
    assert!(!kept.contains("called tool"), "{kept}");
}

#[tokio::test]
async fn a_second_one_leaves_a_sentence_that_says_what_was_saved() {
    let (host, model) = at_the_last_step(vec![says(CALL), says(CALL)]).await;
    assert_eq!(model.requests().len(), 3, "asked once");
    let text = last(&host);
    assert!(text.starts_with(MISSING), "{text}");
    assert!(text.contains("“Opening hours”"), "{text}");
}

#[tokio::test]
async fn while_tools_are_offered_the_turn_goes_on() {
    let written = "<tool_call>{\"name\":\"canvas\"}</tool_call>";
    let (host, model) = host_with(vec![says(written), page(), says(GOOD)]);
    let ask = request("Write our opening hours.", ApprovalMode::Auto);
    run(&host, &ask).await.unwrap();
    assert_eq!(last(&host), GOOD);
    assert!(!model.requests()[1].tools.is_empty());
    let kept = serde_json::to_string(&saved(&host).messages).unwrap();
    assert!(!kept.contains("tool_call>"), "{kept}");
}

#[tokio::test]
async fn an_answer_about_such_calls_stays() {
    let (host, model) = host_with(vec![says(CALL)]);
    let ask = request(
        "How does a model write a tool call as text?",
        ApprovalMode::Auto,
    );
    run(&host, &ask).await.unwrap();
    assert_eq!(last(&host), CALL);
    assert_eq!(model.requests().len(), 1);
}

#[tokio::test]
async fn a_turn_left_without_an_answer_is_not_verified() {
    let (host, _) = host_with(vec![says(CALL), says(CALL)]);
    let ask = request("Write our opening hours.", ApprovalMode::Auto);
    let cancel = host.state.begin(&ask.conversation_id).unwrap();
    let dyn_host: Arc<dyn Host> = host.clone();
    let end = assessed_turn(&dyn_host, &ask, cancel).await.unwrap();
    assert_eq!(
        end,
        Finish::Unverified(crate::chat::code::Unverified::PseudoCall)
    );
    assert!(last(&host).starts_with(MISSING));
}
