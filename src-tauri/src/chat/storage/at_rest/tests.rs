use super::*;
use crate::chat::audit::{self, Entry, Kind, Outcome};
use crate::tools::auth::{DeniedSecrets, InMemorySecrets, Secrets};

tokio::task_local! {
    pub(super) static RETRY_STORE: Secrets;
}

// Secret Service can report no entry, then fail to save because there is no
// default collection yet. A later request sees the newly unlocked collection.
struct MissingDefault;

#[async_trait::async_trait]
impl SecretStore for MissingDefault {
    async fn load(&self, _: &str) -> Result<Option<String>, String> {
        Ok(None)
    }

    async fn store(&self, _: &str, _: &str) -> Result<(), String> {
        Err("could not store secret: Secret Service: no result found".into())
    }

    async fn delete(&self, _: &str) -> Result<(), String> {
        panic!("recovery must never delete a key")
    }
}

fn receipt(root: &Path) -> Result<(), StoreError> {
    audit::receipt(
        root,
        Entry::new(Kind::Egress, Outcome::Approved, "", "image_generation"),
    )
}

#[tokio::test]
async fn at_rest_retries_after_default_collection_appears_once() {
    if !audit::isolated("at_rest_retries_after_default_collection_appears_once") {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let failed = load_or_create(root, &MissingDefault).await;
    assert!(matches!(&failed, Err(StoreError::Keychain(e)) if e.ends_with("no result found")));
    remain_locked(root, &failed.unwrap_err());
    assert_eq!(lock_reason(root), Some(LockReason::DefaultMissing));
    assert!(!status(root).locked);
    // Local chats and provider settings do not wait for a keychain; the cause stays current.
    let missing: Secrets = std::sync::Arc::new(MissingDefault);
    for (store, reason) in [
        (DeniedSecrets::shared(), LockReason::Unavailable),
        (missing, LockReason::DefaultMissing),
    ] {
        let ready = RETRY_STORE.scope(store, ready_to_write(root)).await;
        assert_eq!(ready, Ok(()));
        assert_eq!(lock_reason(root), Some(reason));
    }
    let blob = root.join("chat/artifact-store/blob");
    std::fs::create_dir_all(blob.parent().unwrap()).unwrap();
    assert!(write(&blob, "artifact").is_err());
    assert!(receipt(root).is_err());
    assert!(matches!(
        RETRY_STORE.scope(DeniedSecrets::shared(), retry_locked_storage(root)).await,
        Err(StoreError::Keychain(e)) if e == "secure storage is unavailable"
    ));
    assert!(held_key_for(root).is_none());

    // Both requests start locked. Only the first to acquire the lock may create a key.
    let a = InMemorySecrets::empty();
    let b = InMemorySecrets::empty();
    let (first, second) = tokio::join!(
        RETRY_STORE.scope(a.clone(), retry_locked_storage(root)),
        RETRY_STORE.scope(b.clone(), retry_locked_storage(root)),
    );
    first.unwrap();
    second.unwrap();
    let key = held_key_for(root).unwrap();
    let entries = [
        a.load(KEY_NAME).await.unwrap(),
        b.load(KEY_NAME).await.unwrap(),
    ];
    assert!(entries.into_iter().flatten().eq([key_hex(&key)]));
    assert!(!marker(root).enabled);
    write(&blob, "artifact").unwrap();
    assert!(std::fs::read(&blob).unwrap().starts_with(MAGIC));
    assert_eq!(read_to_string(&blob).unwrap(), "artifact");
    receipt(root).unwrap();
    assert!(audit::verify(root).ok);
    let notes = root.join("chat/notes");
    write(&notes, "ordinary").unwrap();
    assert_eq!(std::fs::read_to_string(notes).unwrap(), "ordinary");
}

#[tokio::test]
async fn at_rest_retry_skips_unknown_open_and_other_profiles() {
    if !audit::isolated("at_rest_retry_skips_unknown_open_and_other_profiles") {
        return;
    }
    let a = tempfile::tempdir().unwrap();
    let b = tempfile::tempdir().unwrap();
    let fixture = b.path().join("uninitialized");
    unlock(a.path().to_owned(), None);
    retry_locked_storage(&fixture).await.unwrap();
    assert!(!fixture.exists());
    let key = new_key();
    hold(b.path(), key);
    retry_locked_storage(b.path()).await.unwrap();
    retry_locked_storage(a.path()).await.unwrap();
    assert!(held_key_for(b.path()) == Some(key));
    assert!(held_key_for(a.path()).is_none());
    assert!(!a.path().join(".at-rest-key.lock").exists());
}

#[tokio::test]
async fn at_rest_key_loss_and_retry_preserve_receipts_in_both_modes() {
    if !audit::isolated("at_rest_key_loss_and_retry_preserve_receipts_in_both_modes") {
        return;
    }
    for enabled in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let key = new_key();
        let store = InMemorySecrets::with(&[(KEY_NAME, &key_hex(&key))]);
        if enabled {
            enable_with(root, key).unwrap();
        } else {
            unlock(root.to_path_buf(), Some(key));
        }
        receipt(root).unwrap();
        let head = root.join("chat/audit/head.json");
        let sealed = std::fs::read(&head).unwrap();
        assert!(sealed.starts_with(MAGIC));

        let failed = load_or_create(root, &DeniedSecrets).await;
        assert!(matches!(failed, Err(StoreError::Keychain(_))));
        unlock(root.to_path_buf(), failed.ok());
        assert!(held_key().is_none());
        assert!(!is_unlocked());
        assert_eq!(status(root).locked, enabled);
        assert_eq!(
            read(&head).unwrap_err().kind(),
            std::io::ErrorKind::PermissionDenied
        );
        assert!(open_bytes(sealed.clone()).is_err());
        assert!(write(&head, "replacement").is_err());
        assert!(seal_for(&root.join("chat/artifact-store/test"), b"test").is_err());
        assert_eq!(write(root.join("chat/notes"), "notes").is_err(), enabled);
        assert!(receipt(root).is_err());
        assert!(disable(root).await.is_err());
        assert!(enable_from(root, &DeniedSecrets).await.is_err());
        let missing = InMemorySecrets::empty();
        assert!(enable_from(root, missing.as_ref())
            .await
            .unwrap_err()
            .is_locked());
        assert!(missing.load(KEY_NAME).await.unwrap().is_none());
        assert_eq!(marker(root).enabled, enabled);
        assert_eq!(std::fs::read(&head).unwrap(), sealed);

        // A missing or wrong key must leave the sealed chain untouched.
        assert!(RETRY_STORE
            .scope(missing.clone(), retry_locked_storage(root))
            .await
            .unwrap_err()
            .is_locked());
        assert!(missing.load(KEY_NAME).await.unwrap().is_none());
        let wrong = InMemorySecrets::with(&[(KEY_NAME, &key_hex(&new_key()))]);
        assert!(RETRY_STORE
            .scope(wrong, retry_locked_storage(root))
            .await
            .unwrap_err()
            .is_locked());
        assert!(held_key_for(root).is_none());
        assert!(receipt(root).is_err());
        assert_eq!(std::fs::read(&head).unwrap(), sealed);

        // A retry with the original key restores the old chain and permits new receipts.
        RETRY_STORE
            .scope(store.clone(), retry_locked_storage(root))
            .await
            .unwrap();
        assert!(held_key_for(root) == Some(key));
        assert_eq!(marker(root).enabled, enabled);
        assert_eq!(is_unlocked_for(root), enabled);
        assert_eq!(audit::verify(root).entries, 1);
        receipt(root).unwrap();
        unlock(root.to_path_buf(), None);
        enable_from(root, store.as_ref()).await.unwrap();
        assert!(is_unlocked_for(root));
        assert!(held_key_for(root) == Some(key));
        assert!(store.load(KEY_NAME).await.unwrap() == Some(key_hex(&key)));
        receipt(root).unwrap();
        let verified = audit::verify(root);
        assert!(verified.ok && verified.entries == 3, "{verified:?}");
    }
}

#[tokio::test]
async fn at_rest_locks_and_key_retries_are_profile_specific() {
    if !audit::isolated("at_rest_locks_and_key_retries_are_profile_specific") {
        return;
    }
    let a = tempfile::tempdir().unwrap();
    let b = tempfile::tempdir().unwrap();
    let key = new_key();
    enable_with(a.path(), key).unwrap();
    receipt(a.path()).unwrap();
    unlock(b.path().to_path_buf(), None);
    assert!(enable_from(b.path(), &DeniedSecrets).await.is_err());
    assert!(disable(b.path()).await.is_err());
    assert!(held_key_for(b.path()).is_none());
    assert!(!marker(b.path()).enabled);
    assert!(held_key_for(a.path()) == Some(key));
    assert!(!status(a.path()).locked);
    receipt(a.path()).unwrap();
    unlock(a.path().to_path_buf(), None);
    unlock(a.path().to_path_buf(), Some(key));
    assert!(seal_for(&b.path().join("chat/audit/head.json"), b"{}").is_err());
    assert!(audit::verify(a.path()).ok);

    // Even if the marker disappears, a missing key must not expose sealed chat files to writes.
    let notes = a.path().join("chat/notes");
    write(&notes, "original").unwrap();
    std::fs::remove_file(a.path().join("chat/encryption.json")).unwrap();
    unlock(a.path().to_path_buf(), None);
    assert!(write(&notes, "replacement").is_err());
    let missing = InMemorySecrets::empty();
    assert!(enable_from(a.path(), missing.as_ref()).await.is_err());
    assert!(missing.load(KEY_NAME).await.unwrap().is_none());
    assert!(std::fs::read(notes).unwrap().starts_with(MAGIC));
}

#[tokio::test]
async fn at_rest_recovers_missing_marker_with_original_key() {
    if !audit::isolated("at_rest_recovers_missing_marker_with_original_key") {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let key = new_key();
    let store = InMemorySecrets::with(&[(KEY_NAME, &key_hex(&key))]);
    let marker_path = root.join("chat/encryption.json");
    let notes = root.join("chat/notes");
    let other = root.join("chat/more-notes");

    // The audit log alone is normal with the switch off.
    unlock(root.to_path_buf(), Some(key));
    receipt(root).unwrap();
    std::fs::remove_file(&marker_path).unwrap();
    unlock(root.to_path_buf(), Some(key));
    assert!(!marker(root).enabled);
    write(&notes, "initial").unwrap();
    assert_eq!(std::fs::read_to_string(&notes).unwrap(), "initial");

    enable_from(root, store.as_ref()).await.unwrap();
    let original = std::fs::read(&notes).unwrap();
    assert!(original.starts_with(MAGIC));
    std::fs::remove_file(&marker_path).unwrap();
    let recovered = load_or_create(root, store.as_ref()).await.unwrap();
    unlock(root.to_path_buf(), Some(recovered));
    assert!(is_unlocked_for(root));
    assert_eq!(std::fs::read(&notes).unwrap(), original);
    assert_eq!(read_to_string(&notes).unwrap(), "initial");
    for path in [&notes, &other] {
        write(path, "private").unwrap();
        assert!(std::fs::read(path).unwrap().starts_with(MAGIC));
        assert_eq!(read_to_string(path).unwrap(), "private");
    }
    receipt(root).unwrap();
    assert!(audit::verify(root).ok);
    assert_eq!(audit::verify(root).entries, 2);

    assert_eq!(disable(root).await.unwrap(), 2);
    assert_eq!(std::fs::read_to_string(&notes).unwrap(), "private");
    assert!(held_key_for(root) == Some(key));
    receipt(root).unwrap();
    assert_eq!(audit::verify(root).entries, 3);
    enable_from(root, store.as_ref()).await.unwrap();

    // A malformed or incomplete marker cannot silently opt out either.
    std::fs::write(&marker_path, "{}").unwrap();
    assert!(write(&notes, "unsafe").is_err());
    unlock(root.to_path_buf(), Some(recovered));
    assert!(status(root).locked);
    assert!(write(&other, "unsafe").is_err());
    assert!(std::fs::read(other).unwrap().starts_with(MAGIC));
}

#[tokio::test]
async fn at_rest_creates_a_key_only_for_an_unsealed_profile() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let store = InMemorySecrets::empty();
    let first = load_or_create(root, store.as_ref()).await.unwrap();
    assert!(load_or_create(root, store.as_ref()).await.unwrap() == first);
    let invalid = format!("{}x", key_hex(&first));
    store.store(KEY_NAME, &invalid).await.unwrap();
    assert!(load_or_create(root, store.as_ref())
        .await
        .unwrap_err()
        .is_locked());
    assert!(store.load(KEY_NAME).await.unwrap() == Some(invalid));
    store.delete(KEY_NAME).await.unwrap();
    let artifacts = root.join("chat/artifact-store");
    std::fs::create_dir_all(&artifacts).unwrap();
    std::fs::write(artifacts.join("blob"), MAGIC).unwrap();
    assert!(load_or_create(root, store.as_ref())
        .await
        .unwrap_err()
        .is_locked());
    assert!(store.load(KEY_NAME).await.unwrap().is_none());
    std::fs::remove_dir_all(artifacts).unwrap();
    std::fs::write(root.join("chat/encryption.json"), "invalid").unwrap();
    assert!(load_or_create(root, store.as_ref()).await.is_err());
    assert!(store.load(KEY_NAME).await.unwrap().is_none());
}

#[test]
fn at_rest_startup_leaves_the_audit_writers_temporary_file_alone() {
    use std::io::Write as _;
    if !audit::isolated("at_rest_startup_leaves_the_audit_writers_temporary_file_alone") {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let audit_dir = root.join("chat/audit");
    std::fs::create_dir_all(&audit_dir).unwrap();
    let key = new_key();
    let mut pending = tempfile::NamedTempFile::new_in(&audit_dir).unwrap();
    hold(root, key);
    assert!(std::fs::read(pending.path()).unwrap().is_empty());
    enable_with(root, key).unwrap();
    assert!(std::fs::read(pending.path()).unwrap().is_empty());
    let target = audit_dir.join("head.json");
    let bytes = seal_for(&target, b"receipt").unwrap();
    pending.write_all(&bytes).unwrap();
    pending.persist(&target).unwrap();
    assert_eq!(std::fs::read(&target).unwrap(), bytes);
    assert_eq!(read_to_string(&target).unwrap(), "receipt");
}

/// Every file under the profile's `chat/`, with its bytes.
fn files(root: &Path) -> std::collections::BTreeMap<std::path::PathBuf, Vec<u8>> {
    walkdir::WalkDir::new(root.join("chat"))
        .into_iter()
        .map(|e| e.unwrap().into_path())
        .filter(|p| p.is_file())
        .map(|p| (p.clone(), std::fs::read(p).unwrap()))
        .collect()
}

#[test]
fn at_rest_key_loss_stops_the_deletions_that_run_by_themselves() {
    if !audit::isolated("at_rest_key_loss_stops_the_deletions_that_run_by_themselves") {
        return;
    }
    use crate::chat::embeddings::space;
    use crate::chat::store::{self, Conversation};
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    enable_with(root, new_key()).unwrap();
    let id = "11111111-1111-4111-8111-111111111111";
    let mut chat = Conversation::new(id.into(), None, None);
    chat.title = "Trip to Porto".into();
    store::save_conversation(root, &chat).unwrap();
    assert_eq!(store::list_conversations(root).len(), 1);
    space::settle(root, "first", 3).unwrap();
    let vectors = root.join("chat/index/project-vectors");
    std::fs::create_dir_all(&vectors).unwrap();
    write(vectors.join("kept.json"), "[]").unwrap();

    unlock(root.to_path_buf(), None);
    // The list looks at the chat again, and now cannot open it.
    let file = root.join(format!("chat/conversations/{id}.json"));
    let later = std::time::SystemTime::now() + std::time::Duration::from_secs(5);
    let opened = std::fs::File::options().write(true).open(file).unwrap();
    opened.set_modified(later).unwrap();
    drop(opened);
    let before = files(root);
    assert!(before.keys().any(|p| p.ends_with(format!("text/{id}.txt"))));

    store::list_conversations(root);
    assert!(space::settle(root, "second", 4).is_err());
    crate::chat::backup::daily(root);
    store::purge_temporary(root, &Default::default());

    assert_eq!(files(root), before);
}
