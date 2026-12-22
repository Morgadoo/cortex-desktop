//! What an answer had streamed so far, kept beside its conversation while the turn runs.
//!
//! A turn saves its text when it ends; one cut short by the app closing (a crash, a quit, a
//! restart for an update) would lose everything it streamed. The stream writes what it has here
//! every few seconds, the next turn takes it, and until then the window shows it as an answer that
//! was cut off, with a way to continue it.

use std::path::{Path, PathBuf};

use crate::error::StoreError;
use crate::settings_file::{write_atomically, Storage};
use crate::store::{chat_dir, valid_id};

fn path(config_dir: &Path, id: &str) -> Option<PathBuf> {
    valid_id(id).then(|| {
        chat_dir(config_dir)
            .join("partials")
            .join(format!("{id}.txt"))
    })
}

/// Keeps `text` as what the conversation's running answer has streamed so far.
pub fn save(config_dir: &Path, id: &str, text: &str) -> Result<(), StoreError> {
    let Some(path) = path(config_dir, id) else {
        return Err(StoreError::InvalidId {
            kind: "conversation",
            id: id.to_string(),
        });
    };
    let tmp = path.with_extension("tmp");
    write_atomically(&path, &tmp, Storage::Sealed, text.as_bytes())
}

/// What an answer that never finished had streamed, if one did.
pub fn get(config_dir: &Path, id: &str) -> Option<String> {
    crate::at_rest::read_to_string(path(config_dir, id)?)
        .ok()
        .filter(|t| !t.trim().is_empty())
}

/// Takes it: returns it and forgets it, as a new turn does.
pub fn take(config_dir: &Path, id: &str) -> Option<String> {
    let path = path(config_dir, id)?;
    let raw = std::fs::read(&path).ok()?;
    // Keep decryption scoped to this profile. For ordinary drafts, decode
    // exactly the bytes that will be compared before removal.
    let text = if raw.starts_with(crate::at_rest::MAGIC) {
        crate::at_rest::read_to_string(&path).ok()?
    } else {
        String::from_utf8(raw.clone()).ok()?
    };
    // Keep a newer save or conversion that landed while we opened the draft.
    crate::at_rest::with_stored_bytes(&path, &[], |_| {
        if std::fs::read(&path)? != raw {
            return Ok(None);
        }
        std::fs::remove_file(&path)?;
        Ok((!text.trim().is_empty()).then_some(text))
    })
    .ok()?
}

/// Forgets it, as a turn that ends does.
pub fn clear(config_dir: &Path, id: &str) {
    if let Some(path) = path(config_dir, id) {
        let _ = crate::at_rest::with_stored_bytes(&path, &[], |_| std::fs::remove_file(&path));
    }
}

/// Removes the unfinished answers of chats that are gone for good: neither listed nor in the
/// trash, from where a chat can come back with its own.
pub fn prune_orphans(config_dir: &Path) {
    let chat = chat_dir(config_dir);
    for entry in std::fs::read_dir(chat.join("partials"))
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
    {
        let path = entry.path();
        let Some(id) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let chat_file = format!("{id}.json");
        // A file that cannot be looked for counts as there.
        let gone = ["conversations", "trash"]
            .iter()
            .all(|dir| matches!(chat.join(dir).join(&chat_file).try_exists(), Ok(false)));
        if gone && path.extension().is_some_and(|x| x == "txt") {
            clear(config_dir, id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_marker_blocks_replacement_and_clear() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        crate::at_rest::unlock(root.to_owned(), None);
        save(root, "c1", "draft").unwrap();
        let file = path(root, "c1").unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), b"draft");
        std::fs::remove_file(root.join("chat/encryption.json")).unwrap();
        assert!(save(root, "c1", "replacement").unwrap_err().is_locked());
        assert!(take(root, "c1").is_none());
        clear(root, "c1");
        assert_eq!(std::fs::read(&file).unwrap(), b"draft");
        assert!(!file.with_extension("tmp").exists());
    }

    #[test]
    fn taking_an_unreadable_draft_preserves_it() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let file = path(root, "c1").unwrap();
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, crate::at_rest::MAGIC).unwrap();
        assert!(take(root, "c1").is_none());
        assert_eq!(std::fs::read(file).unwrap(), crate::at_rest::MAGIC);
    }

    #[test]
    fn a_partial_answer_is_kept_until_taken() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(get(dir.path(), "c1"), None);
        save(dir.path(), "c1", "Once upon a").unwrap();
        save(dir.path(), "c1", "Once upon a time").unwrap();
        assert_eq!(get(dir.path(), "c1").as_deref(), Some("Once upon a time"));
        assert_eq!(take(dir.path(), "c1").as_deref(), Some("Once upon a time"));
        assert_eq!(get(dir.path(), "c1"), None);
        assert!(save(dir.path(), "../x", "no").is_err());
    }

    /// A saved chat with an unfinished answer.
    fn unfinished(dir: &Path, id: &str) {
        let chat = crate::store::Conversation::new(id.into(), None, None);
        crate::store::save_conversation(dir, &chat).unwrap();
        save(dir, id, "Half an answer").unwrap();
    }

    #[test]
    fn a_chat_in_the_trash_keeps_its_unfinished_answer_until_removed_for_good() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        for id in ["one", "two", "three"] {
            unfinished(root, id);
            crate::store::delete_conversation(root, id).unwrap();
        }
        crate::backup::daily(root);
        crate::backup::restore(root, "one").unwrap();
        assert_eq!(get(root, "one").as_deref(), Some("Half an answer"));
        crate::backup::delete_forever(root, Some("two")).unwrap();
        assert_eq!(get(root, "two"), None);
        assert!(get(root, "three").is_some());
        crate::backup::delete_forever(root, None).unwrap();
        assert_eq!(get(root, "three"), None);
        assert!(get(root, "one").is_some(), "a listed chat keeps its own");
    }

    #[test]
    fn the_thirty_day_clean_up_removes_the_unfinished_answer_too() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        unfinished(root, "old");
        crate::store::delete_conversation(root, "old").unwrap();
        let month = std::time::Duration::from_secs(31 * 86_400);
        std::fs::File::options()
            .write(true)
            .open(crate::store::chat_dir(root).join("trash/old.json"))
            .unwrap()
            .set_modified(std::time::SystemTime::now() - month)
            .unwrap();
        crate::backup::daily(root);
        assert_eq!(get(root, "old"), None);
    }

    #[test]
    fn startup_removes_the_answers_of_chats_that_no_longer_exist() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        unfinished(root, "kept");
        save(root, "orphan", "Nobody's").unwrap();
        crate::store::purge_temporary(root, &Default::default());
        assert_eq!(get(root, "orphan"), None);
        assert!(get(root, "kept").is_some());
    }

    #[test]
    fn startup_removes_what_a_temporary_chat_left() {
        let dir = tempfile::tempdir().unwrap();
        let mut chat = crate::store::Conversation::new("t1".into(), None, None);
        chat.temporary = true;
        crate::store::save_conversation(dir.path(), &chat).unwrap();
        save(dir.path(), "t1", "A surprise").unwrap();
        crate::store::purge_temporary(dir.path(), &Default::default());
        assert_eq!(get(dir.path(), "t1"), None);
    }
}
