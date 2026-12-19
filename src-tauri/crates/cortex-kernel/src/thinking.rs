//! How much of its earlier thinking a request carries (change `harness-uplift-1`).
//!
//! A model that shows its thinking gets it back on later steps, so it knows why it did what it
//! did. With a model whose thinking has no ceiling that became most of every request: in the
//! benchmark runs one reply thought for 87,000 tokens and each of the seventy requests after
//! it carried them again, and on a sample of thirty tasks about two thirds of all input
//! tokens were thinking from steps long past. It costs money, time (a run has a limit) and
//! the model's attention.
//!
//! What a step concluded is in the end of its thinking, and in the text and the call that
//! followed. So the newest assistant message goes with its thinking whole, and a longer one
//! before it goes with its end only ([`shorten_earlier`]). Thinking a provider signed or
//! encrypted is never touched: it is valid only as it was sent.

use rig_core::completion::message::{AssistantContent, Message};

/// Thinking up to this many characters is carried whole.
pub const WHOLE_CHARS: usize = 2_400;
/// What stays of longer thinking: its end.
pub const KEPT_CHARS: usize = 1_200;

/// Cuts the thinking of every assistant message but the last to its end, where it is long and
/// plain text. A message's thinking is whole in the request right after it and cut from then
/// on, so what a provider cached of the conversation before it stays valid.
pub fn shorten_earlier(messages: &mut [Message]) {
    let Some(last) = messages
        .iter()
        .rposition(|message| matches!(message, Message::Assistant(_)))
    else {
        return;
    };
    for message in &mut messages[..last] {
        let Message::Assistant(reply) = message else {
            continue;
        };
        for block in reply.content.iter_mut() {
            let AssistantContent::Reasoning(thinking) = block else {
                continue;
            };
            let opaque = thinking.redacted
                || thinking
                    .native
                    .as_ref()
                    .is_some_and(|native| native.blob_slot.is_some());
            let total = thinking.text.chars().count();
            if opaque || total <= WHOLE_CHARS {
                continue;
            }
            let end: String = thinking.text.chars().skip(total - KEPT_CHARS).collect();
            thinking.text = format!(
                "[… the first {} characters of this earlier thinking are not shown …]\n{end}",
                total - KEPT_CHARS
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rig_core::completion::message::{AssistantMessage, Reasoning, Text};

    fn thought(text: &str) -> Message {
        Message::Assistant(AssistantMessage::new(vec![
            AssistantContent::Reasoning(Reasoning::new(text)),
            AssistantContent::Text(Text::from("Running the tests.")),
        ]))
    }

    fn thinking_of(message: &Message) -> String {
        let Message::Assistant(reply) = message else {
            panic!("an assistant message");
        };
        reply
            .content
            .iter()
            .find_map(|block| match block {
                AssistantContent::Reasoning(thinking) => Some(thinking.text.clone()),
                _ => None,
            })
            .unwrap()
    }

    #[test]
    fn long_earlier_thinking_keeps_its_end_and_the_newest_stays_whole() {
        let long = format!("{}the parser drops the last byte", "x".repeat(50_000));
        let mut messages = vec![
            Message::user("Fix the parser."),
            thought(&long),
            Message::user("ok"),
            thought("short"),
            Message::user("ok"),
            thought(&long),
        ];
        shorten_earlier(&mut messages);
        let first = thinking_of(&messages[1]);
        assert!(first.chars().count() < KEPT_CHARS + 100, "{}", first.len());
        assert!(first.ends_with("the parser drops the last byte"));
        assert!(first.starts_with("[… the first 48830 characters"));
        assert_eq!(thinking_of(&messages[3]), "short");
        assert_eq!(thinking_of(&messages[5]), long, "the newest goes whole");
    }

    #[test]
    fn the_cut_is_the_same_on_every_later_request() {
        let long = "y".repeat(10_000);
        let mut two = vec![thought(&long), Message::user("ok"), thought("a")];
        let mut three = vec![
            thought(&long),
            Message::user("ok"),
            thought("a"),
            Message::user("ok"),
            thought("b"),
        ];
        shorten_earlier(&mut two);
        shorten_earlier(&mut three);
        assert_eq!(thinking_of(&two[0]), thinking_of(&three[0]));
    }

    #[test]
    fn thinking_a_provider_withheld_is_left_alone() {
        let mut hidden = Reasoning::new("z".repeat(10_000));
        hidden.redacted = true;
        let mut messages = vec![
            Message::Assistant(AssistantMessage::new(vec![AssistantContent::Reasoning(
                hidden.clone(),
            )])),
            Message::user("ok"),
            thought("a"),
        ];
        shorten_earlier(&mut messages);
        assert_eq!(thinking_of(&messages[0]), hidden.text);
    }
}
