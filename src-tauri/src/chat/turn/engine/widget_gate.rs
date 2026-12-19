//! The cap on widgets per answer, applied as each `show` call's outcome comes back.

use super::*;

/// A `show` call that drew a widget keeps its record (when it was shown); past the widgets one
/// answer may show, it is refused and the model answers in text.
pub(super) fn shown_widget(
    conversation: &mut store::Conversation,
    call: &ToolCall,
    outcome: tools::Outcome,
) -> tools::Outcome {
    if call.function.name.as_str() != builtins::SHOW || outcome.is_error {
        return outcome;
    }
    if crate::chat::widgets::answer_is_full(conversation) {
        return tools::Outcome::err(format!(
            "At most {} widgets per answer; say the rest in text.",
            crate::chat::widgets::MAX_PER_ANSWER
        ));
    }
    crate::chat::widgets::record(conversation, &call.id.to_string());
    outcome
}
