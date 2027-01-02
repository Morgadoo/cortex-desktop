//! Model profiles: Rápido, Equilibrado and Inteligente, and the "Privado (no computador)" switch.
//!
//! Someone new does not know which of a provider's models to pick, so the composer offers three
//! intents instead (report 04 §4, the canonical vision §3). A profile is a model reference,
//! `profile/fast`, `profile/balanced` or `profile/smart`, that the backend turns into a real model
//! for every turn and errand ([`resolve`]): changing the profile changes the model used. Each cloud
//! provider has its own profile → model map, chosen from its models by name unless the user set
//! one; with Privado on, the three profiles use models on this computer and never the cloud.

use crate::chat::error::ChatError;
use crate::chat::models::own_server::OwnServer;
use crate::chat::providers::{self, ModelView, ProvidersFile};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

/// The start of every profile reference.
pub const PREFIX: &str = "profile/";

/// One of the three model profiles.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Hash,
    PartialOrd,
    Ord,
    Serialize,
    Deserialize,
    schemars::JsonSchema,
)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum Profile {
    /// Rápido: short answers, rewrites, translations.
    Fast,
    /// Equilibrado: everyday writing, summaries, explanations.
    Balanced,
    /// Inteligente: hard problems, code, analysis.
    Smart,
}

impl Profile {
    pub const ALL: [Profile; 3] = [Profile::Fast, Profile::Balanced, Profile::Smart];

    fn id(self) -> &'static str {
        match self {
            Profile::Fast => "fast",
            Profile::Balanced => "balanced",
            Profile::Smart => "smart",
        }
    }

    /// `profile/<id>`.
    pub fn reference(self) -> String {
        format!("{PREFIX}{}", self.id())
    }

    /// The profile a model reference names, if it names one.
    pub fn parse(reference: &str) -> Option<Profile> {
        let id = reference.strip_prefix(PREFIX)?;
        Profile::ALL.into_iter().find(|p| p.id() == id)
    }

    /// Where to look when the provider has no model for this profile: the nearest profile first.
    fn fallbacks(self) -> [Profile; 3] {
        match self {
            Profile::Fast => [Profile::Fast, Profile::Balanced, Profile::Smart],
            Profile::Balanced => [Profile::Balanced, Profile::Smart, Profile::Fast],
            Profile::Smart => [Profile::Smart, Profile::Balanced, Profile::Fast],
        }
    }
}

/// A model for each profile; `None` leaves the choice to the app.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", default)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct ProfileModels {
    pub fast: Option<String>,
    pub balanced: Option<String>,
    pub smart: Option<String>,
}

impl ProfileModels {
    fn get(&self, profile: Profile) -> Option<&str> {
        match profile {
            Profile::Fast => &self.fast,
            Profile::Balanced => &self.balanced,
            Profile::Smart => &self.smart,
        }
        .as_deref()
        .map(str::trim)
        .filter(|m| !m.is_empty())
    }

    /// Empty choices dropped, and none that points at another profile or at Auto (no loops).
    fn cleaned(self) -> Self {
        let clean = |m: Option<String>| {
            m.map(|m| m.trim().to_string()).filter(|m| {
                !m.is_empty() && !m.starts_with(PREFIX) && m != crate::chat::router::AUTO
            })
        };
        ProfileModels {
            fast: clean(self.fast),
            balanced: clean(self.balanced),
            smart: clean(self.smart),
        }
    }
}

/// The profiles' settings, kept in `chat/providers.json`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", default)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct ProfileSettings {
    /// "Privado (no computador)": the profiles use models on this computer only.
    pub private: bool,
    /// "In Private, allow internet search" (advanced, off): with Privado on, `web_search` may still
    /// reach the chosen engine. Nothing else leaves (`egress.rs`).
    pub private_web_search: bool,
    /// The cloud provider the profiles use; when unset, the default model's, else the first
    /// one set up.
    pub provider: Option<String>,
    /// Per cloud vendor, the model id the user chose for each profile.
    pub cloud: BTreeMap<String, ProfileModels>,
    /// With Privado on, the model reference (`ollama/…`, `llamacpp/…`, `local/…`) for each profile.
    pub local: ProfileModels,
}

impl ProfileSettings {
    /// What is saved: empty and looping choices dropped.
    pub fn cleaned(self) -> Self {
        ProfileSettings {
            private: self.private,
            private_web_search: self.private_web_search,
            provider: self.provider.filter(|p| !p.trim().is_empty()),
            cloud: self
                .cloud
                .into_iter()
                .map(|(vendor, models)| (vendor, models.cleaned()))
                .filter(|(_, models)| models != &ProfileModels::default())
                .collect(),
            local: self.local.cleaned(),
        }
    }
}

/// The profile a model id suggests by its name; `None` for a name that says nothing.
fn classify(id: &str) -> Option<Profile> {
    let id = id.to_lowercase();
    let words: Vec<&str> = id.split(|c: char| !c.is_ascii_alphanumeric()).collect();
    let has = |list: &[&str]| words.iter().any(|w| list.contains(w));
    if has(&[
        "haiku", "mini", "nano", "flash", "lite", "small", "instant", "fast",
    ]) {
        Some(Profile::Fast)
    } else if has(&["opus", "pro", "large", "ultra", "reasoner"]) {
        Some(Profile::Smart)
    } else if has(&["sonnet", "medium"]) {
        Some(Profile::Balanced)
    } else {
        None
    }
}

/// The version numbers in a model id (`claude-haiku-5-5` → [5, 5]), for "newest first". Dates
/// (`20241022`) are not versions: a dated snapshot is not newer than its family.
fn version(id: &str) -> Vec<u32> {
    id.split(|c: char| !c.is_ascii_digit())
        .filter_map(|n| n.parse::<u32>().ok())
        .filter(|n| *n < 1000)
        .collect()
}

/// Newest first, then the shorter id (an alias before its dated snapshots).
fn newest_first(a: &str, b: &str) -> std::cmp::Ordering {
    version(b)
        .cmp(&version(a))
        .then(a.len().cmp(&b.len()))
        .then(a.cmp(b))
}

/// The cloud provider the profiles use: the one set for them if it is still set up, else the
/// default model's provider, else the first set up. `None` when no cloud provider is ready.
pub fn cloud_provider(file: &ProvidersFile) -> Option<String> {
    let ready = providers::ready_cloud_vendors(file);
    let default_vendor = file
        .default_model
        .as_deref()
        .and_then(providers::split_reference)
        .map(|(vendor, _)| vendor);
    [file.profiles.provider.as_deref(), default_vendor]
        .into_iter()
        .flatten()
        .find(|v| ready.contains(v))
        .or_else(|| ready.first().copied())
        .map(str::to_string)
}

/// The model `profile` uses with the cloud provider `vendor`, among `models` (that provider's).
/// The user's choice wins, as typed; otherwise the ids the user added for the provider when there
/// are any (a gateway serves those, whatever the catalogue says), else the catalogue's.
pub fn pick_cloud(
    profile: Profile,
    file: &ProvidersFile,
    vendor: &str,
    models: &[ModelView],
) -> Option<String> {
    if let Some(id) = file.profiles.cloud.get(vendor).and_then(|m| m.get(profile)) {
        return Some(format!("{vendor}/{id}"));
    }
    if vendor == "mistral" {
        if let Some(inventory) = providers::mistral::inventory(file) {
            return inventory.automatic(profile);
        }
    }
    let custom = file
        .providers
        .get(vendor)
        .map(|s| s.custom_models.as_slice())
        .unwrap_or_default();
    let ids: Vec<&str> = models
        .iter()
        .filter(|m| m.vendor == vendor)
        .filter(|m| custom.is_empty() || custom.contains(&m.id))
        .map(|m| m.id.as_str())
        .collect();
    auto_pick(profile, &ids).map(|id| format!("{vendor}/{id}"))
}

/// The automatic choice among `ids`: the newest that fits the profile, else the nearest profile's.
fn auto_pick<'a>(profile: Profile, ids: &[&'a str]) -> Option<&'a str> {
    let of = |tier: Profile| {
        let mut fits: Vec<&str> = ids
            .iter()
            .copied()
            .filter(|id| classify(id) == Some(tier))
            .collect();
        fits.sort_by(|a, b| newest_first(a, b));
        if tier == Profile::Balanced {
            // A name that says nothing is an everyday model, after those that say so.
            let mut plain: Vec<&str> = ids
                .iter()
                .copied()
                .filter(|id| classify(id).is_none())
                .collect();
            plain.sort_by(|a, b| newest_first(a, b));
            fits.extend(plain);
        }
        fits.first().copied()
    };
    profile.fallbacks().into_iter().find_map(of)
}

/// The size in billions of parameters a local model's id gives (`qwen3.5:4b` → 4,
/// `gemma-4-26b-a4b` → 26), if it gives one.
pub(crate) fn size(id: &str) -> Option<f64> {
    id.to_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric() && c != '.')
        .find_map(|w| w.strip_suffix('b').and_then(|n| n.parse::<f64>().ok()))
}

/// Whether the local model `id` is `profile`'s default, however its server names it:
/// `qwen3.5:4b`, `Qwen3.5-4B-Q4_K_M` and `unsloth/qwen3.5-4b-gguf` are all Rápido's.
fn is_default(profile: Profile, id: &str) -> bool {
    let default = crate::chat::local_models::profile_default(profile);
    same_model(id, default.family, default.billions)
}

/// Whether the model id names `family` at `billions`, separators aside.
fn same_model(id: &str, family: &str, billions: f64) -> bool {
    let compact: String = id
        .to_lowercase()
        .chars()
        .filter(|c| !matches!(c, '-' | '_' | ':' | '/' | ' '))
        .collect();
    compact.contains(family) && size(id) == Some(billions)
}

/// The model the person chose for `profile` with Privado on, while it runs on this computer.
fn chosen_here(profile: Profile, file: &ProvidersFile) -> Option<String> {
    let chosen = file.profiles.local.get(profile)?;
    runs_here(file, chosen).then(|| chosen.to_string())
}

/// The model `profile` uses with Privado on, among `models` (those on this computer): the user's
/// choice, else the profile's default if it is there, else by size: the smallest for
/// Rápido, the largest for Inteligente, the middle one for Equilibrado. Never a cloud model.
pub(crate) fn pick_local(
    profile: Profile,
    file: &ProvidersFile,
    models: &[ModelView],
) -> Option<String> {
    if let Some(reference) = chosen_here(profile, file) {
        return Some(reference);
    }
    let mut local: Vec<&ModelView> = models
        .iter()
        .filter(|m| runs_here(file, &m.reference))
        .collect();
    if local.is_empty() {
        return None;
    }
    if let Some(model) = local.iter().find(|m| is_default(profile, &m.id)) {
        return Some(model.reference.clone());
    }
    // Sized models from small to large; those without a size after them.
    local.sort_by(|a, b| match (size(&a.id), size(&b.id)) {
        (Some(x), Some(y)) => x.total_cmp(&y),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => a.id.cmp(&b.id),
    });
    let at = match profile {
        Profile::Fast => 0,
        Profile::Balanced => local.len() / 2,
        Profile::Smart => local.len() - 1,
    };
    Some(local[at].reference.clone())
}

/// What the hardware table says a profile uses on this computer (R5.4).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Here {
    /// No detection stored and none possible: the choice is made among what is there.
    Unknown,
    /// This computer's tier has no model for the profile: "Não disponível neste computador".
    Unavailable,
    /// The catalogue model, by id.
    Model(&'static str),
}

/// Whether the local model `id` is the catalogue model `entry`, however its server names it:
/// `local/qwen3.5-4b`, or `qwen3.5:4b` on Ollama.
fn is_model(entry: &crate::chat::local_models::Entry, model: &ModelView) -> bool {
    if model.vendor == crate::chat::local_models::VENDOR {
        return model.id == entry.id;
    }
    entry
        .llama
        .as_ref()
        .is_some_and(|l| same_model(&model.id, l.family, l.billions))
}

/// The model `profile` uses with Privado on, given what the hardware table says (`here`): the
/// user's choice, else the table's model when it is here (built in or on a local server), else
/// [`pick_local`] among what is there, so Privado keeps working while the download is offered.
/// `None` when the table has no model for the profile on this computer.
pub(crate) fn pick_private(
    profile: Profile,
    file: &ProvidersFile,
    models: &[ModelView],
    here: Here,
) -> Option<String> {
    if let Some(reference) = chosen_here(profile, file) {
        return Some(reference);
    }
    let id = match here {
        Here::Unknown => return pick_local(profile, file, models),
        Here::Unavailable => return None,
        Here::Model(id) => id,
    };
    let found = crate::chat::local_models::entry(id).and_then(|entry| {
        let local = || models.iter().filter(|m| runs_here(file, &m.reference));
        // The built-in copy first, then a local server's.
        local()
            .find(|m| m.vendor == crate::chat::local_models::VENDOR && is_model(entry, m))
            .or_else(|| local().find(|m| is_model(entry, m)))
    });
    match found {
        Some(m) => Some(m.reference.clone()),
        None => pick_local(profile, file, models),
    }
}

/// What the hardware table says `profile` uses here, from the stored detection; with `detect`,
/// detecting once when none is stored (Privado is on: the person asked for local models).
pub(crate) async fn here(profile: Profile, detect: bool) -> Here {
    let Ok(root) = crate::chat::local_models::root() else {
        return Here::Unknown;
    };
    let stored = if detect {
        crate::chat::local_models::device::probe::stored_with_hardware(&root).await
    } else {
        crate::chat::local_models::device::load(&root)
    };
    match stored.model_for(profile) {
        None => Here::Unknown,
        Some(None) => Here::Unavailable,
        Some(Some(id)) => Here::Model(id),
    }
}

/// Whether the model `reference` (`vendor/model`) runs on this computer: the one function that
/// decides, for Privado, confidential content, the privacy filter, the record of what left and
/// the price. The built-in runtime does; Ollama and the local servers do while the address `file`
/// gives them is this computer. An OpenAI-compatible server does not, even at such an address: it
/// may be a gateway that hands the text on.
pub(crate) fn runs_here(file: &ProvidersFile, reference: &str) -> bool {
    providers::split_reference(reference).is_some_and(|(vendor, _)| {
        vendor == crate::chat::local_models::VENDOR
            || providers::info(vendor).is_some_and(|p| p.local)
                && OwnServer::of(file, reference).is_some_and(|server| server.is_here())
    })
}

/// The model a chat starts on: the one the person chose, while it exists; else Equilibrado once
/// there is a model for it; else the first model the person set up. Never an external agent
/// (Claude Agent, Codex…) just because its program is installed (U2-03): it answers with its own
/// account and tools, so it is used only when picked.
pub(in crate::chat) fn default_model(saved: Option<&str>, models: &[ModelView]) -> Option<String> {
    let balanced = Profile::Balanced.reference();
    saved
        .filter(|d| models.iter().any(|m| m.reference == *d))
        .map(str::to_string)
        .or_else(|| {
            models
                .iter()
                .any(|m| m.reference == balanced)
                .then_some(balanced)
        })
        .or_else(|| {
            models
                .iter()
                .find(|m| !crate::chat::agent_process::is_external(&m.vendor))
                .map(|m| m.reference.clone())
        })
}

/// The models on this computer: local servers' and the downloaded built-in ones.
pub(crate) async fn local_models(file: &ProvidersFile) -> Vec<ModelView> {
    let mut models = providers::local_provider_models(file).await;
    if let Ok(root) = crate::chat::local_models::root() {
        models.extend(crate::chat::local_models::models(&root));
    }
    models
}

/// The model `profile` uses with Privado on, whether or not Privado is on now: what the startup
/// test runs (R5.3).
pub(crate) async fn local_choice(config_dir: &Path, profile: Profile) -> Option<String> {
    let file = providers::load(config_dir);
    let models = local_models(&file).await;
    pick_private(profile, &file, &models, here(profile, true).await)
}

pub(crate) const NO_LOCAL: &str = "There is no model on this computer for this profile yet. Download the one Settings → Model offers for this computer, or turn off Private.";
pub(crate) const NO_CLOUD: &str = "Set up a service under Settings → Model first.";

/// The model `profile` stands for now, as a `vendor/model` reference.
pub async fn resolve(config_dir: &Path, profile: Profile) -> Result<String, ChatError> {
    let file = providers::load(config_dir);
    if file.profiles.private {
        let models = local_models(&file).await;
        let here = here(profile, true).await;
        return pick_private(profile, &file, &models, here).ok_or_else(|| {
            ChatError::Invalid(
                if here == Here::Unavailable {
                    crate::chat::local_models::NOT_HERE
                } else {
                    NO_LOCAL
                }
                .into(),
            )
        });
    }
    let vendor = cloud_provider(&file).ok_or_else(|| ChatError::Invalid(NO_CLOUD.into()))?;
    let models = providers::cloud_provider_models(&file, &vendor);
    pick_cloud(profile, &file, &vendor, &models).ok_or_else(|| ChatError::Invalid(NO_CLOUD.into()))
}

/// The model a reference stands for: a profile's model, or the reference itself.
pub async fn resolve_reference(config_dir: &Path, reference: &str) -> Result<String, ChatError> {
    match Profile::parse(reference) {
        Some(profile) => resolve(config_dir, profile).await,
        None => Ok(reference.to_string()),
    }
}

/// The three profiles as entries of the model list, so a profile can be chosen wherever a model
/// can. The window shows them by their translated names.
pub fn model_views() -> Vec<ModelView> {
    Profile::ALL
        .into_iter()
        .map(|p| ModelView {
            reference: p.reference(),
            vendor: "profile".into(),
            provider_label: "Profiles".into(),
            id: p.id().into(),
            name: match p {
                Profile::Fast => "Fast",
                Profile::Balanced => "Balanced",
                Profile::Smart => "Smart",
            }
            .into(),
            reasoning: false,
            tools: true,
            context_window: None,
        })
        .collect()
}

/// What one profile uses in one mode.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct ProfileChoice {
    pub profile: Profile,
    /// `vendor/model`; `None` when nothing is available.
    pub reference: Option<String>,
    /// The model's name when a listing knows it, else its id.
    pub name: Option<String>,
}

/// What the picker and the settings card show.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct ProfilesView {
    pub settings: ProfileSettings,
    /// The settings file could not be read, so Privado counts as on until it is saved again.
    pub unreadable: bool,
    /// The cloud provider the profiles use now.
    pub provider: Option<String>,
    /// The ready cloud providers the profiles can use.
    pub providers: Vec<String>,
    /// What each profile uses in the cloud, with [`ProfilesView::provider`].
    pub cloud: Vec<ProfileChoice>,
    /// What each profile uses with Privado on.
    pub local: Vec<ProfileChoice>,
    /// The models the provider in use offers, for the settings card's suggestions.
    pub cloud_models: Vec<ModelView>,
    /// The models on this computer, for the settings card's suggestions.
    pub local_models: Vec<ModelView>,
    /// What the hardware table gives each profile here, downloaded or not (R5.4).
    pub here: Vec<HereModel>,
}

fn choice(profile: Profile, reference: Option<String>, models: &[ModelView]) -> ProfileChoice {
    let name = reference.as_ref().map(|r| {
        models.iter().find(|m| &m.reference == r).map_or_else(
            || {
                providers::split_reference(r)
                    .map_or(r.as_str(), |(_, id)| id)
                    .to_string()
            },
            |m| m.name.clone(),
        )
    });
    ProfileChoice {
        profile,
        reference,
        name,
    }
}

/// The profiles' settings and what each profile resolves to, in the cloud and with Privado.
pub async fn view(config_dir: &Path) -> ProfilesView {
    let file = providers::load(config_dir);
    let provider = cloud_provider(&file);
    let cloud_models = provider
        .as_deref()
        .map(|v| providers::cloud_provider_models(&file, v))
        .unwrap_or_default();
    let local_models = local_models(&file).await;
    let cloud = Profile::ALL
        .into_iter()
        .map(|p| {
            let reference = provider
                .as_deref()
                .and_then(|v| pick_cloud(p, &file, v, &cloud_models));
            choice(p, reference, &cloud_models)
        })
        .collect();
    let mut local = Vec::new();
    let mut here_models = Vec::new();
    for p in Profile::ALL {
        let here = here(p, file.profiles.private).await;
        local.push(choice(
            p,
            pick_private(p, &file, &local_models, here),
            &local_models,
        ));
        here_models.push(here_model(p, here));
    }
    ProfilesView {
        providers: providers::ready_cloud_vendors(&file)
            .into_iter()
            .map(str::to_string)
            .collect(),
        settings: file.profiles,
        unreadable: providers::unreadable(config_dir),
        provider,
        cloud,
        local,
        cloud_models,
        local_models,
        here: here_models,
    }
}

/// What the hardware table offers `profile` here, for the Privado row's download offers.
fn here_model(profile: Profile, here: Here) -> HereModel {
    let model = match here {
        Here::Model(id) => crate::chat::local_models::device::Candidate::of(id, profile),
        _ => None,
    };
    let root = crate::chat::local_models::root().ok();
    let installed = model.is_some_and(|m| {
        root.as_deref()
            .is_some_and(|r| crate::chat::local_models::installed_for(r, m.id, m.vision))
    });
    let fits = model.is_some_and(|m| {
        root.as_deref()
            .is_none_or(|r| crate::chat::local_models::device::load(r).fits(&m))
    });
    HereModel {
        profile,
        not_here: here == Here::Unavailable,
        id: model.map(|m| m.id.to_string()),
        name: model.map(|m| m.name.to_string()),
        size_mb: model.map_or(0, |m| m.size_mb()),
        installed,
        fits,
    }
}

/// The model the hardware table gives a profile on this computer (R5.4).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct HereModel {
    pub profile: Profile,
    /// The tier has no model for the profile: "Não disponível neste computador".
    pub not_here: bool,
    /// The catalogue id; `None` when not here or when no detection could be made.
    pub id: Option<String>,
    pub name: Option<String>,
    /// The download in MB, the projector included for Equilibrado.
    pub size_mb: u32,
    /// Downloaded, with the projector when it needs one.
    pub installed: bool,
    /// It fits in the free memory the last detection found; the menu offers only those.
    pub fits: bool,
}

#[cfg(test)]
mod tests;
