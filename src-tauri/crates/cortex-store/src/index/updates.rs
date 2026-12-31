//! Keep search current on writes without rewriting the entire sidebar file per save.

use super::{cache, searchable, summarize, text_path, Conversation, Entry, IndexFile};
use crate::references::References;
use std::path::Path;

pub(crate) fn saved(root: &Path, path: &Path, chat: &Conversation) {
    let mut profiles = cache();
    let index = profiles
        .entry(root.to_owned())
        .or_insert_with(|| IndexFile::load(root));
    let id = &chat.id;
    let Ok(meta) = path.metadata() else { return };
    if index.entries.is_empty() && index.pending.is_empty() && !chat.temporary {
        index.candidates.start(root, &index.entries);
    }
    let entry = index.replace(root, id, Some(chat), &meta);
    index.pending.insert(id.clone(), entry);
}

pub(crate) fn deleted(root: &Path, id: &str) {
    if let Some(index) = cache().get_mut(root) {
        index.pending.remove(id);
        index.dirty |= index.entries.remove(id).is_some();
        index.candidates.update(id, None);
    }
    let _ = crate::at_rest::remove_file(&text_path(root, id));
}

impl IndexFile {
    pub(super) fn replace(
        &mut self,
        root: &Path,
        id: &str,
        chat: Option<&Conversation>,
        meta: &std::fs::Metadata,
    ) -> Entry {
        let path = text_path(root, id);
        let visible = chat.filter(|c| !c.temporary);
        if let Some(c) = visible {
            let text = searchable(c);
            let written = std::fs::create_dir_all(path.parent().unwrap())
                .and_then(|_| crate::at_rest::write(&path, &text));
            if written.is_ok() && c.id == id {
                self.candidates.update(id, Some((&c.title, &text)));
            } else {
                self.candidates = Default::default();
            }
        } else {
            self.candidates.update(id, None);
            // Not with the key missing: a chat that cannot be opened now is not a damaged one.
            let _ = crate::at_rest::remove_file(&path);
        }
        Entry {
            modified: modified(meta),
            size: meta.len(),
            summary: visible.map(summarize),
            damaged: chat.is_none(),
            card: visible.and_then(|c| c.card.clone()),
            refers: chat.map(References::of).unwrap_or_default(),
        }
    }
}

pub(super) fn modified(meta: &std::fs::Metadata) -> u128 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_nanos())
}
