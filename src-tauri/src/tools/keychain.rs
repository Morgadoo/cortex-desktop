//! Per-platform secret storage behind [`super::auth::KeychainSecrets`].

#[cfg(any(windows, test))]
mod dpapi_paths;
#[cfg(windows)]
pub(super) mod dpapi_secrets;
#[cfg(not(windows))]
pub(super) mod keyring_secrets;
#[cfg(target_os = "macos")]
pub(super) mod macos_queue;
pub(super) mod pending_deletes;

#[cfg(windows)]
pub(super) use dpapi_secrets as backend;
#[cfg(not(windows))]
pub(super) use keyring_secrets as backend;

/// Whether `key` holds the key that every encrypted file of the profile is sealed with.
pub(super) fn is_data_key(key: &str) -> bool {
    key.strip_prefix("connector:")
        .and_then(|key| key.split_once(':'))
        .is_some_and(|(_, name)| name == cortex_store::at_rest::KEY_NAME)
}

/// Refuses to delete that key: without it nobody can ever read those files again. Every delete
/// goes through here, whatever chose the names.
pub(super) fn keep_data_key(key: &str) -> Result<(), String> {
    if is_data_key(key) {
        return Err("the key of the encrypted data is never deleted".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_key_of_the_encrypted_data_is_refused() {
        assert!(keep_data_key("connector:local:at-rest-key").is_err());
        assert!(keep_data_key("connector:other:at-rest-key").is_err());
        for key in ["connector:local:vault:at-rest-key", "connector:local:mcp-a"] {
            keep_data_key(key).unwrap();
        }
        // The backend refuses by itself, before it reaches the keychain.
        assert!(backend::delete_secret_blocking("connector:local:at-rest-key").is_err());
    }
}
