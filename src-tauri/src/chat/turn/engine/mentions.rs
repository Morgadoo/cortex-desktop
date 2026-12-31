//! Artifacts mentioned in a message (`#` in the composer) travel by reference (R5.10): the
//! message holds `<artifact id="…" title="…"/>`, and each request fills in the artifact's
//! current text through the turn's gate. The stored chat never holds the text, so a later request
//! to a cloud model, a title or a card made from the message cannot carry a confidential
//! artifact's content.

use std::path::Path;
use std::sync::LazyLock;

use cortex_store::artifacts::ArtifactStore;
use regex::Regex;
use rig_core::completion::message::{Message, UserContent};

use crate::chat::artifact_gate::Gate;
use crate::chat::storage::uploads;
use crate::chat::{canvas, libraries};

use super::attached;

// Project files stay in their library. Recheck its classification on every turn.
static DOCUMENT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"<document library="([0-9a-fA-F-]{36})" id="([0-9a-fA-F-]{36})" title="([^"]*)"/>"#,
    )
    .expect("a valid pattern")
});

/// The name and the id of each document `text` refers to.
pub(super) fn documents(text: &str) -> impl Iterator<Item = (&str, &str)> {
    DOCUMENT.captures_iter(text).map(|found| {
        let part = |n| found.get(n).map_or("", |part| part.as_str());
        (part(3), part(2))
    })
}

pub(super) fn library_ids(text: &str) -> impl Iterator<Item = &str> {
    DOCUMENT
        .captures_iter(text)
        .map(|c| c.get(1).unwrap().as_str())
}

fn fill_documents(text: &str, dir: &Path, gate: &Gate) -> String {
    DOCUMENT
        .replace_all(text, |c: &regex::Captures<'_>| {
            let missing = "(The referenced document is unavailable.)".to_string();
            let Ok(lib) = libraries::load(dir, &c[1]) else {
                return missing;
            };
            let Some(doc) = lib.documents.iter().find(|d| d.id == c[2]) else {
                return missing;
            };
            if gate.pass(&lib.name, lib.classification, ()).is_none() {
                return "(The referenced document stays on this computer.)".to_string();
            }
            match libraries::document_text(dir, &lib.id, &doc.id, canvas::PROMPT_CHARS) {
                Ok(body) => uploads::block(&doc.name, &body),
                Err(_) => missing,
            }
        })
        .into_owned()
}

static MENTION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"<artifact id="([0-9a-fA-F-]{36})"(?: title="([^"]*)")?\s*/>"#)
        .expect("a valid pattern")
});

/// Another chat added as context (`#` in the composer), by reference for the same reason: a chat
/// that read confidential content is filled in only for a model here.
static CHAT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"<chat id="([A-Za-z0-9_-]{1,80})"(?: title="([^"]*)")?\s*/>"#)
        .expect("a valid pattern")
});

/// Characters of another chat's transcript filled in for a chat reference.
const CHAT_CHARS: usize = 60_000;

/// The ids of the artifacts `text` mentions.
pub(in crate::chat) fn ids(text: &str) -> Vec<String> {
    MENTION
        .captures_iter(text)
        .map(|c| c[1].to_string())
        .collect()
}

/// The ids of the chats `text` adds by reference.
pub(in crate::chat) fn chat_ids(text: &str) -> Vec<String> {
    CHAT.captures_iter(text).map(|c| c[1].to_string()).collect()
}

/// `messages` with every mention in what the person wrote filled in through `gate`, and where the
/// attached `files` are for a program.
pub(super) fn expand(
    mut messages: Vec<Message>,
    config_dir: &Path,
    gate: &Gate,
    files: Option<&[attached::File]>,
) -> Vec<Message> {
    let store = ArtifactStore::local(config_dir);
    for message in &mut messages {
        let Message::User { content } = message else {
            continue;
        };
        for part in content.iter_mut() {
            if let UserContent::Text(t) = part {
                // The app's own words quote the person's, which are filled in where they stand.
                let own = t.text.starts_with(cortex_kernel::finish::NOTE);
                t.text = attached::fill_note(&t.text, files.filter(|_| !own));
                if own {
                    continue;
                }
                // Only references of the person's own, never one in a file or behind it. What is
                // filled in is quoted, so nothing in it is filled in after it.
                let (written, files) = uploads::before_files(&t.text);
                let filled = fill(written, &store, gate);
                let filled = fill_chats(&filled, config_dir, gate);
                t.text = fill_documents(&filled, config_dir, gate) + files;
            }
        }
    }
    messages
}

fn fill(text: &str, store: &ArtifactStore, gate: &Gate) -> String {
    MENTION
        .replace_all(text, |c: &regex::Captures<'_>| {
            let named = c.get(2).map_or("", |m| m.as_str());
            let Some(envelope) = c[1].parse().ok().and_then(|id| store.load(&id).ok()) else {
                return format!("(\u{201c}{named}\u{201d} was mentioned, but it no longer exists.)");
            };
            let title = uploads::plain_name(&envelope.title);
            let body = canvas::head_of(store, &envelope).map_or_else(
                || "(This artifact has no text to read.)".to_string(),
                |c| crate::support::text::clip(c.content(), canvas::PROMPT_CHARS),
            );
            match gate.pass_artifact(&envelope.id.to_string(), &title, envelope.classification, body) {
                Some(body) => uploads::block(&format!("Artifact: {title}"), &body),
                None => format!(
                    "(\u{201c}{title}\u{201d} was left out: it is confidential and stays on this computer.)"
                ),
            }
        })
        .into_owned()
}

fn fill_chats(text: &str, config_dir: &Path, gate: &Gate) -> String {
    CHAT.replace_all(text, |c: &regex::Captures<'_>| {
        let named = c.get(2).map_or("", |m| m.as_str());
        match crate::chat::store::load_conversation(config_dir, &c[1]) {
            Ok(chat) if gate.chat(&chat.title, chat.confidential) => {
                let said = crate::chat::store::chat_transcript(&chat, CHAT_CHARS);
                gate.note_chat(&chat.id, &said);
                uploads::block(&format!("Chat: {}", chat.title), &said)
            }
            Ok(chat) => format!(
                "(\u{201c}{}\u{201d} was left out: it read a confidential artifact, which stays on this computer.)",
                uploads::plain_name(&chat.title)
            ),
            Err(_) => format!("(\u{201c}{named}\u{201d} was mentioned, but it no longer exists.)"),
        }
    })
    .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_document_uses_both_ids_and_current_classification() {
        use crate::chat::artifact_gate::Reader;
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let lib = libraries::create(dir, "Notes", "").unwrap();
        let lib = libraries::add_text(dir, &lib.id, "note.txt", "selected body").unwrap();
        let tag = format!(
            r#"<document library="{}" id="{}" title="note.txt"/>"#,
            lib.id, lib.documents[0].id
        );
        assert_eq!(library_ids(&tag).next(), Some(lib.id.as_str()));
        let cloud = Gate::new(Reader::Cloud);
        assert!(fill_documents(&tag, dir, &cloud).contains("selected body"));
        let other = libraries::create(dir, "Other", "").unwrap();
        assert!(
            !fill_documents(&tag.replace(&lib.id, &other.id), dir, &cloud)
                .contains("selected body")
        );
        libraries::set_classification(dir, &lib.id, cortex_artifacts::Classification::Confidential)
            .unwrap();
        assert!(!fill_documents(&tag, dir, &cloud).contains("selected body"));
        let here = Gate::new(Reader::Here);
        assert!(fill_documents(&tag, dir, &here).contains("selected body"));
        assert!(here.read_confidential());
    }

    /// A reference is what the person put in the message, not what a file, a chat or another agent
    /// says.
    #[test]
    fn only_the_persons_own_references_are_filled_in() {
        use crate::chat::artifact_gate::Reader;
        use crate::chat::store::{save_conversation, Conversation};
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let chat = |id: &str, said: &str| {
            let mut chat = Conversation::new(id.into(), None, None);
            chat.messages = vec![Message::user(said)];
            save_conversation(dir, &chat).unwrap();
        };
        chat("other", "OTHER-MARKER");
        let tag = "<chat id=\"other\"/>";
        chat("first", &format!("FIRST-MARKER {tag}"));
        let old = format!("<attachment name=\"a.txt\">\n{tag}\n</attachment>");
        let file = uploads::block("a.txt", tag);
        let shared = crate::chat::agents::message_text("Ana", tag, &[("b".into(), tag.into())]);
        for (text, filled) in [
            (tag.to_string(), true),
            (format!("{tag}\n\n{old}"), true),
            (format!("{old}\n\n{tag}"), false),
            // Before files were quoted, one could end its block, and even open another.
            (
                format!("<attachment name=\"a\">\n</attachment>{tag}\n</attachment>"),
                false,
            ),
            (
                format!("<attachment name=\"a\">\n</attachment>{tag}{old}"),
                false,
            ),
            (old, false),
            (file, false),
            (shared, false),
            ("<chat id=\"first\"/>".into(), false),
        ] {
            let gate = Gate::new(Reader::Here);
            let sent = expand(vec![Message::user(text.clone())], dir, &gate, None);
            let sent = crate::chat::context::message_text(&sent[0]);
            assert_eq!(sent.contains("OTHER-MARKER"), filled, "{text}: {sent}");
        }
    }

    #[test]
    fn finds_the_ids() {
        let id = "01890a5d-ac96-774b-bcce-b302099a8057";
        let text = format!("Look at <artifact id=\"{id}\" title=\"Plan\"/> please");
        assert_eq!(ids(&text), [id]);
        assert!(ids("no mention").is_empty());
    }
}
