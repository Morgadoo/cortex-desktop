//! What the model had thought when its reply was cut: it stays in the chat to be read, and no
//! request carries it.

use rig_core::test_utils::{MockError, MockStreamEvent};

use super::turn_tests::{end, host_with, request, run, saved, says};
use super::*;

fn thinks(text: &str) -> MockStreamEvent {
    MockStreamEvent::ReasoningDelta {
        id: "r".into(),
        reasoning: text.into(),
    }
}

/// The parts of the reply to the last message, by kind.
fn shown(chat: &Conversation) -> Vec<store::Part> {
    let last = store::turns(chat).pop().expect("a turn");
    assert_eq!(last.role, "assistant");
    last.parts
}

#[tokio::test]
async fn stop_keeps_what_the_model_had_thought() {
    // Stop is pressed at the first thought; the rest of the reply never ends by itself.
    let mut first = vec![thinks("First, the garden. ")];
    first.extend((0..400).map(|_| thinks("Then the house. ")));
    first.push(end());
    let (mut host, model) = host_with(vec![first, says("Water it twice.")]);
    Arc::get_mut(&mut host).unwrap().on_emit = Some(|host, event| {
        if matches!(event, ChatEvent::Reasoning { .. }) {
            host.state.cancel("chat-1");
        }
    });
    let ask = |text: &str| request(text, ApprovalMode::Ask);
    assert_eq!(run(&host, &ask("Plan the week")).await, Ok(true));
    let chat = saved(&host);
    assert_eq!(chat.messages.len(), 1, "the thought is no message");
    let parts = shown(&chat);
    let [store::Part::Reasoning { text, ms: Some(_) }] = &parts[..] else {
        panic!("{parts:?}");
    };
    assert!(text.starts_with("First, the garden."));

    // The next message is answered without it, and it is still there above that message.
    assert_eq!(run(&host, &ask("Only the plants")).await, Ok(false));
    let sent = serde_json::to_string(&model.requests()[1].chat_history).unwrap();
    assert!(!sent.contains("the garden"), "{sent}");
    let roles: Vec<&str> = store::turns(&saved(&host)).iter().map(|t| t.role).collect();
    assert_eq!(roles, ["user", "assistant", "user", "assistant"]);
}

#[tokio::test(start_paused = true)]
async fn a_reply_that_breaks_off_keeps_its_thought_before_its_words() {
    let broken = vec![
        thinks("First, the garden."),
        MockStreamEvent::text("Monday: "),
        MockStreamEvent::Error(MockError::provider("the connection closed")),
    ];
    let (host, _) = host_with(vec![broken]);
    let asked = request("Plan the week", ApprovalMode::Ask);
    assert!(run(&host, &asked).await.is_err());
    let mut chat = saved(&host);
    let is = |parts: &[store::Part]| matches!(parts, [store::Part::Reasoning { .. }, store::Part::Text { text }] if text == "Monday: ");
    assert!(is(&shown(&chat)), "{:?}", shown(&chat));
    // Written again from the message: the old thought goes with the old words.
    assert!(rewind_to_last_prompt(&mut chat));
    assert_eq!(store::turns(&chat).len(), 1);
}
