//! Run traces, feedback and the artifact registry: the `cortex-traces` crate, with what the engine
//! passes in rig's terms turned into plain numbers.

pub use cortex_traces::*;

use cortex_artifacts::{ArtifactType, Envelope};
use cortex_store::artifacts::ArtifactStore;
use std::path::Path;

/// A lookup lives for one query. Skill names are unique; as on save, the oldest wins a race.
fn manifests(config_dir: &Path) -> impl FnMut(&str, &str) -> Option<Envelope> {
    let store = ArtifactStore::local(config_dir);
    let mut skills = None;
    move |kind, id| match kind {
        "script_tool" => store.item(&format!("tools/script-{id}")).ok().flatten(),
        "skill" => skills
            .get_or_insert_with(|| {
                let mut by_name = std::collections::HashMap::new();
                let mut entries = store.list();
                entries.retain(|e| e.artifact_type == ArtifactType::Skill);
                entries.sort_by_key(|e| e.created_at.at());
                for entry in entries {
                    by_name.entry(entry.title.clone()).or_insert(entry);
                }
                by_name
            })
            .remove(id),
        _ => None,
    }
}

pub fn artifact(config_dir: &Path, kind: &str, id: &str) -> Option<Artifact> {
    cortex_traces::artifact(config_dir, kind, id, manifests(config_dir))
}

pub fn artifacts(config_dir: &Path, kind: Option<&str>) -> Vec<Artifact> {
    cortex_traces::artifacts(config_dir, kind, manifests(config_dir))
}

/// `call` with what rig's `usage` says of it, and the `estimate` of its price. Of one that `broke`
/// off all is estimated, as the chat counts it.
pub(in crate::chat) fn spending(
    call: ModelCall,
    usage: &rig_core::completion::Usage,
    estimate: f64,
    broke: bool,
) -> ModelCall {
    let cost = usage.cost.map_or(0.0, |c| c.total);
    let (cost, estimate) = if broke {
        (0.0, cost + estimate)
    } else {
        (cost, estimate)
    };
    ModelCall {
        spent: Spent {
            input_tokens: usage.input_tokens.unwrap_or(0),
            output_tokens: usage.output_tokens.unwrap_or(0),
            cost,
        },
        cache_read: usage.cached_input_tokens,
        cache_write: usage.cache_creation_input_tokens,
        counted: usage.input_tokens.or(usage.output_tokens).map(|_| !broke),
        estimate,
        ..call
    }
}

/// Why an answer was rated as it was, in the person's words. The database is never encrypted, so
/// with encryption on they are only in the chat.
pub(crate) fn feedback_reason(config_dir: &Path, conversation: &str, message: usize, reason: &str) {
    let reason = match crate::chat::at_rest::marker(config_dir).enabled {
        true => "",
        false => reason,
    };
    cortex_traces::feedback_reason(config_dir, conversation, message, reason);
}

/// The same for the reasons that are there already. Not while the profile is locked: the database may
/// still be encrypted then, and SQLite would delete its log.
pub(crate) fn clear_reasons_when_on(config_dir: &Path) {
    if crate::chat::at_rest::is_unlocked_for(config_dir) {
        clear_reasons(config_dir, None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_persons_words_are_not_in_the_database_with_encryption_on() {
        use crate::chat::at_rest;
        let name = "the_persons_words_are_not_in_the_database_with_encryption_on";
        if !crate::chat::audit::isolated(name) {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        at_rest::unlock(d.to_owned(), Some(at_rest::new_key()));
        let since = chrono::Utc::now() - chrono::Duration::hours(1);
        feedback(d, "c", 1, -1, None, None);
        feedback_reason(d, "c", 1, "wrong year");
        assert_eq!(rating_reasons(d, since).len(), 1);
        at_rest::enable_with(d, at_rest::held_key().unwrap()).unwrap();
        feedback_reason(d, "c", 1, "another year");
        assert!(rating_reasons(d, since).is_empty());
    }

    #[test]
    fn a_refused_key_costs_no_statistics() {
        use crate::chat::at_rest;
        if !crate::chat::audit::isolated("a_refused_key_costs_no_statistics") {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        let key = at_rest::new_key();
        at_rest::enable_with(d, key).unwrap();
        let notes = d.join("chat/memories.json");
        at_rest::write(&notes, "ours").unwrap();
        // A program that is killed here leaves its last work only in the log.
        feedback(d, "c", 1, -1, None, None);
        let files = ["traces.db", "traces.db-wal"].map(|name| d.join("chat").join(name));
        let plain = files.each_ref().map(|file| std::fs::read(file).unwrap());
        forget(d);
        // An earlier version encrypted both.
        for (file, bytes) in files.iter().zip(&plain) {
            std::fs::write(file, at_rest::seal_for(&notes, bytes).unwrap()).unwrap();
        }
        let sealed = files.each_ref().map(|file| std::fs::read(file).unwrap());
        at_rest::unlock(d.to_owned(), Some(at_rest::new_key()));
        assert!(at_rest::is_locked(d));
        clear_reasons_when_on(d);
        forget(d);
        assert!(files.each_ref().map(|file| std::fs::read(file).ok()) == sealed.map(Some));
    }
}
