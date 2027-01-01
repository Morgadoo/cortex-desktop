//! Whether what a text or a chat refers to by id stays on this computer (R5.10). What is there and
//! cannot be read stays; what is gone keeps nothing here.

use std::collections::HashSet;
use std::path::Path;

use cortex_store::artifacts::ArtifactStore;
use cortex_store::index;
use cortex_store::references::References;
pub(crate) use cortex_store::references::{CHAT, DOCUMENT, MENTION};

use crate::chat::artifact_gate::Ask;
use crate::chat::{libraries, store};
use crate::support::error::StoreError;

/// Whether any of `refers` stays now. `seen` holds the chats already looked at: two may refer to
/// each other.
fn stay(refers: &References, dir: &Path, seen: &mut HashSet<String>) -> bool {
    let artifacts = ArtifactStore::local(dir);
    // An id of another kind names no artifact.
    let mut named = refers.artifacts.iter().filter_map(|id| id.parse().ok());
    refers.confidential
        || named.any(|id| {
            let stays = || artifacts.load(&id).map(|e| e.classification.stays_here());
            match index::kept(dir, &format!("artifact {id}"), stays) {
                Err(StoreError::NotFound { .. }) => false,
                stays => stays.unwrap_or(true),
            }
        })
        || (refers.libraries.iter()).any(|id| {
            let stays = |l: libraries::Library| l.classification.stays_here();
            let find = || libraries::find(dir, id).map(|found| found.is_some_and(stays));
            index::kept(dir, &format!("library {id}"), find).unwrap_or(true)
        })
        || (refers.chats.iter()).any(|id| seen.insert(id.clone()) && saved(dir, id, seen))
}

/// [`stay`] for the chat `id` as it is saved. The index knows what it refers to, so that a search over
/// many chats reads none again; what that is classified is asked now.
fn saved(dir: &Path, id: &str, seen: &mut HashSet<String>) -> bool {
    match index::references(dir, id) {
        Ok(refers) => refers.is_some_and(|refers| stay(&refers, dir, seen)),
        Err(_) => true,
    }
}

/// Whether `text` refers to something that stays on this computer now.
pub(crate) fn text_stays(dir: &Path, text: &str) -> bool {
    let mut refers = References::default();
    refers.add(text);
    stay(&refers, dir, &mut HashSet::new())
}

/// [`text_stays`], to be asked again right before the text is sent.
pub(crate) fn asking(dir: &Path, text: &str) -> Ask {
    let (dir, text) = (dir.to_path_buf(), text.to_string());
    Ask::new(move || text_stays(&dir, &text))
}

/// Whether `chat` read confidential content, or holds what the person refers to or a tool read that
/// stays now.
pub(crate) fn chat_stays(dir: &Path, chat: &store::Conversation) -> bool {
    let mut seen = HashSet::from([chat.id.clone()]);
    stay(&References::of(chat), dir, &mut seen)
}

/// [`chat_stays`] for the chat `id` as it is saved.
pub(crate) fn saved_chat_stays(dir: &Path, id: &str) -> bool {
    saved(dir, id, &mut HashSet::from([id.to_string()]))
}

/// Whether what was saved from the chat `id` stays: as [`saved_chat_stays`], also by what it referred
/// to in messages that are gone, and for a chat in the trash; `None` when it is not there either.
pub(crate) fn saved_from_stays(dir: &Path, id: &str) -> Option<bool> {
    let refers = match store::is_gone(dir, id) {
        false => index::references(dir, id).map(Option::unwrap_or_default),
        true => {
            let deleted = || cortex_store::backup::deleted(dir, id).transpose();
            let refers = || Ok(deleted()?.map(|chat| References::of(&chat)));
            index::kept(dir, &format!("deleted chat {id}"), refers).transpose()?
        }
    };
    let mut seen = HashSet::from([id.to_string()]);
    Some(refers.map_or(true, |refers| stay(&refers.and_earlier(), dir, &mut seen)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use cortex_artifacts::Classification::{Confidential, Internal};
    use rig_core::completion::message::Message;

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

    /// The save itself tells the index: no chat is read for this, also in a search over many. One that
    /// another program changed is read once.
    #[test]
    fn a_chat_is_read_only_when_another_program_changed_it() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let reads = || cortex_store::io_stats::count(|| saved_chat_stays(dir, "one"));
        chat(dir, "one", "hello");
        assert_eq!(reads(), (false, 0));
        chat(dir, "one", "hello again");
        assert_eq!(reads(), (false, 0));
        let file = store::chat_dir(dir).join("conversations/one.json");
        let mut other: store::Conversation =
            serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        other.confidential = true;
        std::fs::write(&file, serde_json::to_vec(&other).unwrap()).unwrap();
        assert_eq!((reads(), reads()), ((true, 1), (true, 0)));
    }
}
