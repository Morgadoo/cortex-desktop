//! What a text, or what the person wrote and the tools read in a chat, refers to by id: artifacts,
//! documents of a library, other chats. The index keeps it for each chat ([`crate::index::references`]).

use std::collections::BTreeSet;
use std::sync::LazyLock;

use regex::Regex;
use rig_core::completion::message::Message;
use serde::{Deserialize, Serialize};

use crate::store::Conversation;

/// A project's file, which stays in its library.
pub static DOCUMENT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"<document library="([0-9a-fA-F-]{36})" id="([0-9a-fA-F-]{36})" title="([^"]*)"/>"#,
    )
    .expect("a valid pattern")
});

/// An artifact mentioned with `#` in the composer.
pub static MENTION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"<artifact id="([0-9a-fA-F-]{36})"(?: title="([^"]*)")?\s*/>"#)
        .expect("a valid pattern")
});

/// Another chat added as context (`#` in the composer).
pub static CHAT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"<chat id="([A-Za-z0-9_-]{1,80})"(?: title="([^"]*)")?\s*/>"#)
        .expect("a valid pattern")
});

/// The ids a text, or what the person wrote and the tools read in a chat, refers to.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct References {
    /// The chat read confidential content.
    pub confidential: bool,
    pub artifacts: BTreeSet<String>,
    pub libraries: BTreeSet<String>,
    pub chats: BTreeSet<String>,
    /// What messages referred to that the person deleted or replaced: it counts for what was saved
    /// from the chat, and not for the chat.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub earlier: Option<Box<Self>>,
}

impl References {
    pub fn add(&mut self, text: &str) {
        let ids = |of: &Regex| {
            let found = of.captures_iter(text).map(|c| c[1].to_string());
            found.collect::<Vec<_>>()
        };
        self.artifacts.extend(ids(&MENTION));
        self.libraries.extend(ids(&DOCUMENT));
        self.chats.extend(ids(&CHAT));
    }

    /// What either refers to.
    pub fn with(mut self, other: Self) -> Self {
        self.confidential |= other.confidential;
        self.artifacts.extend(other.artifacts);
        self.libraries.extend(other.libraries);
        self.chats.extend(other.chats);
        self.earlier = match (self.earlier, other.earlier) {
            (Some(one), Some(other)) => Some(Box::new(one.with(*other))),
            (one, other) => one.or(other),
        };
        self
    }

    /// With what counts only for what was saved from the chat.
    pub fn and_earlier(mut self) -> Self {
        match self.earlier.take() {
            Some(earlier) => self.with(*earlier),
            None => self,
        }
    }

    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    pub fn of(chat: &Conversation) -> Self {
        let mut out = chat.tools_read.clone();
        out.confidential = chat.confidential;
        out.with(Self::said(&chat.messages))
    }

    /// What the person refers to in `messages`.
    pub fn said(messages: &[Message]) -> Self {
        let mut out = Self::default();
        for message in messages {
            if matches!(message, Message::User { .. }) {
                out.add(&cortex_kernel::context::message_text(message));
            }
        }
        out
    }
}
