//! Conversation trash and temporary chat cleanup.

use super::*;

/// Deletes the temporary conversations a previous session left behind, except those in `keep`:
/// the conversations of runs still going in another process (a `cortex-desktop -p` started
/// before the app opened), which would otherwise lose their conversation mid-run.
pub fn purge_temporary(config_dir: &Path, keep: &std::collections::HashSet<String>) {
    let entries = std::fs::read_dir(conversations_dir(config_dir));
    for entry in entries.into_iter().flatten().filter_map(Result::ok) {
        let left = read_json::<Conversation>(&entry.path())
            .filter(|c| c.temporary && !keep.contains(&c.id));
        if left.is_some() {
            // Its unfinished reply, which versions before this one kept, goes as an orphan.
            let _ = crate::at_rest::remove_file(&entry.path());
        }
    }
    crate::partials::prune_orphans(config_dir);
}

/// Whether the conversation `id` is not there any more, in the trash or removed.
pub fn is_gone(config_dir: &Path, id: &str) -> bool {
    conversation_path(config_dir, id).is_ok_and(|path| matches!(path.try_exists(), Ok(false)))
}

/// Deleting moves the conversation to the trash, where it stays for 30 days.
pub fn delete_conversation(config_dir: &Path, id: &str) -> Result<(), StoreError> {
    crate::backup::trash(config_dir, id)?;
    after_delete(config_dir, id);
    Ok(())
}

/// Sync already excluded temporary chats. Validate its original snapshot under
/// the same lock as the move; backup::trash would take a new snapshot and lock.
pub fn trash_synced_conversation(
    config_dir: &Path,
    id: &str,
    check: impl FnOnce(&Path) -> std::io::Result<()>,
) -> Result<(), StoreError> {
    let source = conversation_path(config_dir, id)?;
    let dest = chat_dir(config_dir)
        .join("trash")
        .join(format!("{id}.json"));
    let original = std::fs::read(&source).map_err(|e| StoreError::read(&source, e))?;
    let sealed = original.starts_with(crate::at_rest::MAGIC);
    let plain = if sealed { &[][..] } else { original.as_slice() };
    crate::at_rest::with_stored_bytes(&dest, plain, |stored| {
        check(&source)?;
        if std::fs::read(&source)? != original {
            return Err(std::io::Error::other(
                "The conversation changed during sync.",
            ));
        }
        // Finish a partial conversion before moving a still-plain chat.
        if !sealed && stored != original {
            let tmp = source.with_file_name(format!(".trash-{:016x}.tmp", rand::random::<u64>()));
            settings_file::publish_bytes(&source, &tmp, stored)?;
        }
        std::fs::create_dir_all(chat_dir(config_dir).join("trash"))?;
        std::fs::rename(&source, &dest)?;
        if let Ok(file) = std::fs::File::options().write(true).open(&dest) {
            let _ = file.set_modified(std::time::SystemTime::now());
        }
        Ok(())
    })
    .map_err(|e| StoreError::write(&dest, e))?;
    crate::activity_days::forget_chat(config_dir, id);
    after_delete(config_dir, id);
    Ok(())
}

fn after_delete(config_dir: &Path, id: &str) {
    crate::index::deleted(config_dir, id);
    if let Err(e) = chat_groups::catalogue(config_dir, None) {
        log::warn!("group cleanup will retry next time: {e}");
    }
}
