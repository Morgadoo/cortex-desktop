//! The chats that a search's results come from, whose mark of content from outside goes with them.

use super::*;
use crate::chat::project_notebook::Section;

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
