//! Which chats a sync leaves alone because a reply runs in them.

use std::collections::HashSet;

/// The chats that are answering, which sync leaves for the next time: a turn keeps the whole chat
/// and saves all of it, over whatever was put there meanwhile.
#[derive(Clone, Copy)]
pub(super) struct Answering<'a> {
    /// In this process; none in a test without one.
    pub(super) here: Option<&'a crate::chat::ChatState>,
    /// In others on the same data folder, as `cortex-desktop chat`, when the sync began.
    pub(super) elsewhere: &'a HashSet<String>,
}

impl Answering<'_> {
    /// Runs `change` unless `path` is a chat that is answering; `None` then.
    pub(super) fn unless<T>(&self, path: &str, change: impl FnOnce() -> T) -> Option<T> {
        let chat = path
            .strip_prefix("chat/conversations/")
            .and_then(|name| name.strip_suffix(".json"));
        match (chat, self.here) {
            (Some(chat), _) if self.elsewhere.contains(chat) => None,
            (Some(chat), Some(state)) => state.unless_running(chat, change),
            _ => Some(change()),
        }
    }
}
