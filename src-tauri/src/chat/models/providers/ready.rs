//! The providers that are set up, and the models of those on this computer.

use super::{
    is_ready, provider_models, ModelView, ProviderInfo, ProviderSettings, ProvidersFile, PROVIDERS,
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
