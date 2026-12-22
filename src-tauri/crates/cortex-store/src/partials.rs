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
