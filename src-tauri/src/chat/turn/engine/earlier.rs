//! Which messages of a chat the person wrote.

use super::*;
use crate::chat::artifact_gate::{reader_of, Reader};

/// How a message begins that was sent while a turn ran.
pub(super) const GUIDANCE: &str = "(Sent while you were working) ";

/// Whether the message that `request` puts in the chat is the person's own. An edited one is what it
/// was before, and a text that a hook of the person's changed is the hook's.
pub(super) fn is_own(chat: &Conversation, request: &TurnRequest, text: &str) -> bool {
    let own = match request.edit_index {
        Some(index) => chat.own_words.iter().any(|(i, _)| *i == index),
        None => request.own && !request.resume && !request.text.trim().is_empty(),
    };
    own && text == request.text.trim()
}

/// Marks the chat's last message as the person's, and whether it is for a model on this computer.
pub(super) fn mark_own(config_dir: &std::path::Path, chat: &mut Conversation) {
    chat.own_words.push((chat.messages.len() - 1, false));
    written_now(config_dir, chat, chat.messages.len() - 1);
}

/// The text of message `at` was written now: in a chat with a model on this computer, it is for that.
pub(in crate::chat) fn written_now(dir: &std::path::Path, chat: &mut Conversation, at: usize) {
    let here = reader_of(dir, chat.model.as_deref().unwrap_or_default()) == Reader::Here;
    let mark = chat.own_words.iter_mut().find(|(i, _)| *i == at);
    if let Some((_, for_here)) = mark {
        *for_here |= here;
    }
}
