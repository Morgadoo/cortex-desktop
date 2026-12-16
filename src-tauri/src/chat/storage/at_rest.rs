//! Encryption at rest, from the app's side: the core (sealing, reading, writing, converting the
//! folder) is `cortex_store::at_rest`, re-exported here; this module adds what needs the
//! keychain: keeping the key, turning encryption on and off, and unlocking at start.
//!
//! The key exists whether or not the switch is on: the artifact store is sealed with it by
//! default (decision B5), so it is made and kept in the keychain at the first start, and turning
//! the switch off keeps it.

use crate::support::error::StoreError;
use std::path::Path;

pub use cortex_store::at_rest::*;

/// Turns the switch on with the key in hand (the artifact store's), or with a new one kept in
/// the keychain (read back to be sure it is there), then seals.
pub async fn enable(config_dir: &Path) -> Result<usize, StoreError> {
    if is_unlocked() {
        return Ok(0);
    }
    let key = match held_key() {
        Some(key) => key,
        None => keep_new_key().await?,
    };
    let dir = config_dir.to_path_buf();
    tokio::task::spawn_blocking(move || enable_with(&dir, key))
        .await
        .map_err(|e| StoreError::Invalid(e.to_string()))?
        .map_err(StoreError::Invalid)
}

/// A new key, kept in the keychain and read back to be sure it is there.
async fn keep_new_key() -> Result<[u8; 32], StoreError> {
    let key = new_key();
    let hex = key_hex(&key);
    let store = crate::chat::secrets::local()?;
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
    let dir = config_dir.to_path_buf();
    let key = held_key();
    tokio::task::spawn_blocking(move || {
        let n = disable_files(&dir)?;
        if let Some(key) = key {
            hold(&dir, key);
        }
        Ok::<usize, String>(n)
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
    let enabled = marker(&config_dir).enabled;
    // The keychain records withdrawn credentials in this folder; it is set once, to the same
    // folder the app sets it to later.
    crate::tools::auth::set_pending_deletes_dir(config_dir.clone());
    let key = tauri::async_runtime::block_on(async {
        let found = crate::chat::secrets::local()?
            .load(KEY_NAME)
            .await
            .map_err(StoreError::Keychain)?;
        match found {
            Some(hex) => Ok(Some(hex)),
            // Only when the keychain answered that there is none: a keychain that failed must
            // not lead to a second key that cannot open what the first sealed.
            None if !enabled => keep_new_key().await.map(|k| Some(key_hex(&k))),
            None => Ok(None),
        }
    });
    if let Err(e) = &key {
        eprintln!("cortex: the encryption key could not be read from the keychain: {e}");
    }
    unlock(
        config_dir,
        key.ok().flatten().as_deref().and_then(parse_key),
    );
}
