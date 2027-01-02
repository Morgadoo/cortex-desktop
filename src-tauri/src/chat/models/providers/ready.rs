//! The providers that are set up, and the models of those on this computer.

use super::{
    custom_model, default_base_url, is_ready, naming, ollama_models, openai_compatible_models,
    ModelView, ProviderInfo, ProviderSettings, ProvidersFile, PROVIDERS,
};
use crate::chat::profiles;
use futures::future::join_all;

/// The ready providers the person runs themselves (`local`) or in the cloud (`!local`).
pub(super) fn ready(
    file: &ProvidersFile,
    local: bool,
) -> impl Iterator<Item = (&'static ProviderInfo, &ProviderSettings)> {
    PROVIDERS
        .iter()
        .filter(move |p| p.local == local)
        .filter_map(|p| {
            file.providers
                .get(p.vendor)
                .filter(|s| is_ready(p.vendor, s))
                .map(|s| (p, s))
        })
}

/// The vendors of the ready cloud providers, in [`PROVIDERS`] order.
pub(in crate::chat::models) fn ready_cloud_vendors(file: &ProvidersFile) -> Vec<&'static str> {
    ready(file, false).map(|(p, _)| p.vendor).collect()
}

/// The models of the ready providers on this computer (Ollama, llama.cpp-compatible servers); a
/// server of theirs on another machine is not asked.
pub(in crate::chat::models) async fn local_provider_models(file: &ProvidersFile) -> Vec<ModelView> {
    let asked = ready(file, true)
        .filter(|(p, _)| profiles::runs_here(file, &format!("{}/any", p.vendor)))
        .map(|(provider, settings)| provider_models(provider, settings));
    join_all(asked).await.concat()
}

/// The models one ready local provider offers. A local server's own listing replaces the catalog's,
/// which names models the user may not have pulled; the ids the user typed are added.
pub(super) async fn provider_models(
    provider: &ProviderInfo,
    settings: &ProviderSettings,
) -> Vec<ModelView> {
    let base = || {
        settings
            .base_url
            .clone()
            .or_else(|| default_base_url(provider.vendor))
            .unwrap_or_default()
    };
    let mut models: Vec<ModelView> = if provider.vendor == "ollama" {
        ollama_models(&base())
            .await
            .iter()
            .map(|id| custom_model(provider.vendor, id))
            .collect()
    } else {
        openai_compatible_models(&base())
            .await
            .iter()
            .map(|id| custom_model(provider.vendor, id))
            .collect()
    };
    for id in &settings.custom_models {
        if !models.iter().any(|m| &m.id == id) {
            models.push(custom_model(provider.vendor, id));
        }
    }
    naming::by_server(models, provider.vendor, settings)
}
