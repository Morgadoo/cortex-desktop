//! The error the chat engine's upper layers return: what storage reports, and what fails beyond
//! it (a download, a model, a request that cannot be done). The commands turn it into the text the
//! window shows, through `From<ChatError> for String`, in one place.

use crate::support::error::StoreError;

#[derive(Debug, thiserror::Error)]
pub enum ChatError {
    /// Reading or writing what the app keeps.
    #[error(transparent)]
    Store(#[from] StoreError),
    /// A request over the network failed: what was asked for, and why.
    #[error("{what}: {reason}")]
    Network { what: String, reason: String },
    /// A model failed or answered with something unusable.
    #[error("the model: {0}")]
    Model(String),
    /// Something the request asks for that cannot be done, said for the user.
    /// The window reads the whole text, marks included; everywhere else it reads without them.
    #[error("{}", unmarked(.0))]
    Invalid(String),
    /// A failure with no kind of its own (a library's error, a task that panicked), kept as its
    /// message.
    #[error("{0}")]
    Internal(String),
}

impl ChatError {
    /// The same failure, for another receiver (several jobs waiting on one run): the kind is kept,
    /// except that a storage error, which holds an I/O error that cannot be copied, travels as its
    /// message. Only candle's chat engine (`local-models`) shares one run among jobs.
    #[cfg(feature = "local-models")]
    pub(in crate::chat) fn copy_for_another(&self) -> Self {
        match self {
            Self::Store(e) => Self::Internal(e.to_string()),
            Self::Network { what, reason } => Self::Network {
                what: what.clone(),
                reason: reason.clone(),
            },
            Self::Model(m) => Self::Model(m.clone()),
            Self::Invalid(m) => Self::Invalid(m.clone()),
            Self::Internal(m) => Self::Internal(m.clone()),
        }
    }

    /// An unclassified failure, as its message: `.map_err(ChatError::internal)`.
    pub(in crate::chat) fn internal(error: impl std::fmt::Display) -> Self {
        Self::Internal(error.to_string())
    }

    /// A failed request for `what` (a file, a page). Only tests make one since the emoji pack's
    /// download went (R8.1); kept for the next request over the network.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn network(what: impl Into<String>, reason: impl std::fmt::Display) -> Self {
        Self::Network {
            what: what.into(),
            reason: reason.to_string(),
        }
    }
}

impl From<crate::support::archive::Refusal> for ChatError {
    fn from(refusal: crate::support::archive::Refusal) -> Self {
        Self::Invalid(refusal.to_string())
    }
}

/// The text the window shows. It alone keeps the marks of a program's words (`[said:git]`), a
/// contract with the page: `Display`, for logs and records, is without them.
impl From<ChatError> for String {
    fn from(error: ChatError) -> Self {
        match error {
            ChatError::Invalid(text) => text,
            other => other.to_string(),
        }
    }
}

/// `text` without the lines that mark where a program's own words begin; the words stay.
pub(in crate::chat) fn unmarked(text: &str) -> String {
    let mark = |line: &&str| line.starts_with("[said:") && line.ends_with(']');
    let kept: Vec<&str> = text.split('\n').filter(|line| !mark(line)).collect();
    kept.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_window_reads_the_mark_of_a_programs_words() {
        let said = "Advice.\n[said:/usr/bin/gh]\nHTTP 502\n[said:git]\nfatal: no";
        let error = || ChatError::Invalid(said.into());
        assert_eq!(error().to_string(), "Advice.\nHTTP 502\nfatal: no");
        assert_eq!(String::from(error()), said);
    }

    #[test]
    fn errors_read_as_the_user_sees_them() {
        let missing = ChatError::from(StoreError::NotFound {
            kind: "conversation",
            id: "c1".into(),
        });
        assert_eq!(String::from(missing), "no conversation `c1`");
        assert_eq!(
            String::from(ChatError::network("the emoji pack", "timed out")),
            "the emoji pack: timed out"
        );
        assert_eq!(
            String::from(ChatError::Invalid("Pick a language.".into())),
            "Pick a language."
        );
    }
}
