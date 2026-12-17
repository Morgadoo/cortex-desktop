//! Model profiles: Rápido, Equilibrado and Inteligente, and the "Privado (no computador)" switch.
//!
//! Someone new does not know which of a provider's models to pick, so the composer offers three
//! intents instead (report 04 §4, the canonical vision §3). A profile is a model reference,
//! `profile/fast`, `profile/balanced` or `profile/smart`, that the backend turns into a real model
//! for every turn and errand ([`resolve`]): changing the profile changes the model used. Each cloud
//! provider has its own profile → model map, chosen from its models by name unless the user set
//! one; with Privado on, the three profiles use models on this computer and never the cloud.

use crate::chat::error::ChatError;
use crate::chat::providers::{self, ModelView, ProvidersFile};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

/// The start of every profile reference.
pub const PREFIX: &str = "profile/";

/// One of the three model profiles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, schemars::JsonSchema)]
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

/// Whether the local model `id` is `profile`'s provisional default, however its server names it:
/// `qwen3.5:4b`, `Qwen3.5-4B-Q4_K_M` and `unsloth/qwen3.5-4b-gguf` are all Rápido's.
fn is_default(profile: Profile, id: &str) -> bool {
    let default = crate::chat::local_models::provisional_default(profile);
    let compact: String = id
        .to_lowercase()
        .chars()
        .filter(|c| !matches!(c, '-' | '_' | ':' | '/' | ' '))
        .collect();
    compact.contains(default.family) && size(id) == Some(default.billions)
}

/// The model `profile` uses with Privado on, among `models` (those on this computer): the user's
/// choice, else the profile's provisional default if it is there, else by size: the smallest for
/// Rápido, the largest for Inteligente, the middle one for Equilibrado. Never a cloud model.
pub fn pick_local(
    profile: Profile,
    settings: &ProfileSettings,
    models: &[ModelView],
) -> Option<String> {
    if let Some(reference) = settings.local.get(profile) {
        return Some(reference.to_string());
    }
    let mut local: Vec<&ModelView> = models.iter().filter(|m| is_local(m)).collect();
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

/// A model that runs on this computer: a local server's or a built-in one.
fn is_local(model: &ModelView) -> bool {
    model.vendor == crate::chat::local_models::VENDOR
        || providers::info(&model.vendor).is_some_and(|p| p.local)
}

/// Whether the model `reference` (`vendor/model`) runs on this computer: the built-in runtime or
/// a local server. What a chat on such a model says can then stay on the computer.
pub(crate) fn runs_here(reference: &str) -> bool {
    providers::split_reference(reference).is_some_and(|(vendor, _)| {
        vendor == crate::chat::local_models::VENDOR
            || providers::info(vendor).is_some_and(|p| p.local)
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
    pick_local(profile, &file.profiles, &local_models(&file).await)
}

pub(crate) const NO_LOCAL: &str = "There is no model on this computer for this profile yet. Set one up under Settings → Providers & models, or turn off Private.";
pub(crate) const NO_CLOUD: &str = "Set up a provider under Settings → Providers & models first.";

/// The model `profile` stands for now, as a `vendor/model` reference.
pub async fn resolve(config_dir: &Path, profile: Profile) -> Result<String, ChatError> {
    let file = providers::load(config_dir);
    if file.profiles.private {
        let models = local_models(&file).await;
        return pick_local(profile, &file.profiles, &models)
            .ok_or_else(|| ChatError::Invalid(NO_LOCAL.into()));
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
    let local = Profile::ALL
        .into_iter()
        .map(|p| {
            choice(
                p,
                pick_local(p, &file.profiles, &local_models),
                &local_models,
            )
        })
        .collect();
    ProfilesView {
        providers: providers::ready_cloud_vendors(&file)
            .into_iter()
            .map(str::to_string)
            .collect(),
        settings: file.profiles,
        provider,
        cloud,
        local,
        cloud_models,
        local_models,
    }
}

#[cfg(test)]
mod tests;
