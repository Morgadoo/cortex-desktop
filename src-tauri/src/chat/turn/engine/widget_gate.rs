//! The cap on widgets per answer, applied as each `show` call's outcome comes back.

use super::*;

/// Before the new assistant message is appended we can still tell whether a matching
/// record belongs to a removed call. Leave unrelated saved versions alone.
pub(super) fn prepare_calls(conversation: &mut store::Conversation, calls: &[ToolCall]) {
    use rig_core::completion::message::AssistantContent;
    if conversation.widgets.is_empty() {
        return;
    }
    let mut reused: std::collections::HashSet<_> = calls
        .iter()
        .filter(|call| call.function.name.as_str() == builtins::SHOW)
        .map(|call| call.id.to_string())
        .collect();
    if reused.is_empty() {
        return;
    }
    for message in &conversation.messages {
        let Message::Assistant(a) = message else {
            continue;
        };
        for item in a.content.iter() {
            let AssistantContent::ToolCall(call) = item else {
                continue;
            };
            if call.function.name.as_str() == builtins::SHOW {
                reused.remove(&call.id.to_string());
            }
        }
    }
    conversation
        .widgets
        .retain(|w| !reused.contains(&w.call_id));
}

/// A widget can accept edits as soon as the page gets this event. The batch saves it first.
pub(super) fn tool_end(
    id: &str,
    call: &ToolCall,
    outcome: &tools::Outcome,
    widget: Option<store::WidgetRecord>,
) -> ChatEvent {
    ChatEvent::ToolEnd {
        widget,
        conversation_id: id.into(),
        call_id: call.id.to_string(),
        output: outcome.text.clone(),
        is_error: outcome.is_error,
    }
}

/// A `show` call that drew a widget keeps its record (when it was shown); past the widgets one
/// answer may show, it is refused and the model answers in text.
pub(super) fn shown_widget(
    conversation: &mut store::Conversation,
    call: &ToolCall,
    outcome: tools::Outcome,
    cancelled: bool,
) -> (tools::Outcome, Option<store::WidgetRecord>) {
    if call.function.name.as_str() != builtins::SHOW || outcome.is_error {
        return (outcome, None);
    }
    if cancelled {
        return (cancelled_outcome(), None);
    }
    if crate::chat::widgets::answer_is_full(conversation) {
        return (
            tools::Outcome::err(format!(
                "At most {} widgets per answer; say the rest in text.",
                crate::chat::widgets::MAX_PER_ANSWER
            )),
            None,
        );
    }
    let record = crate::chat::widgets::record(conversation, &call.id.to_string());
    (outcome, Some(record.clone()))
}
