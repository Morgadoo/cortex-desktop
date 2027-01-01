//! Artifacts mentioned in a message (`#` in the composer) travel by reference (R5.10): the
//! message holds `<artifact id="…" title="…"/>`, and each request fills in the artifact's
//! current text through the turn's gate. The stored chat never holds the text, so a later request
//! to a cloud model, a title or a card made from the message cannot carry a confidential
//! artifact's content.

use std::path::Path;

use cortex_store::artifacts::ArtifactStore;
use rig_core::completion::message::{Message, UserContent};

use crate::chat::artifact_gate::{Gate, Given};
use crate::chat::references::{CHAT, DOCUMENT, MENTION};
use crate::chat::{canvas, libraries};

use super::attached;

/// The name and the id of each document `text` refers to.
pub(super) fn documents(text: &str) -> impl Iterator<Item = (&str, &str)> {
    DOCUMENT.captures_iter(text).map(|found| {
        let part = |n| found.get(n).map_or("", |part| part.as_str());
        (part(3), part(2))
    })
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
            gate.gave(Given::Library(lib.id.clone()));
            match libraries::document_text(dir, &lib.id, &doc.id, canvas::PROMPT_CHARS) {
                Ok(body) => format!("<attachment name=\"{}\">\n{body}\n</attachment>", doc.name),
                Err(_) => missing,
            }
        })
        .into_owned()
}

/// Characters of another chat's transcript filled in for a chat reference.
const CHAT_CHARS: usize = 60_000;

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
                // Only expand references from the original message, never tags in a file.
                if DOCUMENT.is_match(&t.text) {
                    let mut out = String::new();
                    let mut start = 0;
                    for tag in DOCUMENT.find_iter(&t.text) {
                        let before = fill(&t.text[start..tag.start()], &store, gate);
                        out.push_str(&fill_chats(&before, config_dir, gate));
                        out.push_str(&fill_documents(tag.as_str(), config_dir, gate));
                        start = tag.end();
                    }
                    let after = fill(&t.text[start..], &store, gate);
                    out.push_str(&fill_chats(&after, config_dir, gate));
                    t.text = out;
                    continue;
                }
                if MENTION.is_match(&t.text) {
                    t.text = fill(&t.text, &store, gate);
                }
                if CHAT.is_match(&t.text) {
                    t.text = fill_chats(&t.text, config_dir, gate);
                }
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
            let title = envelope.title.clone();
            let body = canvas::head_of(store, &envelope).map_or_else(
                || "(This artifact has no text to read.)".to_string(),
                |c| crate::support::text::clip(c.content(), canvas::PROMPT_CHARS),
            );
            match gate.pass_artifact(&envelope.id.to_string(), &title, envelope.classification, body) {
                Some(body) => {
                    format!("<attachment name=\"Artifact: {title}\">\n{body}\n</attachment>")
                }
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
            Ok(chat) if gate.source_chat(config_dir, &chat.id, &chat.title) => {
                format!(
                    "<attachment name=\"Chat: {}\">\n{}\n</attachment>",
                    chat.title,
                    crate::chat::store::chat_transcript(&chat, CHAT_CHARS)
                )
            }
            Ok(chat) => format!(
                "(\u{201c}{}\u{201d} was left out: it read a confidential artifact, which stays on this computer.)",
                chat.title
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
}
