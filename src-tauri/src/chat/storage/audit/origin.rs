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
    if let Err(e) = made.and_then(|()| std::fs::write(path, SETTLED)) {
        log::warn!("could not mark a temporary chat: {e}");
    }
}

/// What a mark says once it is known to be right. Earlier versions left theirs empty, also those that
/// their workers gave to ordinary chats.
const SETTLED: &[u8] = b"1";

/// Takes back the marks that workers of earlier versions gave to ordinary chats. A temporary chat is
/// marked before its first entry, so one with an entry from before its mark never was. Any other mark
/// stays, since a chat that the person kept was temporary, and is not looked at again: that reads the
/// whole log. One that this version made is never looked at.
pub(crate) fn unmark_ordinary(config_dir: &Path) {
    use crate::chat::store::may_summarize_results;
    let doubtful = |chat: &String| {
        let mark = std::fs::read(marker(config_dir, chat));
        mark.is_ok_and(|mark| mark.is_empty())
            && may_summarize_results(config_dir, chat) == Some(true)
    };
    let marks = std::fs::read_dir(super::dir(config_dir).join("temporary"));
    let names = marks.into_iter().flatten().flatten();
    let chats = names.filter_map(|mark| mark.file_name().into_string().ok());
    let chats: Vec<String> = chats.filter(doubtful).collect();
    if chats.is_empty() {
        return;
    }
    let log = super::entries(config_dir, None);
    if log.is_empty() {
        // Nothing was kept, or it cannot be read now.
        return;
    }
    // Asked again: reading the log takes time.
    for chat in chats.iter().filter(|chat| doubtful(chat)) {
        let path = marker(config_dir, chat);
        let ordinary = log.iter().any(|e| e.conversation == *chat && !e.temporary);
        let done = match ordinary {
            true => std::fs::remove_file(path),
            false => std::fs::write(path, SETTLED),
        };
        if let Err(e) = done {
            log::warn!("could not settle the mark of a chat: {e}");
        }
    }
}

pub(crate) fn is_temporary(config_dir: &Path, conversation: &str) -> bool {
    crate::chat::store::valid_id(conversation) && marker(config_dir, conversation).exists()
}
