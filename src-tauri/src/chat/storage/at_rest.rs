//! Encryption at rest, from the app's side: the core (sealing, reading, writing, converting the
//! folder) is `cortex_store::at_rest`, re-exported here; this module adds what needs the
//! keychain: keeping the key, turning encryption on and off, and unlocking at start.
//!
//! The key exists whether or not the switch is on: the artifact store is sealed with it by
//! default (decision B5), so it is made and kept in the keychain at the first start, and turning
//! the switch off keeps it.

use crate::support::error::StoreError;
use crate::tools::auth::SecretStore;
use std::path::Path;

pub use cortex_store::at_rest::*;

/// Retry the original keychain entry when startup could not open this profile.
pub(in crate::chat) async fn retry_locked_storage(config_dir: &Path) -> Result<(), StoreError> {
    if !can_retry_unlock(config_dir) {
        return Ok(());
    }
    let profile = profile_lock(config_dir).await?;
    if !can_retry_unlock(config_dir) {
        return Ok(());
    }

    #[cfg(not(test))]
    let store = crate::chat::secrets::local()?;
    #[cfg(test)]
    let store = tests::RETRY_STORE
        .try_with(Clone::clone)
        .unwrap_or_else(|_| crate::tools::auth::DeniedSecrets::shared());

    let dir = config_dir.to_path_buf();
    // A cancelled request must not release the lock while a keychain write is
    // still running. Finish read-back and verification in the same transaction.
    tokio::spawn(async move {
        let key = load_or_create(&dir, store.as_ref()).await?;
        tokio::task::spawn_blocking(move || {
            let _profile = profile;
            if !can_retry_unlock(&dir) {
                return Ok(());
            }
            unlock(dir.clone(), Some(key));
            if held_key_for(&dir) != Some(key) {
                return Err(StoreError::Locked { path: dir });
            }
            Ok(())
        })
        .await
        .map_err(|e| StoreError::Invalid(e.to_string()))?
    })
    .await
    .map_err(|e| StoreError::Invalid(e.to_string()))?
}

/// Turn full encryption on, reusing the profile key when available.
pub async fn enable(config_dir: &Path) -> Result<usize, StoreError> {
    let store = crate::chat::secrets::local()?;
    enable_from(config_dir, store.as_ref()).await
}

async fn enable_from(config_dir: &Path, store: &dyn SecretStore) -> Result<usize, StoreError> {
    let profile = profile_lock(config_dir).await?;
    // Let the store check the files under its mode lock, even on a retry after
    // an interrupted conversion or a switch change in a different process.
    let key = match held_key_for(config_dir) {
        Some(key) => key,
        None => match load_or_create(config_dir, store).await {
            Ok(key) => key,
            Err(error) => {
                let dir = config_dir.to_path_buf();
                tokio::task::spawn_blocking(move || {
                    let _profile = profile;
                    unlock(dir, None);
                })
                .await
                .map_err(|e| StoreError::Invalid(e.to_string()))?;
                return Err(error);
            }
        },
    };
    let dir = config_dir.to_path_buf();
    tokio::task::spawn_blocking(move || {
        let _profile = profile;
        enable_with(&dir, key)
    })
    .await
    .map_err(|e| StoreError::Invalid(e.to_string()))?
    .map_err(StoreError::Invalid)
}

/// A window and terminal can both see an empty keychain on first start. Serialize
/// key lookup, creation, read-back and settings changes outside the converted tree.
async fn profile_lock(config_dir: &Path) -> Result<std::fs::File, StoreError> {
    let dir = config_dir.to_path_buf();
    let (path, file) = tokio::task::spawn_blocking(move || {
        std::fs::create_dir_all(&dir).map_err(|e| StoreError::write(&dir, e))?;
        let path = dir.join(".at-rest-key.lock");
        std::fs::File::options()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(&path)
            .map_err(|e| StoreError::write(&path, e))
            .map(|file| (path, file))
    })
    .await
    .map_err(|e| StoreError::Invalid(e.to_string()))??;
    // The owner needs the blocking pool for both keychain I/O and conversion.
    // Waiting requests must not occupy all its workers while the owner awaits one.
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(file),
            Err(std::fs::TryLockError::WouldBlock) => {
                tokio::time::sleep(std::time::Duration::from_millis(25)).await;
            }
            Err(std::fs::TryLockError::Error(e)) => return Err(StoreError::write(&path, e)),
        }
    }
}

/// Both startup and Settings must distinguish an empty profile from a missing key.
async fn load_or_create(
    config_dir: &Path,
    store: &dyn SecretStore,
) -> Result<[u8; 32], StoreError> {
    let locked = || StoreError::Locked {
        path: config_dir.to_path_buf(),
    };
    if let Some(hex) = store.load(KEY_NAME).await.map_err(StoreError::Keychain)? {
        return parse_key(&hex).ok_or_else(locked);
    }
    let dir = config_dir.to_path_buf();
    let fresh = tokio::task::spawn_blocking(move || can_create_key(&dir))
        .await
        .map_err(|e| StoreError::Invalid(e.to_string()))?
        .map_err(|e| StoreError::read(config_dir, e))?;
    if !fresh {
        return Err(locked());
    }
    let key = new_key();
    let hex = key_hex(&key);
    store
        .store(KEY_NAME, &hex)
        .await
        .map_err(StoreError::Keychain)?;
    if store
        .load(KEY_NAME)
        .await
        .map_err(StoreError::Keychain)?
        .as_deref()
        != Some(hex.as_str())
    {
        return Err(StoreError::Keychain(
            "The key could not be kept in the keychain, so nothing was encrypted.".into(),
        ));
    }
    Ok(key)
}

/// Turns the switch off. The key stays in the keychain and in hand: the artifact store stays
/// sealed with it.
pub(crate) async fn disable(config_dir: &Path) -> Result<usize, StoreError> {
    let profile = profile_lock(config_dir).await?;
    let dir = config_dir.to_path_buf();
    tokio::task::spawn_blocking(move || {
        let _profile = profile;
        disable_and_hold(&dir)
    })
    .await
    .map_err(|e| StoreError::Invalid(e.to_string()))?
    .map_err(StoreError::Invalid)
}

/// At start, before anything reads the folder: unlock with the keychain's key. With the switch
/// off the key still seals the artifact store; the first start makes it.
pub(crate) fn unlock_at_start() {
    let Some(config_dir) = crate::reporting::early_config_dir() else {
        return;
    };
    // The keychain records withdrawn credentials in this folder; it is set once, to the same
    // folder the app sets it to later.
    crate::tools::auth::set_pending_deletes_dir(config_dir.clone());
    let result = tauri::async_runtime::block_on(async {
        let _profile = profile_lock(&config_dir).await?;
        let store = crate::chat::secrets::local()?;
        let key = load_or_create(&config_dir, store.as_ref()).await?;
        unlock(config_dir.clone(), Some(key));
        Ok::<(), StoreError>(())
    });
    if let Err(e) = result {
        unlock(config_dir, None);
        eprintln!("cortex: the encryption key could not be read from the keychain: {e}");
    }
}

#[cfg(test)]
mod tests;
