//! What "Continuar" changes beyond the chat: a routine run it finishes is no longer failed.

use super::*;

/// How many messages the chat holds as the person continues it.
pub(super) fn length(host: &dyn Host, id: &str) -> usize {
    host.config_dir()
        .ok()
        .and_then(|dir| store::load_conversation(&dir, id).ok())
        .map_or(0, |c| c.messages.len())
}

/// A turn ended well; `before` is how many messages the chat held, when it was a continuation.
pub(super) fn ended(host: &dyn Host, id: &str, before: Option<usize>) {
    let (Some(before), Ok(dir)) = (before, host.config_dir()) else {
        return;
    };
    let Ok(conversation) = store::load_conversation(&dir, id) else {
        return;
    };
    let added = conversation.messages.get(before..).unwrap_or_default();
    let added: Vec<Message> = added.iter().map(Message::clone).collect();
    crate::chat::automation::tasks::finish_later(&dir, id, &added);
}
