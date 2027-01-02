//! Model providers: which ones the user configured, their keys and their models.
//!
//! The list of providers is curated here for display; rig's registry decides whether each is
//! reachable in this build ([`ProviderId::catalog`]). Keys live in the OS keychain under the
//! local account, never in the settings file, which only records that one is saved.

use crate::chat::egress::{self, Key, Pass, Purpose};
use crate::chat::error::ChatError;
use crate::support::settings_file::SettingsFile;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

mod compatible;
mod editing;
mod keys;
pub(in crate::chat) mod mistral;
mod naming;
mod ready;
mod window;
pub use compatible::CompatibleModels;
pub(crate) use editing::update;
pub(in crate::chat) use keys::{address_of, env_key_for, key_of, own_key, token};

use cortex_kernel::catalog::{catalog, listed};
use futures::future::join_all;
pub(in crate::chat::models) use ready::{local_provider_models, ready_cloud_vendors};
use rig_core::catalog::{ModelSpec, ReasoningSupport};
use rig_core::completion::options::Effort;
use rig_core::operation::Completion;
use rig_core::providers::registry::{ConnectOptions, ProviderId};
use rig_core::DynModel;
use serde::{Deserialize, Serialize};
pub(in crate::chat) use window::{listed_window, price_before};

/// How a provider is shown, and where its key comes from.
pub struct ProviderInfo {
    /// rig's vendor name.
    pub vendor: &'static str,
    pub label: &'static str,
    /// Where the user gets a key; empty for local servers.
    pub key_url: &'static str,
    /// A server the person runs, on this computer unless its address says otherwise
    /// (`profiles::runs_here` decides).
    pub local: bool,
}

pub const PROVIDERS: &[ProviderInfo] = &[
    ProviderInfo {
        vendor: "openai",
        label: "OpenAI",
        key_url: "https://platform.openai.com/api-keys",
        local: false,
    },
    ProviderInfo {
        vendor: "anthropic",
        label: "Anthropic",
        key_url: "https://console.anthropic.com/settings/keys",
        local: false,
    },
    ProviderInfo {
        vendor: "gcp.gemini",
        label: "Google Gemini",
        key_url: "https://aistudio.google.com/apikey",
        local: false,
    },
    ProviderInfo {
        vendor: "mistral",
        label: "Mistral",
        key_url: "https://console.mistral.ai/api-keys",
        local: false,
    },
    ProviderInfo {
        vendor: "xai",
        label: "xAI (Grok)",
        key_url: "https://console.x.ai",
        local: false,
    },
    ProviderInfo {
        vendor: "deepseek",
        label: "DeepSeek",
        key_url: "https://platform.deepseek.com/api_keys",
        local: false,
    },
    ProviderInfo {
        vendor: "openrouter",
        label: "OpenRouter",
        key_url: "https://openrouter.ai/keys",
        local: false,
    },
    ProviderInfo {
        vendor: "groq",
        label: "Groq",
        key_url: "https://console.groq.com/keys",
        local: false,
    },
    ProviderInfo {
        vendor: "together",
        label: "Together AI",
        key_url: "https://api.together.ai/settings/api-keys",
        local: false,
    },
    ProviderInfo {
        vendor: "perplexity",
        label: "Perplexity",
        key_url: "https://www.perplexity.ai/settings/api",
        local: false,
    },
    ProviderInfo {
        vendor: "cohere",
        label: "Cohere",
        key_url: "https://dashboard.cohere.com/api-keys",
        local: false,
    },
    ProviderInfo {
        vendor: "moonshot",
        label: "Moonshot (Kimi)",
        key_url: "https://platform.moonshot.ai/console/api-keys",
        local: false,
    },
    ProviderInfo {
        vendor: "zai",
        label: "Z.ai (GLM)",
        key_url: "https://z.ai/manage-apikey/apikey-list",
        local: false,
    },
    ProviderInfo {
        vendor: "ollama",
        label: "Ollama",
        key_url: "",
        local: true,
    },
    ProviderInfo {
        vendor: "llamacpp",
        label: "llama.cpp, LM Studio or vLLM",
        key_url: "",
        local: true,
    },
];

pub(crate) fn info(vendor: &str) -> Option<&'static ProviderInfo> {
    PROVIDERS.iter().find(|p| p.vendor == vendor)
}

/// Keychain entry name for a vendor's key.
pub(in crate::chat) fn secret_name(vendor: &str) -> String {
    format!("llm-provider:{vendor}")
}

/// One provider's saved settings. The key itself is in the keychain.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", default)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct ProviderSettings {
    pub enabled: bool,
    pub has_key: bool,
    pub base_url: Option<String>,
    /// Model ids the user added by hand, for models the catalog does not list.
    pub custom_models: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", default)]
pub struct ProvidersFile {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mistral_inventory: Option<mistral::Inventory>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mistral_generation: Option<String>,
    pub providers: BTreeMap<String, ProviderSettings>,
    /// `vendor/model` the composer starts on.
    pub default_model: Option<String>,
    /// `vendor/model` for `generate_image`; a default for the providers set up when unset.
    pub image_model: Option<String>,
    /// Removing a selected service does not opt the user into a cloud default.
    pub image_default_blocked: bool,
    /// `vendor/model` for `generate_video`; a default for the providers set up when unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub video_model: Option<String>,
    /// `vendor/model` for voice input; a default for the providers set up when unset.
    pub speech_model: Option<String>,
    /// `vendor/model` for reading answers aloud; a default for the providers set up when unset.
    pub voice_model: Option<String>,
    /// `vendor/model` a reply switches to, once, when its model fails before answering (a provider
    /// down, an account out of credit); an agent's own backup comes first.
    #[serde(default)]
    pub backup_model: Option<String>,
    /// `vendor/model` that reviews what the assistant writes for itself (a tool, a change to its
    /// skills or settings) before the user decides: a different model from the author's is a
    /// more independent reviewer. The chat's own model, in a fresh request, when unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review_model: Option<String>,
    /// The Auto model's fast choice, for quick messages.
    #[serde(default)]
    pub router_fast: Option<String>,
    /// The Auto model's strong choice, for code, analysis and long or attached input.
    #[serde(default)]
    pub router_strong: Option<String>,
    /// A local image server with the AUTOMATIC1111 API (Stable Diffusion WebUI, Forge, SD.Next,
    /// Draw Things), used as the image model `sdwebui/<checkpoint or default>`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_server: Option<String>,
    /// Which model each profile (Rápido, Equilibrado, Inteligente) uses, and the Privado switch.
    #[serde(default)]
    pub profiles: crate::chat::profiles::ProfileSettings,
    /// Prices the person entered, by model reference, for models the catalog does not price
    /// (a gateway's, a reseller's): what budgets count (`pricing`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub model_prices: BTreeMap<String, crate::chat::pricing::ModelPrice>,
}

pub(in crate::chat::models) fn file_path(config_dir: &Path) -> PathBuf {
    config_dir.join("chat").join("providers.json")
}

const PROVIDERS_FILE: SettingsFile<ProvidersFile> = SettingsFile::sealed("chat/providers.json");

/// The saved settings, or a new profile's with no file. A file that cannot be read (damaged, or
/// sealed with a key that is not here) counts as Privado on: what the person chose is not known.
pub(crate) fn load(config_dir: &Path) -> ProvidersFile {
    let mut file = PROVIDERS_FILE.try_load(config_dir).unwrap_or_else(|_| {
        let mut file = ProvidersFile::default();
        file.profiles.private = true;
        file
    });
    let live = live_folder(config_dir);
    if live != config_dir {
        let live = load(live).profiles;
        file.profiles.private = live.private;
        file.profiles.private_web_search = live.private_web_search;
    }
    file
}

/// Where the copies that evals run on are ([`live_folder`]).
pub(in crate::chat) fn trials(config_dir: &Path) -> PathBuf {
    config_dir.join("cache").join("trials")
}

/// The folder whose Privado switch holds in `config_dir`: of an eval's copy, the one it was copied
/// from, since the person may turn it on while the eval runs.
pub(in crate::chat::models) fn live_folder(config_dir: &Path) -> &Path {
    let live = config_dir.ancestors().nth(3);
    let copied = |live: &&Path| config_dir.parent() == Some(trials(live).as_path());
    live.filter(copied).unwrap_or(config_dir)
}

/// Whether there is a file and [`load`] cannot read it.
pub(in crate::chat) fn unreadable(config_dir: &Path) -> bool {
    PROVIDERS_FILE.try_load(config_dir).is_err()
}

/// Use the same API root as the client, including any custom path prefix.
pub(in crate::chat) fn api_root(vendor: &str, address: Option<&str>) -> Option<url::Url> {
    let root = match address.filter(|s| !s.trim().is_empty()) {
        Some(address) => normalize_base_url(vendor, address),
        None => default_base_url(vendor)?,
    };
    url::Url::parse(root.trim_end_matches('/')).ok()
}

impl ProvidersFile {
    pub(in crate::chat) fn set_provider_address(&mut self, vendor: &str, address: Option<String>) {
        let entry = self.providers.entry(vendor.to_owned()).or_default();
        if vendor == "mistral"
            && api_root(vendor, entry.base_url.as_deref()) != api_root(vendor, address.as_deref())
        {
            self.mistral_inventory = None;
            self.mistral_generation = Some(uuid::Uuid::new_v4().to_string());
        }
        if self
            .image_model
            .as_deref()
            .map(str::trim)
            .and_then(split_reference)
            .is_some_and(|(v, _)| v == vendor)
            && api_root(vendor, entry.base_url.as_deref()) != api_root(vendor, address.as_deref())
        {
            self.image_model = None;
            self.image_default_blocked = true;
        }
        entry.base_url = address;
    }

    pub(in crate::chat) fn set_image_server(&mut self, url: Option<String>) {
        if self.image_server != url
            && self
                .image_model
                .as_deref()
                .is_some_and(|m| m.trim().starts_with("sdwebui/"))
        {
            self.image_model = None;
            self.image_default_blocked = true;
        }
        self.image_server = url;
    }

    pub(in crate::chat) fn choose_image_model(&mut self, model: Option<String>) {
        self.image_model = model.filter(|m| !m.trim().is_empty());
        self.image_default_blocked = false;
    }
}

pub(crate) fn save(config_dir: &Path, file: &ProvidersFile) -> Result<(), ChatError> {
    // A retired catalog model is updated on save. Never persist an inferred default.
    let saved = crate::chat::media::saved_image_model(file);
    let mut updated;
    let file = if saved == file.image_model {
        file
    } else {
        updated = file.clone();
        updated.image_model = saved;
        &updated
    };
    crate::chat::store::write_json(&file_path(config_dir), file)
        .map_err(String::from)
        .map_err(ChatError::Invalid)
}

/// What the settings page shows for a provider.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct ProviderView {
    pub vendor: String,
    pub label: String,
    pub key_url: String,
    pub local: bool,
    pub requires_key: bool,
    pub default_base_url: String,
    /// The environment variable a key is read from when none is saved.
    pub env_key: Option<String>,
    pub settings: ProviderSettings,
    /// Configured well enough to offer its models.
    pub ready: bool,
    /// A pasted key can be checked without spending tokens (the welcome offers only these).
    pub checks_key: bool,
    // How the last call to it ended; none before any since Cortex started. `views` does not know.
    pub last_call: Option<crate::chat::last_calls::LastCall>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub discovered_at: Option<String>,
}

/// The endpoint rig sends to when no base URL is set.
pub(in crate::chat) fn default_base_url(vendor: &str) -> Option<String> {
    let config = ProviderId::catalog(vendor)?.config(String::new())?;
    Some(config.base_url().to_string())
}

/// The user's base URL as rig expects it. Some dialects put `/v1` in their request paths and keep
/// it out of the base URL; a user pasting `https://gateway/v1` for one of those would otherwise
/// send to `/v1/v1/...`. Others (DeepSeek) send to `{base}/chat/completions`, so a gateway's
/// `/v1` must stay.
pub(in crate::chat) fn normalize_base_url(vendor: &str, base_url: &str) -> String {
    let url = base_url.trim().trim_end_matches('/');
    match url.strip_suffix("/v1") {
        Some(root) if paths_carry_v1(vendor) => root.to_string(),
        _ => url.to_string(),
    }
}

/// Whether rig's request paths for `vendor` already start with `/v1`. Asked of the dialect itself
/// where rig describes one; otherwise a default address without `/v1` means the paths add it
/// (xAI, Anthropic).
fn paths_carry_v1(vendor: &str) -> bool {
    match rig_core::providers::openai::wire::by_name(vendor) {
        Some(dialect) => dialect.quirks.completion_path.starts_with("/v1"),
        None => default_base_url(vendor).is_some_and(|d| !d.trim_end_matches('/').ends_with("/v1")),
    }
}

pub(in crate::chat::models) fn requires_key(vendor: &str) -> bool {
    ProviderId::catalog(vendor).is_some_and(|id| id.requires_credential())
}

pub(in crate::chat::models) fn is_ready(vendor: &str, settings: &ProviderSettings) -> bool {
    settings.enabled
        && (settings.has_key || !requires_key(vendor) || env_key_for(vendor, settings).is_some())
}

pub(in crate::chat) fn views(file: &ProvidersFile) -> Vec<ProviderView> {
    PROVIDERS
        .iter()
        .filter(|p| ProviderId::catalog(p.vendor).is_some())
        .map(|p| {
            let settings = file.providers.get(p.vendor).cloned().unwrap_or_default();
            ProviderView {
                vendor: p.vendor.into(),
                label: p.label.into(),
                key_url: p.key_url.into(),
                local: p.local,
                requires_key: requires_key(p.vendor),
                default_base_url: default_base_url(p.vendor).unwrap_or_default(),
                env_key: env_key_for(p.vendor, &settings).map(Into::into),
                ready: is_ready(p.vendor, &settings),
                checks_key: crate::chat::key_check::can_check(p.vendor),
                last_call: None,
                discovered_at: if p.vendor == "mistral" {
                    mistral::inventory(file).map(|i| i.at.clone())
                } else {
                    None
                },
                settings,
            }
        })
        .collect()
}

/// A model the composer can pick.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct ModelView {
    /// `vendor/model`.
    pub reference: String,
    pub vendor: String,
    pub provider_label: String,
    pub id: String,
    pub name: String,
    pub reasoning: bool,
    pub tools: bool,
    pub context_window: Option<u32>,
}

/// Models the catalog lists for `vendor` that can hold a conversation and call tools.
fn catalog_models(vendor: &str) -> Vec<ModelView> {
    let Some(provider) = ProviderId::catalog(vendor) else {
        return Vec::new();
    };
    let label = info(vendor).map_or(vendor, |p| p.label);
    let mut models: Vec<ModelView> = catalog()
        .iter()
        .filter(|spec| spec.provider.vendor() == provider.vendor())
        .filter(|spec| !spec.deprecated && spec.input.text && spec.tools)
        .map(|spec| ModelView {
            reference: format!("{vendor}/{}", spec.id),
            vendor: vendor.into(),
            provider_label: label.into(),
            id: spec.id.clone(),
            name: spec.display_name.clone(),
            reasoning: !matches!(spec.reasoning, ReasoningSupport::None),
            tools: spec.tools,
            context_window: spec.context_window,
        })
        .collect();
    models.sort_by(|a, b| a.name.cmp(&b.name));
    models.dedup_by(|a, b| a.id == b.id);
    models
}

/// Where a model a provider does not list is looked up, by the same id: the vendors that make
/// models, not those that resell them.
const MAKERS: &[&str] = &[
    "anthropic",
    "openai",
    "gcp.gemini",
    "mistral",
    "xai",
    "deepseek",
    "moonshot",
    "zai",
    "ollama",
];

/// The catalog's entry for `reference` (`vendor/model`). A gateway serves models under an
/// OpenAI-compatible vendor that the catalog does not list there (`openai/claude-sonnet-5-5`
/// through a gateway's address), so such a model takes the entry of the same id at its maker:
/// whether it reasons, its tools, its context window and its name. Requests still go through
/// `vendor`.
pub(in crate::chat) fn catalog_spec(reference: &str) -> Option<&'static ModelSpec> {
    let (_, id) = split_reference(reference)?;
    listed(reference).or_else(|| {
        MAKERS
            .iter()
            .find_map(|maker| listed(&format!("{maker}/{id}")))
    })
}

fn custom_model(vendor: &str, id: &str) -> ModelView {
    let label = info(vendor).map_or(vendor, |p| p.label);
    let spec = catalog_spec(&format!("{vendor}/{id}"));
    ModelView {
        reference: format!("{vendor}/{id}"),
        vendor: vendor.into(),
        provider_label: label.into(),
        id: id.into(),
        name: spec
            .as_ref()
            .map_or_else(|| id.to_string(), |s| s.display_name.clone()),
        reasoning: spec
            .as_ref()
            .is_some_and(|s| !matches!(s.reasoning, ReasoningSupport::None)),
        tools: spec.as_ref().is_none_or(|s| s.tools),
        context_window: spec.and_then(|s| s.context_window),
    }
}

/// Models served by a running Ollama daemon, from its own listing endpoint.
async fn ollama_models(base_url: &str) -> Vec<String> {
    #[derive(Deserialize)]
    struct Tags {
        models: Vec<Tag>,
    }
    #[derive(Deserialize)]
    struct Tag {
        name: String,
    }
    let root = base_url.trim_end_matches('/').trim_end_matches("/v1");
    let client = Pass::app(Purpose::Model).client(root, Duration::from_secs(2));
    let Ok(client) = client else {
        return Vec::new();
    };
    match client.get(format!("{root}/api/tags")).send().await {
        Ok(response) => response
            .json::<Tags>()
            .await
            .map(|tags| tags.models.into_iter().map(|t| t.name).collect())
            .unwrap_or_default(),
        Err(_) => Vec::new(),
    }
}

/// Model ids an OpenAI-compatible server lists at `/v1/models` (llama.cpp's server, LM Studio,
/// vLLM, LocalAI, Jan): the models actually loaded there.
async fn openai_compatible_models(base_url: &str) -> Vec<String> {
    let root = base_url.trim_end_matches('/').trim_end_matches("/v1");
    discover_at(&format!("{root}/v1"), None, Duration::from_secs(2))
        .await
        .unwrap_or_default()
}

/// Listing a draft endpoint must never forward the previous endpoint's credentials.
pub(in crate::chat) async fn discover_models(
    file: &ProvidersFile,
    base_url: &str,
    key: Option<String>,
) -> Result<Vec<String>, ChatError> {
    let default =
        default_base_url("openai").ok_or_else(|| ChatError::Invalid("unavailable".into()))?;
    let settings = file.providers.get("openai");
    let saved = settings
        .and_then(|s| s.base_url.as_deref())
        .unwrap_or(&default);
    let base = match base_url.trim() {
        "" => &default,
        value => value,
    };
    let key = match key.filter(|s| !s.trim().is_empty()) {
        Some(key) => Key::new(&key, base),
        None if base.trim_end_matches('/') == saved.trim_end_matches('/') => {
            key_of("openai", &settings.cloned().unwrap_or_default()).await?
        }
        None => None,
    };
    discover_at(base, key, DISCOVERY_TIMEOUT).await
}

const DISCOVERY_TIMEOUT: Duration = Duration::from_secs(15);

fn models_url(base: &str) -> String {
    format!("{}/models", base.trim_end_matches('/'))
}

async fn discover_at(
    base: &str,
    key: Option<Key>,
    timeout: Duration,
) -> Result<Vec<String>, ChatError> {
    let url = models_url(base);
    let pass = Pass::app(Purpose::Model);
    pass.check(&url)?;
    if key.is_some() {
        egress::check_key(&url)?;
    }
    let client = pass.client(&url, timeout)?.direct();
    request_models(client.get(url), key)
        .await
        .map(|entries| entries.into_iter().map(|e| e.id).collect())
        .map_err(|_| ChatError::Invalid("unavailable".into()))
}

/// The welcome sends the serialized URL it showed the user. Reject anything the parser would
/// silently repair (including backslashes, whitespace, empty userinfo and missing slashes).
fn valid_compatible_address(base: &str) -> bool {
    let Ok(url) = url::Url::parse(base) else {
        return false;
    };
    url.as_str().trim_end_matches('/') == base.trim_end_matches('/')
        && url.has_host()
        && url.username().is_empty()
        && url.password().is_none()
        && url.query().is_none()
        && url.fragment().is_none()
        && (url.scheme() == "https" || (url.scheme() == "http" && egress::on_this_computer(base)))
}

/// Unlike Settings discovery, the welcome must never supply a default endpoint or credential.
pub(in crate::chat) async fn check_compatible_server(
    config_dir: &Path,
    base: &str,
    key: &str,
) -> Result<CompatibleModels, ChatError> {
    if !valid_compatible_address(base) {
        return Err(ChatError::Invalid("invalid-address".into()));
    }
    if key.trim().is_empty() {
        return Err(ChatError::Invalid("empty".into()));
    }
    let url = models_url(base);
    egress::check_in(config_dir, Purpose::Model, &url)
        .map_err(|blocked| ChatError::Invalid(blocked.code()))?;
    let client = Pass::new(config_dir, Purpose::Model)
        .client(&url, DISCOVERY_TIMEOUT)
        .map_err(|_| ChatError::Invalid("failed".into()))?
        .direct();
    let mut entries = request_models(client.get(&url), Key::new(key, &url))
        .await
        .map_err(|code| ChatError::Invalid(code.into()))?;
    // Saving trims model ids. Only offer ids that will survive that round trip unchanged.
    entries.retain(|e| e.id.trim() == e.id && !e.id.contains(char::is_control));
    if entries.is_empty() {
        return Err(ChatError::Invalid("no-models".into()));
    }
    Ok(compatible::offer(entries))
}

/// Both discovery paths use a direct client. Keep transport details and response bodies private.
async fn request_models(
    mut request: egress::Request,
    key: Option<Key>,
) -> Result<Vec<compatible::Entry>, &'static str> {
    #[derive(Deserialize)]
    struct List {
        data: Vec<compatible::Entry>,
    }
    if let Some(key) = &key {
        request = request.bearer(key);
    }
    let transport_error = |e: egress::Failed| {
        if e.is_unreached() {
            "unreachable"
        } else {
            "failed"
        }
    };
    let response = request.send().await.map_err(transport_error)?;
    if matches!(response.status().as_u16(), 401 | 403) {
        return Err("refused");
    }
    if !response.status().is_success() {
        return Err("failed");
    }
    let list = response.json::<List>().await;
    let list = list.map_err(|e| transport_error(egress::Failed::Http(e)))?;
    let mut seen = std::collections::HashSet::new();
    Ok(list
        .data
        .into_iter()
        .filter(|e| !e.id.trim().is_empty() && seen.insert(e.id.clone()))
        .collect())
}

/// The models one ready provider offers. A local server's own listing replaces the catalog's,
/// which names models the user may not have pulled; the ids the user typed are added.
async fn provider_models(provider: &ProviderInfo, settings: &ProviderSettings) -> Vec<ModelView> {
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
    } else if provider.local {
        openai_compatible_models(&base())
            .await
            .iter()
            .map(|id| custom_model(provider.vendor, id))
            .collect()
    } else {
        catalog_models(provider.vendor)
    };
    for id in &settings.custom_models {
        if !models.iter().any(|m| &m.id == id) {
            models.push(custom_model(provider.vendor, id));
        }
    }
    naming::by_server(models, provider.vendor, settings)
}

/// The models of one cloud provider, without asking the network: its catalogue and the ids the
/// user typed.
pub(in crate::chat::models) fn cloud_provider_models(
    file: &ProvidersFile,
    vendor: &str,
) -> Vec<ModelView> {
    if vendor == "mistral" {
        if let Some(inventory) = mistral::inventory(file) {
            return inventory.views();
        }
    }
    let mut models = catalog_models(vendor);
    let settings = file.providers.get(vendor).cloned().unwrap_or_default();
    for id in &settings.custom_models {
        if !models.iter().any(|m| &m.id == id) {
            models.push(custom_model(vendor, id));
        }
    }
    if vendor == "mistral" {
        models.retain(|m| !mistral::specialist(&m.id));
    }
    naming::by_server(models, vendor, &settings)
}

/// Recheck the submitted native model without probing a server or substituting a provider.
pub(in crate::chat) fn project_model(file: &ProvidersFile, reference: &str) -> bool {
    let Some((vendor, _)) = split_reference(reference) else {
        return false;
    };
    let Some(provider) = info(vendor) else {
        return false;
    };
    if !file
        .providers
        .get(vendor)
        .is_some_and(|settings| is_ready(vendor, settings))
    {
        return false;
    }
    // Local servers publish their model list dynamically. The engine connects by exact ID.
    if provider.local {
        return catalog_spec(reference).is_none_or(|model| model.tools);
    }
    cloud_provider_models(file, vendor)
        .iter()
        .any(|m| m.reference == reference && m.tools)
}

/// Every model of every ready provider.
pub(in crate::chat) async fn models(file: &ProvidersFile) -> Vec<ModelView> {
    let ready = PROVIDERS.iter().filter_map(|provider| {
        let settings = file.providers.get(provider.vendor)?;
        is_ready(provider.vendor, settings).then_some((provider, settings))
    });
    // Asked together: each server on this computer may take its two seconds to answer.
    let asked = ready.map(|(provider, settings)| async move {
        if provider.local {
            provider_models(provider, settings).await
        } else {
            cloud_provider_models(file, provider.vendor)
        }
    });
    let mut out = join_all(asked).await.concat();
    // Coding agent programs installed on this computer.
    out.extend(crate::chat::agent_cli::installed());
    // Automático, routed among the profiles, once there is a model to route to: an external
    // agent is not one.
    if out
        .iter()
        .any(|m| !crate::chat::agent_process::is_external(&m.vendor))
    {
        out.push(crate::chat::router::model_view());
    }
    out
}

/// Splits `vendor/model` at the first `/`; model ids can hold more (`openrouter/a/b`).
pub(in crate::chat) fn split_reference(reference: &str) -> Option<(&str, &str)> {
    reference
        .split_once('/')
        .filter(|(vendor, model)| !vendor.is_empty() && !model.is_empty())
}

/// The model `reference` names, connected with `key` at the person's address or the service's own.
/// `pass` is asked before each request of its client.
pub(in crate::chat::models) fn connect(
    reference: &str,
    settings: &ProviderSettings,
    key: Option<Key>,
    pass: Pass,
) -> Result<DynModel<Completion>, ChatError> {
    let (vendor, _) = split_reference(reference)
        .ok_or_else(|| format!("`{reference}` is not vendor/model"))
        .map_err(ChatError::Invalid)?;
    if key.is_none() && requires_key(vendor) {
        return Err(ChatError::Invalid(format!(
            "Add an API key for {} in Settings → Model.",
            info(vendor).map_or(vendor, |p| p.label)
        )));
    }
    let base = normalize_base_url(vendor, &address_of(vendor, settings));
    let (pass, text) = match &key {
        Some(key) => (pass.carrying(key), key.open(&base)?),
        None => (pass, ""),
    };
    // Both said, also with no key: what is left out rig takes from the environment, which the
    // settings do not show.
    let options = ConnectOptions::new()
        .api_key(text.to_string())
        .http(pass.rig(&base)?)
        .base_url(base);
    catalog()
        .connect_with(reference, options)
        .map_err(ChatError::internal)
}

/// Whether the catalog says `reference` can reason, so a "think" request is not refused.
pub(in crate::chat) fn supports_reasoning(reference: &str) -> bool {
    catalog_spec(reference).is_some_and(|spec| !matches!(spec.reasoning, ReasoningSupport::None))
}

/// The level nearest to `wanted` that `reference` takes, the lower of two as near; `None` when it
/// takes none. A level it does not take fails the whole request.
pub(in crate::chat) fn effort_for(reference: &str, wanted: Effort) -> Option<Effort> {
    let Some(levels) = catalog_spec(reference).and_then(|spec| spec.reasoning.levels()) else {
        return Some(wanted);
    };
    let far = |level: &Effort| (*level as i32 - wanted as i32).abs();
    let by_distance = |level: &Effort| (far(level), *level as i32);
    levels.iter().copied().min_by_key(by_distance)
}

#[cfg(test)]
mod compatible_tests;

#[cfg(test)]
mod patience_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn discovery_preserves_gateway_paths_and_ignores_duplicate_ids() {
        let app = axum::Router::new().route(
            "/gateway/v1/models",
            axum::routing::get(|headers: axum::http::HeaderMap| async move {
                assert!(!headers.contains_key("authorization"));
                axum::Json(serde_json::json!({"data":[{"id":"a/b"},{"id":""},{"id":"a/b"}]}))
            }),
        );
        let listener = tokio::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0))
            .await
            .unwrap();
        let base = format!("http://{}/gateway/v1/", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let mut file = ProvidersFile::default();
        file.providers.entry("openai".into()).or_default().has_key = true;
        assert_eq!(discover_models(&file, &base, None).await.unwrap(), ["a/b"]);
        assert!(discover_models(&file, &format!("{base}missing"), None)
            .await
            .is_err());
    }

    #[tokio::test]
    async fn local_openai_compatible_servers_list_their_models() {
        let app = axum::Router::new().route(
            "/v1/models",
            axum::routing::get(|| async { axum::Json(serde_json::json!({ "object": "list", "data": [{ "id": "qwen3-8b-q4" }, { "id": "llama-3.2-3b" }] })) }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        // With or without /v1 in the address the user typed.
        assert_eq!(
            openai_compatible_models(&format!("http://{addr}/v1")).await,
            ["qwen3-8b-q4", "llama-3.2-3b"]
        );
        assert_eq!(
            openai_compatible_models(&format!("http://{addr}"))
                .await
                .len(),
            2
        );
        assert!(
            openai_compatible_models("http://127.0.0.1:9")
                .await
                .is_empty(),
            "a server that is off lists nothing"
        );
    }

    #[tokio::test]
    async fn local_servers_are_asked_together() {
        // Each server answers only once both have been asked: asked in turn, the first would
        // give up after its two seconds and list nothing.
        let both = std::sync::Arc::new(tokio::sync::Barrier::new(2));
        let mut file = ProvidersFile::default();
        for (vendor, path, list) in [
            (
                "ollama",
                "/api/tags",
                serde_json::json!({"models":[{"name":"gemma"}]}),
            ),
            (
                "llamacpp",
                "/v1/models",
                serde_json::json!({"data":[{"id":"qwen"}]}),
            ),
        ] {
            let both = both.clone();
            let answer = move || async move {
                both.wait().await;
                axum::Json(list)
            };
            let app = axum::Router::new().route(path, axum::routing::get(answer));
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let base = format!("http://{}/v1", listener.local_addr().unwrap());
            tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
            let settings = file.providers.entry(vendor.into()).or_default();
            settings.enabled = true;
            settings.base_url = Some(base);
        }
        let models = local_provider_models(&file).await;
        let found: Vec<&str> = models.iter().map(|m| m.reference.as_str()).collect();
        assert_eq!(found, ["ollama/gemma", "llamacpp/qwen"]);
    }

    #[test]
    fn curated_providers_are_known_to_rig() {
        for provider in PROVIDERS {
            assert!(
                ProviderId::catalog(provider.vendor).is_some(),
                "rig does not know {}",
                provider.vendor
            );
        }
    }

    #[test]
    fn cloud_providers_need_keys_and_local_ones_do_not() {
        assert!(requires_key("openai"));
        assert!(requires_key("anthropic"));
        assert!(!requires_key("ollama"));
    }

    #[test]
    fn catalog_lists_chat_models() {
        let models = catalog_models("openai");
        assert!(!models.is_empty());
        assert!(models
            .iter()
            .all(|m| m.reference.starts_with("openai/") && m.tools));
    }

    #[test]
    fn base_urls_follow_the_dialect() {
        // xAI's paths carry /v1, so a pasted /v1 is dropped; OpenAI's base keeps it.
        assert_eq!(
            normalize_base_url("xai", "https://gw.example/v1/"),
            "https://gw.example"
        );
        assert_eq!(
            normalize_base_url("openai", "https://gw.example/v1"),
            "https://gw.example/v1"
        );
        assert_eq!(
            normalize_base_url("ollama", "http://box:11434/v1"),
            "http://box:11434/v1"
        );
        // DeepSeek sends to {base}/chat/completions: a gateway's /v1 stays (a 404 otherwise).
        assert_eq!(
            normalize_base_url("deepseek", "https://gw.example/v1"),
            "https://gw.example/v1"
        );
        // Mistral's paths carry /v1, like xAI's.
        assert_eq!(
            normalize_base_url("mistral", "https://gw.example/v1"),
            "https://gw.example"
        );
        assert_eq!(
            default_base_url("ollama").as_deref(),
            Some("http://localhost:11434/v1")
        );
    }

    #[test]
    fn references_split_at_the_first_slash() {
        assert_eq!(
            split_reference("openrouter/meta/llama"),
            Some(("openrouter", "meta/llama"))
        );
        assert_eq!(split_reference("openai"), None);
        assert_eq!(split_reference("/x"), None);
    }

    #[test]
    fn a_missing_key_is_reported_before_connecting() {
        if keys::env_key("openai").is_some() {
            return; // a developer's own key would satisfy it
        }
        let settings = ProviderSettings::default();
        let error = connect("openai/gpt-5.5", &settings, None, egress::only_here()).unwrap_err();
        assert!(error.to_string().contains("OpenAI"), "{error}");
    }

    #[test]
    fn a_keyed_provider_connects_without_network() {
        let model = connect(
            "openai/gpt-5.5",
            &ProviderSettings::default(),
            Key::new("sk-test", "https://api.openai.com/v1"),
            egress::only_here(),
        );
        assert!(model.is_ok(), "{:?}", model.err());
    }

    #[test]
    fn readiness_needs_enabled_and_a_key_when_required() {
        let mut settings = ProviderSettings {
            enabled: true,
            ..Default::default()
        };
        assert_eq!(
            is_ready("openai", &settings),
            keys::env_key("openai").is_some()
        );
        assert!(is_ready("ollama", &settings));
        settings.has_key = true;
        assert!(is_ready("openai", &settings));
        settings.enabled = false;
        assert!(!is_ready("openai", &settings));
    }

    #[test]
    fn every_model_is_asked_for_an_effort_it_takes() {
        use Effort::{High, Low, Max, Medium, Minimal, XHigh};
        for spec in catalog().iter().filter(|spec| spec.reasoning.supported()) {
            let reference = format!("{}/{}", spec.provider.vendor(), spec.id);
            for wanted in [Low, Medium, High, XHigh] {
                let level = effort_for(&reference, wanted);
                let refused = level.and_then(|level| spec.reasoning.refusal(&level.into()));
                assert_eq!(refused, None, "{reference} {wanted:?}");
            }
        }
        let flash = |wanted| effort_for("mistral/zai-glm-5-3-flash", wanted);
        assert_eq!(
            catalog_spec("mistral/zai-glm-5-3-flash")
                .unwrap()
                .reasoning
                .levels(),
            Some(&[Low, High, Max][..])
        );
        assert_eq!(
            [Minimal, Medium, High, XHigh].map(flash),
            [Low, Low, High, High].map(Some)
        );
        assert_eq!(effort_for("openai/house-model-7", Medium), Some(Medium));
    }

    #[test]
    fn the_environments_key_stays_with_the_service_it_is_for() {
        if !crate::chat::audit::isolated_with_env(
            "the_environments_key_stays_with_the_service_it_is_for",
            &[("OPENAI_API_KEY", "synthetic-local-fixture")],
        ) {
            return;
        }
        let at = |address: Option<&str>| ProviderSettings {
            enabled: true,
            base_url: address.map(Into::into),
            ..Default::default()
        };
        let own = default_base_url("openai").unwrap();
        for same in [None, Some(""), Some(own.as_str())] {
            assert_eq!(env_key_for("openai", &at(same)), Some("OPENAI_API_KEY"));
            assert!(is_ready("openai", &at(same)));
        }
        for other in ["https://gateway.example/v1", "http://api.openai.com/v1"] {
            assert_eq!(env_key_for("openai", &at(Some(other))), None, "{other}");
            assert!(!is_ready("openai", &at(Some(other))));
            let error = connect(
                "openai/gpt-5.5",
                &at(Some(other)),
                None,
                egress::only_here(),
            );
            let error = error.unwrap_err();
            assert!(error.to_string().contains("OpenAI"), "{error}");
        }
    }

    #[test]
    fn gateway_models_take_their_makers_catalog_entry() {
        // The gateway rule allows these: Sonnet and Haiku (Anthropic's rows) and qwen3.8 (Ollama's).
        for reference in [
            "openai/claude-sonnet-5-5",
            "openai/claude-haiku-5-5",
            "openai/qwen3.8",
        ] {
            assert!(supports_reasoning(reference), "{reference}");
        }
        let sonnet = custom_model("openai", "claude-sonnet-5-5");
        assert!(sonnet.reasoning && sonnet.tools);
        assert_eq!(sonnet.name, "Claude Sonnet 5.5");
        assert!(sonnet.context_window.is_some());
        // A model no vendor lists stays as before: no reasoning, named by its id.
        assert!(!supports_reasoning("openai/house-model-7"));
        let unknown = custom_model("openai", "house-model-7");
        assert!(!unknown.reasoning);
        assert_eq!(unknown.name, "house-model-7");
    }

    #[test]
    fn a_listed_model_keeps_its_own_entry() {
        assert_eq!(
            catalog_spec("anthropic/claude-haiku-5-5").map(|s| s.provider.vendor()),
            Some("anthropic")
        );
        assert_eq!(
            catalog_spec("openai/claude-haiku-5-5").map(|s| s.provider.vendor()),
            Some("anthropic")
        );
    }
}
