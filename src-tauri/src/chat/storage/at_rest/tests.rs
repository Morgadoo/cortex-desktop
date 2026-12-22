use super::*;
use crate::chat::audit::{self, Entry, Kind, Outcome};
use crate::tools::auth::{DeniedSecrets, InMemorySecrets};

fn receipt(root: &Path) -> Result<(), StoreError> {
    audit::receipt(
        root,
        Entry::new(Kind::Egress, Outcome::Approved, "", "image_generation"),
    )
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

        // A retry with the original key restores the old chain and permits new receipts.
        let recovered = load_or_create(root, store.as_ref()).await.unwrap();
        unlock(root.to_path_buf(), Some(recovered));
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
