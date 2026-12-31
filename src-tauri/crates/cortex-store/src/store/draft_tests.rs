//! A reply the engine went on after is an earlier version of the answer that followed it.

use rig_core::completion::message::{AssistantMessage, ToolCall, ToolFunction, ToolName};

use super::*;

const FIRST: &str = "The page has a menu, a list of what the workshop does and a form to book a repair. I did not \
    try it on a telephone, so the menu may not fit there. The prices and the hours are examples: change them before \
    you show the page to anybody.";
const LAST: &str = "The page has a menu, a list of what the workshop does with its prices, and a form to book a \
    repair. The menu fits on a telephone. The prices and the hours are examples: change them first.";

/// A request, the reply the engine went on after, a trial, and `end`.
fn chat(end: &[Message]) -> Conversation {
    let mut c = Conversation::new("m".into(), None, None);
    let canvas = ToolFunction::new(ToolName::new("canvas").unwrap(), serde_json::json!({}));
    let said = vec![
        AssistantContent::text(FIRST),
        AssistantContent::ToolCall(ToolCall::from_wire("", canvas)),
    ];
    let first = Message::Assistant(AssistantMessage::new(said));
    c.messages = vec![Message::user("a page"), first];
    c.messages.extend_from_slice(end);
    c.drafts = vec![(1, ())];
    c
}

/// What the last turn shows of what was said: whether each part is a draft, and its text.
fn said(c: &Conversation) -> Vec<(bool, String)> {
    let parts = turns(c).pop().unwrap().parts.into_iter();
    let words = parts.filter_map(|part| match part {
        Part::Draft { text } => Some((true, text)),
        Part::Text { text } => Some((false, text)),
        _ => None,
    });
    words.collect()
}

#[test]
fn the_answer_takes_the_place_of_what_was_said_before_it() {
    let whole = chat(&[Message::assistant(LAST)]);
    assert_eq!(said(&whole), [(true, FIRST.into()), (false, LAST.into())]);

    let kept = [(false, FIRST.to_string())];
    assert_eq!(said(&chat(&[])), kept, "it is the only answer there is");
    let short = said(&chat(&[Message::assistant("It works.")]));
    assert_eq!(short[0], kept[0], "a last word explains nothing");
    let mut brief = whole.clone();
    brief.messages[1] = Message::assistant("Write what each day cost.");
    assert!(!said(&brief)[0].0, "a few words stay");

    let mut other = whole.clone();
    other.drafts.clear();
    assert!(said(&other).iter().all(|(draft, _)| !draft));
}

#[test]
fn an_answer_to_the_next_message_does_not_hide_this_one() {
    let c = chat(&[Message::user("thanks"), Message::assistant(LAST)]);
    let shown = turns(&c);
    assert!(shown[1].parts.contains(&Part::Text { text: FIRST.into() }));
}

#[test]
fn the_mark_follows_its_message_when_the_chat_is_edited_and_saved() {
    let mut c = chat(&[Message::assistant(LAST)]);
    let mut all = vec![Message::user("hello"), Message::assistant("Hello.")];
    all.append(&mut c.messages);
    c.messages = all;
    c.drafts = vec![(3, ())];
    let saved = serde_json::to_string(&c).unwrap();
    let mut c: Conversation = serde_json::from_str(&saved).unwrap();
    delete_exchange(&mut c, 0).unwrap();
    assert!(said(&c)[0].0);
    delete_exchange(&mut c, 0).unwrap();
    assert!(c.drafts.is_empty());
}
