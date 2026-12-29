//! What a request carries: the messages sent again with each step and the instructions around
//! them. A turn and the reading ahead of one ([`super::super::read_ahead`]) build them here, so
//! that the server finds the same beginning in both.

use super::*;

/// The conversation as a request sends it: what the summary covers is left out, older tool
/// results are cut once the window needs it, and the artifacts it mentions are filled in, for
/// this request only, through the gate. `programs`: this turn's find the attached files.
pub(in crate::chat::turn::engine) fn carried(
    conversation: &mut Conversation,
    request: &TurnRequest,
    window: u64,
    config_dir: &std::path::Path,
    gate: &Gate,
    notes: &[context::PlacedNote],
    programs: bool,
) -> Vec<Message> {
    // Older tool results are cut only when the request outgrows its share of the window,
    // and then a batch at once, so the history the provider caches stays the same between.
    let summary = conversation.summary.as_ref();
    conversation.cleared_upto = cortex_kernel::clearing::clear_point(
        &conversation.messages,
        summary,
        conversation.cleared_upto,
        window,
    );
    let plain = !request.is_without(WITHOUT_PLAIN_VIEW);
    let (messages, cleared) = (&conversation.messages, conversation.cleared_upto);
    let carried = context::request_messages_noted(messages, summary, cleared, plain, notes);
    let files = programs.then(|| attached::listed(messages));
    super::super::mentions::expand(carried, config_dir, gate, files.as_deref())
}

/// The instructions, with the summary of what the request leaves out.
pub(in crate::chat::turn::engine) fn with_summary(
    system: &str,
    conversation: &Conversation,
) -> String {
    match &conversation.summary {
        Some(summary) => format!(
            "{system}\n\nSummary of the earlier part of this conversation (those messages are no longer shown):\n{}",
            summary.text
        ),
        None => system.to_string(),
    }
}

/// An agent's reminder rides on the newest message the user typed, every request; it is not
/// saved with the conversation.
pub(in crate::chat::turn::engine) fn remind(prompt: &mut Message, agent: Option<&agents::Agent>) {
    let reminder = agent.map(|a| a.reminder.trim()).filter(|r| !r.is_empty());
    let (Some(reminder), Message::User { content }) = (reminder, prompt) else {
        return;
    };
    let typed = content.iter_mut().find_map(|c| match c {
        rig_core::completion::message::UserContent::Text(t) => {
            (!t.text.starts_with(cortex_kernel::finish::NOTE)).then_some(t)
        }
        _ => None,
    });
    if let Some(t) = typed {
        t.text = format!("{}\n\n(Reminder: {reminder})", t.text);
    }
}
