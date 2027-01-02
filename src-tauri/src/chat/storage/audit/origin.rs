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

/// Nothing said in `conversation` is written to the log from here on. A worker's own chat is always
/// temporary: only the chat it works for says whether its words are kept.
pub(crate) fn mark_temporary(config_dir: &Path, conversation: &str) {
    use crate::chat::store::{owner_chat, valid_id};
    if !valid_id(conversation) || owner_chat(conversation) != conversation {
        return;
    }
    let path = marker(config_dir, conversation);
    let made = path.parent().map_or(Ok(()), std::fs::create_dir_all);
    if let Err(e) = made.and_then(|()| std::fs::write(path, b"")) {
        log::warn!("could not mark a temporary chat: {e}");
    }
}

/// Takes back the marks that workers of earlier versions gave to ordinary chats. A temporary chat is
/// marked before its first entry, so one with an entry from before its mark never was. Where that
/// cannot be told, the mark stays: a chat that the person kept was temporary.
pub(crate) fn unmark_ordinary(config_dir: &Path) {
    use crate::chat::store::may_summarize_results;
    let marks = std::fs::read_dir(super::dir(config_dir).join("temporary"));
    let names = marks.into_iter().flatten().flatten();
    let mut chats: Vec<String> = names
        .filter_map(|mark| mark.file_name().into_string().ok())
        .filter(|chat| may_summarize_results(config_dir, chat) == Some(true))
        .collect();
    if chats.is_empty() {
        return;
    }
    let log = super::entries(config_dir, None);
    chats.retain(|chat| log.iter().any(|e| e.conversation == *chat && !e.temporary));
    for chat in chats {
        if let Err(e) = std::fs::remove_file(marker(config_dir, &chat)) {
            log::warn!("could not take back the mark of a chat: {e}");
        }
    }
}

pub(crate) fn is_temporary(config_dir: &Path, conversation: &str) -> bool {
    crate::chat::store::valid_id(conversation) && marker(config_dir, conversation).exists()
}
