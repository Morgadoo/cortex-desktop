//! The chats that a search's results come from, whose mark of content from outside goes with them.

use super::*;
use crate::chat::project_notebook::{Record, Section};

/// Tells `gate` which chats the results come from. A decision is the person's: they accepted it.
pub(super) fn name_chats(found: &[Found], written_from: &[(Section, String)], gate: &Gate) {
    for result in found {
        match &result.origin {
            Origin::Card { chat, title, .. } | Origin::Message { chat, title, .. } => {
                gate.note_chat(chat, &format!("{title}\n{}", result.text))
            }
            Origin::Notebook { section } => written_from
                .iter()
                .filter(|(written, _)| &written.heading == section)
                .for_each(|(_, chat)| gate.note_chat(chat, &format!("{section}\n{}", result.text))),
            Origin::Note { .. } | Origin::Library { .. } | Origin::Decision { .. } => {}
        }
    }
}

/// Keeps for the reader of `gate` which chats the sections and decisions in `found` came from.
pub(super) fn mark(found: &[Found], record: &Record, log: &Log, chats: &Chats, gate: &Gate) {
    for one in found {
        let from = match &one.origin {
            Origin::Notebook { section } => record.chats(section),
            Origin::Decision { id } => {
                let chat = log.get(id).and_then(|d| d.chat());
                chat.map(str::to_string).into_iter().collect()
            }
            _ => continue,
        };
        chats.gave(gate, from.iter().map(String::as_str));
    }
}

impl Origin {
    /// The place of a note.
    pub(crate) fn note(&self) -> Option<&str> {
        match self {
            Origin::Note { path, .. } => Some(path),
            _ => None,
        }
    }
}

/// The best of `docs`, the blocks of the notes that the reader may have.
pub(crate) async fn notes(
    dir: &Path,
    session: &crate::chat::grounding::notes::Session,
    query: &str,
    docs: Vec<Doc>,
) -> Vec<Found> {
    note_hits(&Sidecars, dir, session, query, docs, false).await
}

pub(crate) fn note_cite(source: &str, path: &str, line: usize) -> String {
    format!(
        "[note:{}]",
        &text_hash(&format!("{source}:{path}:{line}"))[..12]
    )
}
