//! What an entry cannot be given as an argument: where a background request came from, which
//! search services a tool call asked, and which chats are temporary.

use std::cell::RefCell;
use std::collections::HashSet;
use std::future::Future;
use std::sync::{LazyLock, Mutex, PoisonError};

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
    static ASKED: RefCell<Vec<String>>;
}

static TEMPORARY: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(Mutex::default);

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

/// Runs `work` and says which search services it gave words to, in order.
pub(crate) async fn collecting<F: Future>(work: F) -> (F::Output, Vec<String>) {
    ASKED
        .scope(RefCell::default(), async {
            let out = work.await;
            (out, ASKED.with(|asked| asked.take()))
        })
        .await
}

/// `service` is about to be given search words.
pub(crate) fn asked(service: &str) {
    let _ = ASKED.try_with(|asked| {
        let mut asked = asked.borrow_mut();
        if !asked.iter().any(|a| a == service) {
            asked.push(service.to_string());
        }
    });
}

/// Nothing said in `conversation` is written to the log from here on.
pub(crate) fn mark_temporary(conversation: &str) {
    TEMPORARY
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(conversation.to_string());
}

pub(super) fn is_temporary(conversation: &str) -> bool {
    !conversation.is_empty()
        && TEMPORARY
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .contains(crate::chat::store::owner_chat(conversation))
}
