//! What "Continuar" changes beyond the chat: a routine run it finishes is no longer failed.

use super::*;

/// How many messages the chat holds as the person continues it.
pub(super) fn length(host: &dyn Host, id: &str) -> usize {
    host.config_dir()
        .ok()
        .and_then(|dir| store::load_conversation(&dir, id).ok())
        .map_or(0, |c| c.messages.len())
}

/// The continuation ended well, after the chat held `before` messages.
pub(super) fn ended(host: &dyn Host, id: &str, before: usize) {
    let Ok(dir) = host.config_dir() else {
        return;
    };
    let Ok(conversation) = store::load_conversation(&dir, id) else {
        return;
    };
    let added = conversation.messages.get(before..).unwrap_or_default();
    let added: Vec<Message> = added.iter().map(|m| Message::clone(m)).collect();
    crate::chat::automation::tasks::finish_later(&dir, id, &added);
}
