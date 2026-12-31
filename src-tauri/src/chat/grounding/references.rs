//! What a text or a chat refers to by id (artifacts, documents of a library, other chats), and
//! whether any of it stays on this computer (R5.10). What is there and cannot be read stays; what is
//! gone keeps nothing here.

use std::collections::HashSet;
use std::path::Path;
use std::sync::LazyLock;

use cortex_store::artifacts::ArtifactStore;
use cortex_store::file_cache::FileCache;
use regex::Regex;
use rig_core::completion::message::Message;

use crate::chat::artifact_gate::Ask;
use crate::chat::{libraries, store};
use crate::support::error::StoreError;

/// A project's file, which stays in its library.
pub(crate) static DOCUMENT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"<document library="([0-9a-fA-F-]{36})" id="([0-9a-fA-F-]{36})" title="([^"]*)"/>"#,
    )
    .expect("a valid pattern")
});

/// An artifact mentioned with `#` in the composer.
pub(crate) static MENTION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"<artifact id="([0-9a-fA-F-]{36})"(?: title="([^"]*)")?\s*/>"#)
        .expect("a valid pattern")
});

/// Another chat added as context (`#` in the composer).
pub(crate) static CHAT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"<chat id="([A-Za-z0-9_-]{1,80})"(?: title="([^"]*)")?\s*/>"#)
        .expect("a valid pattern")
});

/// The ids a text, or what the person wrote in a chat, refers to.
#[derive(Default)]
struct References {
    /// The chat read confidential content.
    confidential: bool,
    artifacts: HashSet<String>,
    libraries: HashSet<String>,
    chats: HashSet<String>,
}

impl References {
    fn add(&mut self, text: &str) {
        let ids = |of: &Regex| {
            let found = of.captures_iter(text).map(|c| c[1].to_string());
            found.collect::<Vec<_>>()
        };
        self.artifacts.extend(ids(&MENTION));
        self.libraries.extend(ids(&DOCUMENT));
        self.chats.extend(ids(&CHAT));
    }

    fn of(chat: &store::Conversation) -> Self {
        let mut out = References {
            confidential: chat.confidential,
            ..References::default()
        };
        for message in &chat.messages {
            if matches!(message, Message::User { .. }) {
                out.add(&crate::chat::context::message_text(message));
            }
        }
        out
    }

    /// `seen` holds the chats already looked at: two may refer to each other.
    fn stay(&self, dir: &Path, seen: &mut HashSet<String>) -> bool {
        let artifacts = ArtifactStore::local(dir);
        // An id of another kind names no artifact.
        let mut named = self.artifacts.iter().filter_map(|id| id.parse().ok());
        self.confidential
            || named.any(|id| match artifacts.load(&id) {
                Ok(envelope) => envelope.classification.stays_here(),
                Err(StoreError::NotFound { .. }) => false,
                Err(_) => true,
            })
            || self
                .libraries
                .iter()
                .any(|id| match libraries::find(dir, id) {
                    Ok(library) => library.is_some_and(|l| l.classification.stays_here()),
                    Err(_) => true,
                })
            || (self.chats.iter()).any(|id| seen.insert(id.clone()) && saved(dir, id, seen))
    }
}

/// [`References::stay`] for the chat `id` as it is saved. What it refers to is kept until its file
/// changes, so that a search over many chats reads each once; what that is classified is asked now.
fn saved(dir: &Path, id: &str, seen: &mut HashSet<String>) -> bool {
    static READ: LazyLock<FileCache> = LazyLock::new(FileCache::default);
    let read = || match store::find_conversation(dir, id) {
        Ok(chat) => Some(chat.as_ref().map(References::of).unwrap_or_default()),
        Err(_) => None,
    };
    let key = format!("{id}@{}", dir.display());
    match READ.get_or_load(&key, &[], read).as_ref() {
        Some(refers) => refers.stay(dir, seen),
        // The failure may have passed since it was kept.
        None => read().is_none_or(|refers| refers.stay(dir, seen)),
    }
}

/// Whether `text` refers to something that stays on this computer now.
pub(crate) fn text_stays(dir: &Path, text: &str) -> bool {
    let mut refers = References::default();
    refers.add(text);
    refers.stay(dir, &mut HashSet::new())
}

/// [`text_stays`], to be asked again right before the text is sent.
pub(crate) fn asking(dir: &Path, text: &str) -> Ask {
    let (dir, text) = (dir.to_path_buf(), text.to_string());
    Ask::new(move || text_stays(&dir, &text))
}

/// Whether `chat` read confidential content, or the person refers in it to something that stays.
pub(crate) fn chat_stays(dir: &Path, chat: &store::Conversation) -> bool {
    References::of(chat).stay(dir, &mut HashSet::from([chat.id.clone()]))
}

/// [`chat_stays`] for the chat `id` as it is saved.
pub(crate) fn saved_chat_stays(dir: &Path, id: &str) -> bool {
    saved(dir, id, &mut HashSet::from([id.to_string()]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use cortex_artifacts::Classification::{Confidential, Internal};

    fn chat(dir: &Path, id: &str, text: &str) {
        let mut chat = store::Conversation::new(id.into(), None, None);
        chat.messages.push(Message::user(text));
        store::save_conversation(dir, &chat).unwrap();
    }

    #[test]
    fn finds_the_ids() {
        let id = "01890a5d-ac96-774b-bcce-b302099a8057";
        let found = |text: &str| {
            let mut refers = References::default();
            refers.add(text);
            let ids = [refers.artifacts, refers.libraries, refers.chats];
            ids.map(|ids| ids.into_iter().collect::<Vec<_>>())
        };
        let none = Vec::<String>::new;
        let text = format!("Look at <artifact id=\"{id}\" title=\"Plan\"/> please");
        assert_eq!(found(&text), [vec![id.to_string()], none(), none()]);
        // A document counts by its library.
        let other = id.replace("0189", "0190");
        let tag = format!(r#"<document library="{id}" id="{other}" title="note.txt"/>"#);
        assert_eq!(found(&tag), [none(), vec![id.to_string()], none()]);
        assert_eq!(found("no mention"), [none(), none(), none()]);
    }

    #[test]
    fn a_chat_stays_for_what_the_chats_it_refers_to_refer_to() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let plan = crate::chat::canvas::write(dir, "other", None, Some("Plan"), "x", "user");
        let plan = plan.unwrap().id;
        chat(
            dir,
            "last",
            &format!(r#"Read <artifact id="{plan}" title="Plan"/>"#),
        );
        // They refer to each other.
        chat(dir, "one", r#"<chat id="two" title="Two"/>"#);
        chat(dir, "two", r#"<chat id="one"/> and <chat id="last"/>"#);
        let all = || ["one", "two", "last"].map(|id| saved_chat_stays(dir, id));
        assert_eq!(all(), [false; 3]);
        assert!(!text_stays(dir, r#"See <chat id="one"/>"#));

        // No chat's file changed: what they refer to is asked again.
        let store = ArtifactStore::local(dir);
        let class = |class| {
            store
                .set_classification(&plan.parse().unwrap(), class)
                .unwrap()
        };
        class(Confidential);
        assert_eq!(all(), [true; 3]);
        assert!(text_stays(dir, r#"See <chat id="one"/>"#));
        class(Internal);
        assert_eq!(all(), [false; 3]);
        assert!(!saved_chat_stays(dir, "gone"));
    }

    #[test]
    fn a_chat_that_cannot_be_read_stays_until_it_can() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        chat(dir, "one", "hello");
        let file = store::chat_dir(dir).join("conversations/one.json");
        let whole = std::fs::read(&file).unwrap();
        std::fs::write(&file, "{ damaged").unwrap();
        assert!(saved_chat_stays(dir, "one"));
        std::fs::write(&file, whole).unwrap();
        assert!(!saved_chat_stays(dir, "one"));
    }

    /// A search over many chats reads each file once.
    #[test]
    fn a_chat_that_did_not_change_is_not_read_again() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        chat(dir, "one", "hello");
        assert!(!saved_chat_stays(dir, "one"));
        let (stays, reads) = cortex_store::io_stats::count(|| saved_chat_stays(dir, "one"));
        assert_eq!((stays, reads), (false, 0));
    }
}
