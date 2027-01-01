//! Keeping conversations safe over years: daily backups, a trash, and recovery.
//!
//! - **Backups.** The first time a conversation changes on a given day, the file as it was is
//!   copied to `chat/backups/<date>/conversations/`. The small state files (projects, knowledge,
//!   tasks, agents, memories, also the confidential ones…) are copied once a day. Backups older
//!   than [`KEEP_DAYS`] are removed.
//! - **Trash.** Deleting a conversation moves it to `chat/trash/`, where it stays for
//!   [`KEEP_DAYS`] and can be restored.
//! - **Recovery.** A conversation file that cannot be read is replaced by its newest backup; the
//!   damaged file is kept in `chat/quarantine/`.

use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use chrono::{DateTime, Local, NaiveDate, Utc};
use serde::Serialize;

use crate::at_rest;
use crate::error::StoreError;
use crate::store::{chat_dir, valid_id, Conversation};

/// Days a backup or a deleted conversation is kept.
pub const KEEP_DAYS: i64 = 30;

fn backups_dir(config_dir: &Path) -> PathBuf {
    chat_dir(config_dir).join("backups")
}

fn trash_dir(config_dir: &Path) -> PathBuf {
    chat_dir(config_dir).join("trash")
}

fn today() -> String {
    Local::now().format("%Y-%m-%d").to_string()
}

fn conversation_file(config_dir: &Path, id: &str) -> Result<PathBuf, StoreError> {
    if !valid_id(id) {
        return Err(StoreError::InvalidId {
            kind: "conversation",
            id: id.to_string(),
        });
    }
    Ok(chat_dir(config_dir)
        .join("conversations")
        .join(format!("{id}.json")))
}

fn readable(path: &Path) -> Option<Conversation> {
    serde_json::from_str(&at_rest::read_to_string(path).ok()?).ok()
}

/// The conversation `id` in the trash: `None` when it is not there, an error when it cannot be read.
pub fn deleted(config_dir: &Path, id: &str) -> Option<Result<Conversation, StoreError>> {
    let path = trash_dir(config_dir).join(format!("{id}.json"));
    crate::settings_file::read_json(&path, crate::settings_file::Storage::Sealed).transpose()
}

/// Deletions need the same mode lock and write permission check as saves. The person asked for
/// them, also for a file that is not encrypted where the others are.
fn under_mode<T>(path: &Path, change: impl FnOnce() -> io::Result<T>) -> Result<T, StoreError> {
    at_rest::as_decided(path, &[], |_| change()).map_err(|e| StoreError::write(path, e))
}

fn check_unchanged(path: &Path, expected: &[u8]) -> io::Result<()> {
    if std::fs::read(path)? != expected {
        return Err(io::Error::other(
            "The file changed during backup or recovery.",
        ));
    }
    Ok(())
}

/// Publish only if the source is still the snapshot we inspected. Pass plain
/// bytes (including the marker) through the destination policy. For already
/// sealed bytes, take the same lock and permission check without re-sealing.
fn with_snapshot(
    source: &Path,
    dest: &Path,
    original: &[u8],
    publish: impl FnOnce(&[u8]) -> io::Result<()>,
) -> io::Result<()> {
    let sealed = original.starts_with(at_rest::MAGIC);
    let plain = if sealed { &[] } else { original };
    // What is at `dest` was compared, or is not replaced, where that matters.
    at_rest::as_decided(dest, plain, |stored| {
        check_unchanged(source, original)?;
        publish(if sealed { original } else { stored })
    })
}

fn publish_snapshot(dest: &Path, bytes: &[u8]) -> io::Result<()> {
    let tmp = dest.with_file_name(format!(".backup-{:016x}.tmp", rand::random::<u64>()));
    crate::settings_file::publish_bytes(dest, &tmp, bytes)
}

fn copy_once(source: &Path, dest: &Path) -> io::Result<()> {
    // A copy is encrypted: it would pass for one that Cortex saved.
    at_rest::check(source)?;
    // Conversion can change the representation before we acquire the lock.
    // Retry with the new bytes rather than losing today's first backup.
    let original = std::fs::read(source)?;
    let publish = |bytes: &[u8]| {
        if dest.try_exists()? {
            return Ok(());
        }
        publish_snapshot(dest, bytes)
    };
    if let Err(e) = with_snapshot(source, dest, &original, publish) {
        let current = std::fs::read(source)?;
        if current == original {
            return Err(e);
        }
        with_snapshot(source, dest, &current, publish)?;
    }
    Ok(())
}

/// Both paths have the same policy. If conversion stopped halfway, finish
/// sealing the source before renaming it, so a failed move leaves it intact.
fn move_snapshot(source: &Path, dest: &Path, original: &[u8], to_trash: bool) -> io::Result<()> {
    with_snapshot(source, dest, original, |stored| {
        if !to_trash && dest.try_exists()? {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        // One that waits for the person goes on waiting where it goes.
        if original != stored && !at_rest::waits(source)? {
            publish_snapshot(source, stored)?;
        }
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::rename(source, dest)?;
        if to_trash {
            // Retention starts at deletion, regardless of the last edit.
            if let Ok(file) = std::fs::File::options().write(true).open(dest) {
                let _ = file.set_modified(SystemTime::now());
            }
        }
        Ok(())
    })
}

/// Called before a conversation file is replaced: keeps today's first copy of it.
pub fn before_overwrite(config_dir: &Path, path: &Path) {
    let Some(name) = path.file_name() else { return };
    if !path.exists() {
        return;
    }
    let dest = backups_dir(config_dir)
        .join(today())
        .join("conversations")
        .join(name);
    if dest.exists() {
        return;
    }
    if let Err(e) = copy_once(path, &dest) {
        log::warn!("could not back up {path:?}: {e}");
    }
}

/// Once a day: copies the state files and removes backups and trash past [`KEEP_DAYS`].
pub fn daily(config_dir: &Path) {
    daily_and(config_dir, true);
}

/// [`daily`]; the deleted conversations past their days stay when `old_chats` may not go yet.
pub fn daily_and(config_dir: &Path, old_chats: bool) {
    let chat = chat_dir(config_dir);
    let state = backups_dir(config_dir).join(today()).join("state");
    // A previous attempt may have stopped halfway through the directory.
    let listed = |folder: &Path| std::fs::read_dir(folder).into_iter().flatten().flatten();
    // The confidential memories and pages are beside the canvases, which have versions instead.
    let kept = listed(&chat.join("canvases")).filter(|entry| {
        entry
            .file_name()
            .to_string_lossy()
            .starts_with("confidential-")
    });
    for entry in listed(&chat).chain(kept) {
        let path = entry.path();
        let dest = state.join(entry.file_name());
        if path.extension().is_some_and(|x| x == "json") && !dest.exists() && path.is_file() {
            if let Err(e) = copy_once(&path, &dest) {
                log::warn!("could not back up {path:?}: {e}");
            }
        }
    }
    if let Err(e) = under_mode(&chat, || {
        prune(config_dir, old_chats);
        Ok(())
    }) {
        log::warn!("could not prune backups and trash: {e}");
    }
    crate::partials::prune_orphans(config_dir);
}

fn prune(config_dir: &Path, old_chats: bool) {
    let cutoff = Local::now().date_naive() - chrono::Duration::days(KEEP_DAYS);
    for entry in std::fs::read_dir(backups_dir(config_dir))
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
    {
        let old = entry
            .file_name()
            .to_str()
            .and_then(|n| NaiveDate::parse_from_str(n, "%Y-%m-%d").ok())
            .is_some_and(|d| d < cutoff);
        if old {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
    if !old_chats {
        return;
    }
    let expired = SystemTime::now() - Duration::from_secs(KEEP_DAYS as u64 * 86_400);
    for entry in std::fs::read_dir(trash_dir(config_dir))
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
    {
        if entry
            .metadata()
            .and_then(|m| m.modified())
            .is_ok_and(|t| t < expired)
        {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// Moves a conversation to the trash. A temporary one is deleted outright.
pub fn trash(config_dir: &Path, id: &str) -> Result<(), StoreError> {
    let path = conversation_file(config_dir, id)?;
    let original = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(StoreError::read(&path, e)),
    };
    // A concurrent save can change whether the file should be deleted outright.
    // Check the same snapshot again under the lock before either operation.
    let conversation = match at_rest::read(&path) {
        Ok(bytes) => serde_json::from_slice::<Conversation>(&bytes).ok(),
        Err(e) if e.kind() == io::ErrorKind::InvalidData => None,
        Err(e) => return Err(StoreError::read(&path, e)),
    };
    if conversation.is_some_and(|c| c.temporary) {
        under_mode(&path, || {
            check_unchanged(&path, &original)?;
            std::fs::remove_file(&path)
        })?;
        crate::partials::clear(config_dir, id);
        return Ok(());
    }
    let dest = trash_dir(config_dir).join(format!("{id}.json"));
    move_snapshot(&path, &dest, &original, true).map_err(|e| StoreError::write(&dest, e))?;
    // History has its own lock and writes through at_rest.
    crate::activity_days::forget_chat(config_dir, id);
    Ok(())
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct TrashItem {
    pub id: String,
    pub title: String,
    pub deleted_at: DateTime<Utc>,
    #[cfg_attr(feature = "typescript", ts(type = "number"))]
    pub days_left: i64,
}

/// Deleted conversations, newest first.
pub fn list_trash(config_dir: &Path) -> Vec<TrashItem> {
    let mut out: Vec<TrashItem> = std::fs::read_dir(trash_dir(config_dir))
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let id = entry.path().file_stem()?.to_str()?.to_string();
            let deleted_at: DateTime<Utc> = entry.metadata().ok()?.modified().ok()?.into();
            let title = readable(&entry.path())
                .map(|c| c.title)
                .filter(|t| !t.is_empty())
                .unwrap_or_else(|| "Untitled".into());
            let days_left = (KEEP_DAYS - (Utc::now() - deleted_at).num_days()).max(0);
            Some(TrashItem {
                id,
                title,
                deleted_at,
                days_left,
            })
        })
        .collect();
    out.sort_by_key(|a| std::cmp::Reverse(a.deleted_at));
    out
}

/// Puts a deleted conversation back.
pub fn restore(config_dir: &Path, id: &str) -> Result<(), StoreError> {
    let dest = conversation_file(config_dir, id)?;
    let from = trash_dir(config_dir).join(format!("{id}.json"));
    std::fs::read(&from)
        .and_then(|bytes| at_rest::check(&from).map(|()| bytes))
        .and_then(|bytes| move_snapshot(&from, &dest, &bytes, false))
        .map_err(|e| match e.kind() {
            io::ErrorKind::AlreadyExists => StoreError::Exists {
                kind: "conversation",
                id: id.to_string(),
            },
            io::ErrorKind::NotFound => StoreError::NotFound {
                kind: "conversation in the trash",
                id: id.to_string(),
            },
            _ => StoreError::write(&dest, e),
        })
}

/// Deletes one conversation from the trash for good, or all of them.
pub fn delete_forever(config_dir: &Path, id: Option<&str>) -> Result<(), StoreError> {
    remove_from_trash(config_dir, id)?;
    crate::partials::prune_orphans(config_dir);
    Ok(())
}

fn remove_from_trash(config_dir: &Path, id: Option<&str>) -> Result<(), StoreError> {
    match id {
        Some(id) => {
            conversation_file(config_dir, id)?;
            let path = trash_dir(config_dir).join(format!("{id}.json"));
            under_mode(&path, || std::fs::remove_file(&path))
        }
        None => {
            let dir = trash_dir(config_dir);
            under_mode(&dir, || match std::fs::remove_dir_all(&dir) {
                Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
                result => result,
            })
        }
    }
}

/// The newest readable backup of a conversation: its date and file.
pub fn latest_backup(config_dir: &Path, id: &str) -> Option<(String, PathBuf)> {
    let mut days: Vec<String> = std::fs::read_dir(backups_dir(config_dir))
        .ok()?
        .filter_map(Result::ok)
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    days.sort();
    days.into_iter().rev().find_map(|day| {
        let path = backups_dir(config_dir)
            .join(&day)
            .join("conversations")
            .join(format!("{id}.json"));
        readable(&path).map(|_| (day, path))
    })
}

/// Replaces a damaged conversation with its newest backup; returns the backup's date.
pub fn recover(config_dir: &Path, id: &str) -> Result<String, StoreError> {
    let path = conversation_file(config_dir, id)?;
    // latest_backup skips unreadable files. Distinguish a locked profile from
    // an empty backup history before looking for a candidate.
    under_mode(&path, || Ok(()))?;
    let (day, backup) = latest_backup(config_dir, id).ok_or_else(|| StoreError::NotFound {
        kind: "backup of conversation",
        id: id.to_string(),
    })?;
    let replacement = std::fs::read(&backup).map_err(|e| StoreError::read(&backup, e))?;
    // Validate the selected backup again before quarantine. Publication will
    // compare the stored bytes under the lock in case it changes meanwhile.
    serde_json::from_slice::<Conversation>(
        &at_rest::read(&backup).map_err(|e| StoreError::read(&backup, e))?,
    )
    .map_err(|source| StoreError::Parse {
        path: backup.clone(),
        source,
    })?;
    // Keep the live file in place until both copies are ready. Even a damaged
    // or truncated header must not leave plaintext in quarantine.
    let original = if path.try_exists().map_err(|e| StoreError::read(&path, e))? {
        let damaged = chat_dir(config_dir)
            .join("quarantine")
            .join(format!("{id}-{}.json", Utc::now().format("%Y%m%d%H%M%S%f")));
        let original = std::fs::read(&path).map_err(|e| StoreError::read(&path, e))?;
        with_snapshot(&path, &damaged, &original, |bytes| {
            publish_snapshot(&damaged, bytes)
        })
        .map_err(|e| StoreError::write(&damaged, e))?;
        Some(original)
    } else {
        None
    };
    with_snapshot(&backup, &path, &replacement, |bytes| {
        if let Some(expected) = &original {
            check_unchanged(&path, expected)?;
        } else if path.try_exists()? {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        publish_snapshot(&path, bytes)
    })
    .map_err(|e| StoreError::write(&path, e))?;
    Ok(day)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct Damaged {
    pub id: String,
    /// The date of the newest backup that can replace it.
    pub backup: Option<String>,
}

/// How the stored data is doing, for Settings.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(
    feature = "typescript",
    derive(ts_rs::TS),
    ts(export, rename = "StorageHealth")
)]
pub struct Health {
    pub conversations: usize,
    pub damaged: Vec<Damaged>,
    pub trash: usize,
    /// Days that have a backup.
    pub backup_days: usize,
    pub newest_backup: Option<String>,
    /// Bytes under `chat/`, backups included.
    #[cfg_attr(feature = "typescript", ts(type = "number"))]
    pub bytes: u64,
    #[cfg_attr(feature = "typescript", ts(type = "number"))]
    pub keep_days: i64,
}

pub fn health(config_dir: &Path) -> Health {
    let mut days: Vec<String> = std::fs::read_dir(backups_dir(config_dir))
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    days.sort();
    let bytes = walkdir::WalkDir::new(chat_dir(config_dir))
        .into_iter()
        .filter_map(Result::ok)
        .filter_map(|e| e.metadata().ok())
        .filter(|m| m.is_file())
        .map(|m| m.len())
        .sum();
    Health {
        conversations: crate::index::list(config_dir).len(),
        damaged: crate::index::damaged(config_dir)
            .into_iter()
            .map(|id| Damaged {
                backup: latest_backup(config_dir, &id).map(|(day, _)| day),
                id,
            })
            .collect(),
        trash: list_trash(config_dir).len(),
        backup_days: days.len(),
        newest_backup: days.last().cloned(),
        bytes,
        keep_days: KEEP_DAYS,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{delete_conversation, load_conversation, save_conversation};

    const ID: &str = "11111111-1111-4111-8111-111111111111";

    #[test]
    fn backups_keep_one_layer_and_follow_profile_changes() {
        // The key cache is process-wide. Leave other test profiles alone.
        if std::env::var_os("CORTEX_BACKUP_TEST_CHILD").is_none() {
            assert!(std::process::Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "backup::tests::backups_keep_one_layer_and_follow_profile_changes"
                ])
                .env("CORTEX_BACKUP_TEST_CHILD", "1")
                .status()
                .unwrap()
                .success());
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let key = [29; 32];
        at_rest::enable_with(root, key).unwrap();
        let path = conversation_file(root, ID).unwrap();
        let mut c = Conversation::new(ID.into(), None, None);
        c.title = "First".into();
        save_conversation(root, &c).unwrap();
        let original = std::fs::read(&path).unwrap();
        assert!(original.starts_with(at_rest::MAGIC));
        c.title = "Second".into();
        save_conversation(root, &c).unwrap();
        let (_, backup) = latest_backup(root, ID).unwrap();
        assert_eq!(std::fs::read(&backup).unwrap(), original);

        let projects = chat_dir(root).join("projects.json");
        at_rest::write(&projects, "[]").unwrap();
        daily(root);
        let state = backups_dir(root).join(today()).join("state");
        assert_eq!(
            std::fs::read(state.join("projects.json")).unwrap(),
            std::fs::read(&projects).unwrap()
        );
        assert!(std::fs::read(state.join("encryption.json"))
            .unwrap()
            .starts_with(at_rest::MAGIC));
        // From here to the next start, a conversion that was interrupted.
        let mark = chat_dir(root).join("encryption.json");
        std::fs::write(&mark, r#"{"enabled":true,"finished":false}"#).unwrap();
        let legacy = chat_dir(root).join("legacy.json");
        std::fs::write(&legacy, "[2]").unwrap();
        daily(root);
        let copy = state.join("legacy.json");
        assert!(std::fs::read(&copy).unwrap().starts_with(at_rest::MAGIC));
        assert_eq!(at_rest::read(copy).unwrap(), b"[2]");

        // An interrupted conversion can leave a plain conversation in an
        // enabled profile. The move itself must finish sealing it.
        let current = at_rest::read(&path).unwrap();
        std::fs::write(&path, &current).unwrap();
        trash(root, ID).unwrap();
        let deleted = trash_dir(root).join(format!("{ID}.json"));
        assert!(std::fs::read(&deleted).unwrap().starts_with(at_rest::MAGIC));
        assert_eq!(at_rest::read(&deleted).unwrap(), current);
        at_rest::unlock(root.to_owned(), None);
        assert!(restore(root, ID).unwrap_err().is_locked());
        assert!(delete_forever(root, None).unwrap_err().is_locked());
        assert!(delete_forever(root, Some(ID)).unwrap_err().is_locked());
        assert!(recover(root, ID).unwrap_err().is_locked());
        let old = backups_dir(root).join("2020-01-01");
        std::fs::create_dir_all(&old).unwrap();
        daily(root);
        assert!(old.exists());
        assert!(!path.exists());
        assert_eq!(std::fs::read(&backup).unwrap(), original);
        at_rest::unlock(root.to_owned(), Some(key));
        restore(root, ID).unwrap();
        std::fs::write(&path, b"{broken").unwrap();
        recover(root, ID).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), original);
        assert_eq!(readable(&path).unwrap().title, "First");
        let damaged = std::fs::read_dir(chat_dir(root).join("quarantine"))
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        assert!(std::fs::read(&damaged).unwrap().starts_with(at_rest::MAGIC));
        assert_eq!(at_rest::read(damaged).unwrap(), b"{broken");

        // A plain chat that came after the conversion: deleted as it is, back only once accepted.
        std::fs::write(&path, &current).unwrap();
        assert_eq!(crate::index::damaged(root), [ID]);
        trash(root, ID).unwrap();
        assert_eq!(std::fs::read(&deleted).unwrap(), current);
        assert!(restore(root, ID).is_err() && !path.exists());
        at_rest::accept(root, &[format!("chat/trash/{ID}.json")]).unwrap();
        restore(root, ID).unwrap();
        assert_eq!(readable(&path).unwrap().title, "Second");
        at_rest::write(&path, at_rest::read(&backup).unwrap()).unwrap();

        at_rest::disable_and_hold(root).unwrap();
        trash(root, ID).unwrap();
        restore(root, ID).unwrap();
        assert_eq!(
            std::fs::read(&path).unwrap(),
            std::fs::read(&backup).unwrap()
        );
        assert!(!std::fs::read(&path).unwrap().starts_with(at_rest::MAGIC));
        at_rest::write(&projects, "[1]").unwrap();
        let copy = state.join("plain.json");
        copy_once(&projects, &copy).unwrap();
        assert_eq!(std::fs::read(copy).unwrap(), b"[1]");
    }

    #[test]
    fn snapshot_holds_the_profile_lock_until_after_rename() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        at_rest::unlock(root.to_owned(), None);
        let source = chat_dir(root).join("projects.json");
        let dest = backups_dir(root).join("projects.json");
        at_rest::write(&source, "[]").unwrap();
        let probe = std::fs::File::options()
            .read(true)
            .write(true)
            .open(root.join(".at-rest-mode.lock"))
            .unwrap();
        with_snapshot(&source, &dest, b"[]", |bytes| {
            assert!(matches!(
                probe.try_lock(),
                Err(std::fs::TryLockError::WouldBlock)
            ));
            publish_snapshot(&dest, bytes)?;
            assert!(matches!(
                probe.try_lock(),
                Err(std::fs::TryLockError::WouldBlock)
            ));
            Ok(())
        })
        .unwrap();
        probe.try_lock().unwrap();
        assert_eq!(std::fs::read(dest).unwrap(), b"[]");
    }

    #[test]
    fn a_changed_source_is_never_moved_or_overwritten() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("conversation.json");
        let dest = dir.path().join("trash.json");
        std::fs::write(&source, b"new save").unwrap();
        assert!(move_snapshot(&source, &dest, b"old save", true).is_err());
        assert!(!dest.exists());
        std::fs::write(&dest, b"existing conversation").unwrap();
        assert_eq!(
            move_snapshot(&source, &dest, b"new save", false)
                .unwrap_err()
                .kind(),
            io::ErrorKind::AlreadyExists
        );
        assert_eq!(std::fs::read(&source).unwrap(), b"new save");
        assert_eq!(std::fs::read(&dest).unwrap(), b"existing conversation");
    }

    #[test]
    fn backs_up_trashes_restores_and_recovers() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = Conversation::new(ID.into(), None, None);
        c.title = "First".into();
        save_conversation(dir.path(), &c).unwrap();
        // Nothing to back up on the first save; the second keeps the earlier version.
        assert!(latest_backup(dir.path(), ID).is_none());
        c.title = "Second".into();
        save_conversation(dir.path(), &c).unwrap();
        c.title = "Third".into();
        save_conversation(dir.path(), &c).unwrap();
        let (day, backup) = latest_backup(dir.path(), ID).unwrap();
        assert_eq!(day, today());
        assert_eq!(readable(&backup).unwrap().title, "First");

        // Deleting moves it to the trash; restoring brings it back.
        delete_conversation(dir.path(), ID).unwrap();
        assert!(load_conversation(dir.path(), ID).is_err());
        let trash = list_trash(dir.path());
        assert_eq!(
            (trash.len(), trash[0].title.as_str(), trash[0].days_left),
            (1, "Third", KEEP_DAYS)
        );
        restore(dir.path(), ID).unwrap();
        assert_eq!(load_conversation(dir.path(), ID).unwrap().title, "Third");
        assert!(list_trash(dir.path()).is_empty() && restore(dir.path(), ID).is_err());

        // A damaged file is replaced by the backup and kept in quarantine.
        crate::at_rest::write(conversation_file(dir.path(), ID).unwrap(), "{ broken").unwrap();
        let health = health(dir.path());
        assert_eq!(health.damaged.len(), 1);
        assert_eq!(health.damaged[0].backup.as_deref(), Some(today().as_str()));
        assert_eq!(recover(dir.path(), ID).unwrap(), today());
        assert_eq!(load_conversation(dir.path(), ID).unwrap().title, "First");
        assert_eq!(
            std::fs::read_dir(chat_dir(dir.path()).join("quarantine"))
                .unwrap()
                .count(),
            1
        );

        // A temporary conversation is deleted outright.
        let mut temp = Conversation::new("22222222-2222-4222-8222-222222222222".into(), None, None);
        temp.temporary = true;
        save_conversation(dir.path(), &temp).unwrap();
        delete_conversation(dir.path(), &temp.id).unwrap();
        assert!(list_trash(dir.path()).is_empty());

        // State files are copied once a day; old backups and trash go.
        crate::at_rest::write(chat_dir(dir.path()).join("projects.json"), "[]").unwrap();
        std::fs::create_dir_all(backups_dir(dir.path()).join("2020-01-01/conversations")).unwrap();
        daily(dir.path());
        assert!(backups_dir(dir.path())
            .join(today())
            .join("state/projects.json")
            .exists());
        assert!(!backups_dir(dir.path()).join("2020-01-01").exists());
        delete_forever(dir.path(), None).unwrap();
    }
}
