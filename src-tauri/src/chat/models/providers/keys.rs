//! The key of a provider and the address it is for.

use super::{api_root, default_base_url, secret_name, ProviderSettings};
use crate::chat::egress::Key;
use crate::chat::error::ChatError;
use rig_core::providers::registry::ProviderId;

/// Where requests to `vendor` go: the address the person gave, else the service's own.
pub(in crate::chat) fn address_of(vendor: &str, settings: &ProviderSettings) -> String {
    let given = settings.base_url.clone().filter(|u| !u.trim().is_empty());
    given
        .or_else(|| default_base_url(vendor))
        .unwrap_or_default()
}

/// The key for `vendor` at the address its settings have: the one saved for that server, or the
/// environment's at the service's own.
pub(in crate::chat) async fn key_of(
    vendor: &str,
    settings: &ProviderSettings,
) -> Result<Option<Key>, ChatError> {
    let address = address_of(vendor, settings);
    if settings.has_key {
        if let Some(key) = Key::saved(&secret_name(vendor), &address).await? {
            return Ok(Some(key));
        }
    }
    let name = env_key_for(vendor, settings);
    let text = name.and_then(|name| std::env::var(name).ok());
    Ok(text.and_then(|text| Key::new(&text, &address)))
}

/// The key saved for `vendor`'s own service, for a program that is given it.
pub(in crate::chat) async fn own_key(vendor: &str) -> Result<Option<String>, ChatError> {
    let address = default_base_url(vendor).unwrap_or_default();
    let key = Key::saved(&secret_name(vendor), &address).await?;
    key.map(|key| key.open(&address).map(str::to_string))
        .transpose()
}

/// The token saved for a chat platform, whose address is the app's own.
pub(in crate::chat) async fn token(name: &str) -> Option<String> {
    let secrets = crate::chat::secrets::local().ok()?;
    let token = secrets.load(&secret_name(name)).await.ok().flatten();
    token.filter(|t| !t.is_empty())
}

/// The environment variable holding a key for `vendor`, if one is set, such as
/// `OPENAI_API_KEY`. Used when no key is saved, which also covers machines without a keychain.
pub(super) fn env_key(vendor: &str) -> Option<&'static str> {
    ProviderId::catalog(vendor)?
        .api_key_envs()
        .into_iter()
        .find(|name| std::env::var(name).is_ok_and(|v| !v.trim().is_empty()))
}

/// [`env_key`], where it may be used: the variable holds the key of the service itself, so it goes
/// to the service's own address and never to another one the person set.
pub(in crate::chat) fn env_key_for(
    vendor: &str,
    settings: &ProviderSettings,
) -> Option<&'static str> {
    let own = api_root(vendor, settings.base_url.as_deref()) == api_root(vendor, None);
    env_key(vendor).filter(|_| own)
}
