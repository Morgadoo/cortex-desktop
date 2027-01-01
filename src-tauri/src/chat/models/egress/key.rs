//! A saved key and the one server it is for.
//!
//! The keychain holds both in one entry, so nothing that fails half way leaves a key next to an
//! address it was not given for: the entry says where the key goes, and settings that name another
//! server find no key. The text of a key is only given for an address ([`Key::open`]), encrypted or
//! on this computer; what is sent with it keeps to that server ([`super::Pass::with_key`]).

use serde::{Deserialize, Serialize};

use super::on_this_computer;
use crate::chat::error::ChatError;
use crate::tools::auth::Secrets;

/// Said when a saved key would go to another machine without encryption.
pub(crate) const NO_ENCRYPTION: &str = "Enter an HTTPS address, or use HTTP on this computer.";

/// Said when a key would go to another server than the one it was given for.
pub(crate) const ANOTHER_SERVER: &str =
    "This key was given for another server. Nothing was sent. Enter a key for this one.";

/// Refuses to send a saved key to `url` unless the connection is encrypted or stays on this
/// computer.
pub(crate) fn check_key(url: &str) -> Result<(), ChatError> {
    let encrypted =
        url::Url::parse(url.trim()).is_ok_and(|u| matches!(u.scheme(), "https" | "wss"));
    if encrypted || on_this_computer(url) {
        return Ok(());
    }
    Err(ChatError::Invalid(NO_ENCRYPTION.into()))
}

/// The server at `address` (scheme, host and port), a WebSocket's as its HTTP one's; `None` when
/// it names none.
pub(crate) fn origin(address: &str) -> Option<String> {
    let url = url::Url::parse(address.trim()).ok()?;
    let scheme = match url.scheme() {
        "https" | "wss" => "https",
        "http" | "ws" => "http",
        _ => return None,
    };
    let port = url.port_or_known_default()?;
    Some(format!("{scheme}://{}:{port}", url.host_str()?))
}

/// Whether both addresses are of one server.
pub(crate) fn same_server(a: &str, b: &str) -> bool {
    origin(a).is_some_and(|a| Some(a) == origin(b))
}

/// A key and the server it is for. Its text is not shown when it is logged.
#[derive(Clone, PartialEq)]
pub(crate) struct Key {
    text: String,
    origin: String,
}

impl std::fmt::Debug for Key {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Key for {}", self.origin)
    }
}

/// The keychain's entry.
#[derive(Serialize, Deserialize)]
struct Entry {
    origin: String,
    key: String,
}

/// Tells an [`Entry`] from a key saved alone.
const BOUND: &str = "cortex-key-v2:";

impl Key {
    /// `text` as the key of the server at `address`; `None` when either is empty.
    pub(crate) fn new(text: &str, address: &str) -> Option<Self> {
        let text = text.trim();
        let origin = origin(address)?;
        (!text.is_empty()).then(|| Key {
            text: text.into(),
            origin,
        })
    }

    pub(super) fn text(&self) -> &str {
        &self.text
    }

    /// Its text, for a request to `address`.
    pub(crate) fn open(&self, address: &str) -> Result<&str, ChatError> {
        check_key(address)?;
        if origin(address).as_deref() != Some(self.origin.as_str()) {
            return Err(ChatError::Invalid(ANOTHER_SERVER.into()));
        }
        Ok(&self.text)
    }

    /// Keeps `text` under `name` as the key of the server at `address`.
    pub(crate) async fn store(
        secrets: &Secrets,
        name: &str,
        text: &str,
        address: &str,
    ) -> Result<(), ChatError> {
        check_key(address)?;
        let key = Key::new(text, address);
        let key = key.ok_or_else(|| ChatError::Invalid(NO_ENCRYPTION.into()))?;
        let entry = Entry {
            origin: key.origin,
            key: key.text,
        };
        let entry = serde_json::to_string(&entry).map_err(ChatError::internal)?;
        let kept = secrets.store(name, &format!("{BOUND}{entry}")).await;
        kept.map_err(ChatError::Invalid)
    }

    /// The key under `name`, when it is for the server at `address`. One saved before the server was
    /// kept with it is taken as that of the address its settings have, and saved again so.
    pub(crate) async fn load(
        secrets: &Secrets,
        name: &str,
        address: &str,
    ) -> Result<Option<Self>, ChatError> {
        let saved = secrets.load(name).await.map_err(ChatError::Invalid)?;
        let Some(saved) = saved else {
            return Ok(None);
        };
        if !saved.starts_with(BOUND) {
            if check_key(address).is_ok() && !saved.trim().is_empty() {
                Self::store(secrets, name, &saved, address).await?;
            }
            return Ok(Key::new(&saved, address));
        }
        Ok(Self::bound(&saved)?.filter(|key| same_server(&key.origin, address)))
    }

    /// What saving the settings of a service does to its key under `name`, before they are saved:
    /// whether there is a key for `address` then (none for a service that takes no key). `new` is
    /// kept for it. The one there (`has`) goes when it is to be cleared or was given for another
    /// server, the one at `was`. When the settings are not saved after all, what the keychain has is
    /// not for the address they name, and a key is asked for.
    pub(crate) async fn settle(
        secrets: &Secrets,
        name: &str,
        (was, has): (Option<&str>, bool),
        address: Option<&str>,
        (new, clear): (Option<&str>, bool),
    ) -> Result<bool, ChatError> {
        let new = new.map(str::trim).filter(|new| !new.is_empty());
        if let (Some(new), Some(address)) = (new, address) {
            Self::store(secrets, name, new, address).await?;
            return Ok(true);
        }
        if clear {
            secrets.delete(name).await.map_err(ChatError::Invalid)?;
            return Ok(false);
        }
        let Some(address) = address.filter(|_| has) else {
            return Ok(has);
        };
        match was {
            Some(was) if same_server(was, address) => Ok(true),
            Some(_) => {
                secrets.delete(name).await.map_err(ChatError::Invalid)?;
                Ok(false)
            }
            // Only the keychain says where it is for; one that does not say could be anyone's.
            None => {
                let saved = secrets.load(name).await.map_err(ChatError::Invalid)?;
                let saved = saved.unwrap_or_default();
                let ours = Self::bound(&saved)?.is_some_and(|k| same_server(&k.origin, address));
                if !ours {
                    secrets.delete(name).await.map_err(ChatError::Invalid)?;
                }
                Ok(ours)
            }
        }
    }

    /// The key of a keychain entry that says which server it is for.
    fn bound(saved: &str) -> Result<Option<Self>, ChatError> {
        let Some(entry) = saved.strip_prefix(BOUND) else {
            return Ok(None);
        };
        let entry: Entry = serde_json::from_str(entry)
            .map_err(|_| ChatError::Invalid("a saved key cannot be read".into()))?;
        Ok(Key::new(&entry.key, &entry.origin))
    }

    /// [`Self::load`] from this computer's keychain.
    pub(crate) async fn saved(name: &str, address: &str) -> Result<Option<Self>, ChatError> {
        let secrets = crate::chat::secrets::local()?;
        Self::load(&secrets, name, address).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::auth::InMemorySecrets;

    #[tokio::test]
    async fn a_key_is_found_only_for_the_server_it_was_given_for() {
        let secrets = InMemorySecrets::with(&[]);
        let ours = "https://api.example.org/v1";
        Key::store(&secrets, "k", " sk-1 ", ours).await.unwrap();
        let load = |address| Key::load(&secrets, "k", address);
        let key = load("https://API.example.org:443").await.unwrap().unwrap();
        assert_eq!(key.open(ours).unwrap(), "sk-1");
        assert_eq!(
            key.open("wss://api.example.org/v1/realtime").unwrap(),
            "sk-1"
        );
        for other in [
            "https://api.example.org:8443",
            "https://example.org",
            "http://api.example.org",
            "",
        ] {
            assert!(load(other).await.unwrap().is_none(), "{other}");
            assert!(key.open(other).is_err(), "{other}");
        }
        assert!(!format!("{key:?}").contains("sk-1"));
    }

    #[tokio::test]
    async fn a_key_goes_only_over_https_or_to_this_computer() {
        let secrets = InMemorySecrets::with(&[]);
        let plain = "http://192.168.1.10:8000/v1";
        let error = Key::store(&secrets, "k", "sk-1", plain).await.unwrap_err();
        assert_eq!(error.to_string(), NO_ENCRYPTION);
        assert!(secrets.load("k").await.unwrap().is_none());
        let key = Key::new("sk-1", plain).unwrap();
        assert_eq!(key.open(plain).unwrap_err().to_string(), NO_ENCRYPTION);
        let here = "http://localhost:8000/v1";
        Key::store(&secrets, "k", "sk-1", here).await.unwrap();
        let key = Key::load(&secrets, "k", here).await.unwrap().unwrap();
        assert_eq!(key.open(here).unwrap(), "sk-1");
    }

    #[tokio::test]
    async fn settings_with_another_address_ask_for_a_key_again() {
        let (ours, other) = ("https://api.example.org/v1", "https://other.example.org/v1");
        let secrets = InMemorySecrets::with(&[]);
        let settle = |was, has, to, new| Key::settle(&secrets, "k", (was, has), to, (new, false));
        assert!(settle(None, false, Some(ours), Some("sk-1")).await.unwrap());
        // Another path of the same server, and a while on a service that takes no key.
        let path = "https://api.example.org/v2";
        assert!(settle(Some(ours), true, Some(path), None).await.unwrap());
        assert!(settle(Some(path), true, None, None).await.unwrap());
        assert!(settle(None, true, Some(ours), None).await.unwrap());
        assert!(!settle(Some(ours), true, Some(other), None).await.unwrap());
        assert!(secrets.load("k").await.unwrap().is_none());
        // One saved alone by an earlier version, when what it was for is not known any more.
        secrets.store("k", "sk-old").await.unwrap();
        assert!(!settle(None, true, Some(other), None).await.unwrap());
        assert!(secrets.load("k").await.unwrap().is_none());

        // A key given with a new address, whose settings then could not be saved: the address they
        // still have finds none.
        assert!(settle(Some(ours), false, Some(other), Some("sk-2"))
            .await
            .unwrap());
        assert!(Key::load(&secrets, "k", ours).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn a_key_saved_before_is_bound_to_the_address_it_is_used_with() {
        let secrets = InMemorySecrets::with(&[("k", "sk-old")]);
        let ours = "https://api.example.org/v1";
        assert!(Key::load(&secrets, "k", ours).await.unwrap().is_some());
        let other = Key::load(&secrets, "k", "https://other.example.org").await;
        assert!(other.unwrap().is_none());
    }
}
