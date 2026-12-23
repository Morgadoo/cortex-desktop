//! What an entry cannot be given as an argument: where a background request came from, which run
//! a tool call belongs to, and which chats are temporary.

use std::future::Future;
use std::path::{Path, PathBuf};

use super::{Entry, Kind, Outcome};

/// The chat, the turn and the purpose of the app's own requests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Origin {
    pub conversation: String,
    pub run: Option<String>,
    /// What the request is for: `title`, `follow_ups`, `rewrite`, …
    pub about: &'static str,
}

tokio::task_local! {
    static ORIGIN: Origin;
    static RUN: String;
}

/// Runs `work` as a request made for `conversation` (empty when for no chat) and its turn.
pub(crate) async fn from<F: Future>(
    about: &'static str,
    conversation: &str,
    run: Option<&str>,
    work: F,
) -> F::Output {
    let origin = Origin {
        conversation: conversation.to_string(),
        run: run.map(str::to_string),
        about,
    };
    ORIGIN.scope(origin, work).await
}

pub(super) fn origin() -> Option<Origin> {
    ORIGIN.try_with(Clone::clone).ok()
}

/// Runs a tool `call` as part of `run`'s trace.
pub(crate) async fn in_run<F: Future>(run: String, call: F) -> F::Output {
    RUN.scope(run, call).await
}

/// The run of the tool call in this task.
pub(crate) fn run() -> Option<String> {
    RUN.try_with(Clone::clone).ok()
}

/// `service` is about to be given search words: who, not the words, which the call's own entry
/// holds.
pub(crate) fn searching(config_dir: &Path, service: &str) {
    let conversation = origin().map(|o| o.conversation).unwrap_or_default();
    let tool = crate::chat::tool_names::WEB_SEARCH;
    super::record(
        config_dir,
        Entry {
            arguments: service.to_string(),
            run: run().filter(|r| !r.is_empty()),
            ..Entry::new(Kind::Egress, Outcome::Sent, &conversation, tool)
        },
    );
}

fn marker(config_dir: &Path, conversation: &str) -> PathBuf {
    let chat = crate::chat::store::owner_chat(conversation);
    super::dir(config_dir).join("temporary").join(chat)
}

/// Nothing said in `conversation` is written to the log from here on.
pub(crate) fn mark_temporary(config_dir: &Path, conversation: &str) {
    if !crate::chat::store::valid_id(conversation) {
        return;
    }
    let path = marker(config_dir, conversation);
    let made = path.parent().map_or(Ok(()), std::fs::create_dir_all);
    if let Err(e) = made.and_then(|()| std::fs::write(path, b"")) {
        log::warn!("could not mark a temporary chat: {e}");
    }
}

pub(super) fn is_temporary(config_dir: &Path, conversation: &str) -> bool {
    crate::chat::store::valid_id(conversation) && marker(config_dir, conversation).exists()
}
