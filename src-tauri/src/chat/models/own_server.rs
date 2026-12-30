//! What a model server the person connected (Ollama, LM Studio, a `llama-server`) says of the
//! context it loaded a model with. The catalogue of services assumes 128,000 tokens for a model
//! it does not know and the maker's maximum for one it does; these servers usually hold less, and
//! a chat longer than that is refused or silently cut.
//!
//! Only the address the person configured is asked, through the egress gate, and nothing of
//! theirs goes with it. The turn keeps the answer (`turn/state_cache/windows.rs`).

use std::path::Path;
use std::time::Duration;

use serde_json::Value;

use super::egress::{self, Purpose};
use super::providers::{self, ProvidersFile};

/// How long the server has to answer, all requests together: the person's message waits for it.
const LIMIT: Duration = Duration::from_secs(1);
/// A size outside these is not a context.
const SANE: std::ops::RangeInclusive<u64> = 512..=100_000_000;

/// The model of a reference on a server the person connected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OwnServer {
    vendor: &'static str,
    /// The configured address without `/v1`.
    address: String,
    model: String,
    has_key: bool,
}

impl OwnServer {
    /// The server behind `reference`, when it is the person's own: Ollama and the local servers
    /// wherever they are, an OpenAI-compatible address only on this computer, since elsewhere it
    /// may be a company's gateway.
    pub(crate) fn of(file: &ProvidersFile, reference: &str) -> Option<OwnServer> {
        let (vendor, model) = providers::split_reference(reference)?;
        let info = providers::info(vendor)?;
        let settings = file.providers.get(vendor);
        let saved = settings
            .and_then(|s| s.base_url.clone())
            .filter(|url| !url.trim().is_empty());
        let address = saved.or_else(|| providers::default_base_url(vendor))?;
        if !(info.local || vendor == "openai" && egress::on_this_computer(&address)) {
            return None;
        }
        Some(OwnServer {
            vendor: info.vendor,
            address: root(&address).to_string(),
            model: model.to_string(),
            has_key: settings.is_some_and(|s| s.has_key),
        })
    }

    /// Whether the server is on this computer; a LAN address is another machine.
    pub(crate) fn is_here(&self) -> bool {
        egress::on_this_computer(&self.address)
    }

    /// The tokens the server loaded the model with; `None` when it does not say, is not
    /// reached in time, has not loaded the model yet, or Privado keeps it from being asked.
    pub(crate) async fn loaded_context(&self, config_dir: &Path) -> Option<u64> {
        egress::check_in(config_dir, Purpose::Model, &self.address).ok()?;
        // Neither client follows a redirect, and what is on this computer never goes through a
        // proxy. Made before the time counts: making one can take longer than the answer.
        let client = match self.is_here() {
            true => crate::support::http::loopback_client(LIMIT),
            false => crate::support::http::direct_client(LIMIT),
        }
        .ok()?;
        let size = tokio::time::timeout(LIMIT, self.ask(&client));
        let size = size.await.ok().flatten();
        log::info!("{} loaded its model with {size:?} tokens", self.vendor);
        size.filter(|n| SANE.contains(n))
    }

    async fn ask(&self, client: &reqwest::Client) -> Option<u64> {
        let key = match self.has_key {
            true => providers::api_key(self.vendor).await.ok().flatten(),
            false => None,
        };
        let get = |path, query| self.get(client, path, query, key.as_deref());
        if self.vendor == "ollama" {
            return ollama(&get("/api/ps", &[]).await?, &self.model);
        }
        // `autoload=false`: a server with several models does not load one to answer this.
        let props = [("model", self.model.as_str()), ("autoload", "false")];
        if let Some(size) = get("/props", &props).await.as_ref().and_then(llama_server) {
            return Some(size);
        }
        lm_studio(&get("/api/v1/models", &[]).await?, &self.model)
    }

    async fn get(
        &self,
        client: &reqwest::Client,
        path: &str,
        query: &[(&str, &str)],
        key: Option<&str>,
    ) -> Option<Value> {
        let mut request = client.get(format!("{}{path}", self.address));
        if !query.is_empty() {
            request = request.query(query);
        }
        if let Some(key) = key {
            request = request.bearer_auth(key);
        }
        let response = request.send().await.ok()?.error_for_status().ok()?;
        response.json().await.ok()
    }
}

fn root(address: &str) -> &str {
    let address = address.trim().trim_end_matches('/');
    address.strip_suffix("/v1").unwrap_or(address)
}

/// Ollama's `GET /api/ps`: the models loaded now, each with the context it runs with.
fn ollama(running: &Value, model: &str) -> Option<u64> {
    let full = |name: &str| match name.rsplit('/').next().unwrap_or(name).contains(':') {
        true => name.to_string(),
        false => format!("{name}:latest"),
    };
    let wanted = full(model);
    running["models"].as_array()?.iter().find(|m| {
        ["name", "model"]
            .iter()
            .any(|k| m[k].as_str().is_some_and(|name| full(name) == wanted))
    })?["context_length"]
        .as_u64()
}

/// `llama-server`'s `GET /props`: the context of one slot, which is what one request may fill.
fn llama_server(props: &Value) -> Option<u64> {
    props["default_generation_settings"]["n_ctx"].as_u64()
}

/// LM Studio's `GET /api/v1/models`: the context of the copy loaded under this name, else the
/// smallest among the copies of this model.
fn lm_studio(models: &Value, model: &str) -> Option<u64> {
    let models = models["models"].as_array()?;
    let copies = |of: &Value| -> Vec<(bool, u64)> {
        of["loaded_instances"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|copy| {
                let size = copy["config"]["context_length"].as_u64()?;
                Some((copy["id"].as_str() == Some(model), size))
            })
            .collect()
    };
    let named = models
        .iter()
        .flat_map(copies)
        .find_map(|(named, size)| named.then_some(size));
    named.or_else(|| {
        let of = models.iter().find(|m| m["key"].as_str() == Some(model))?;
        copies(of).into_iter().map(|(_, size)| size).min()
    })
}

#[cfg(test)]
pub(crate) mod tests;
