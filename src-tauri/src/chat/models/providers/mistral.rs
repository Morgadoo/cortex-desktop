//! Account inventory. Only an explicit check or refresh reaches the network.
use super::{
    address_of, api_root, egress, normalize_base_url, secret_name, Key, Pass, ProviderSettings,
    ProvidersFile, Purpose,
};
use crate::chat::key_check::KeyCheck;
use serde::{Deserialize, Serialize};
use std::path::Path;

const VENDOR: &str = "mistral";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Inventory {
    root: String,
    pub at: String,
    pub models: Vec<Model>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Model {
    pub id: String,
    pub aliases: Vec<String>,
    capabilities: Vec<String>,
    context: Option<u32>,
    preview: bool,
}

impl Model {
    pub(in crate::chat) fn supports(&self, capability: &str) -> bool {
        self.capabilities.iter().any(|c| c == capability)
    }

    fn names(&self) -> impl Iterator<Item = &str> {
        std::iter::once(self.id.as_str()).chain(self.aliases.iter().map(String::as_str))
    }

    fn chat(&self) -> bool {
        self.supports("completion_chat")
            && self.supports("function_calling")
            && !self.names().any(specialist)
    }
}

pub(in crate::chat) fn specialist(id: &str) -> bool {
    id.to_ascii_lowercase().split(['-', '_', '/']).any(|s| {
        matches!(
            s,
            "ocr"
                | "embed"
                | "embedding"
                | "moderation"
                | "tts"
                | "transcribe"
                | "realtime"
                | "fim"
                | "voxtral"
                | "codestral"
        )
    })
}

impl Inventory {
    pub(in crate::chat) fn eligible(&self, id: &str) -> bool {
        self.models
            .iter()
            .any(|m| m.chat() && m.names().any(|name| name == id))
    }

    pub(super) fn views(&self) -> Vec<super::ModelView> {
        self.models
            .iter()
            .filter(|m| m.chat())
            .flat_map(|m| {
                m.names().map(move |id| {
                    let mut view = super::custom_model(VENDOR, id);
                    view.tools = true;
                    view.context_window = m.context.or(view.context_window);
                    view.reasoning |= m.supports("reasoning");
                    view
                })
            })
            .collect()
    }

    pub(in crate::chat) fn automatic(
        &self,
        profile: crate::chat::profiles::Profile,
    ) -> Option<String> {
        use crate::chat::profiles::Profile::*;
        let families = match profile {
            Fast => [
                "mistral-5-nano",
                "mistral-5-0-nano",
                "ministral-8b",
                "ministral-3-8b",
                "mistral-5-flash",
                "mistral-5-0-flash",
                "mistral-small",
                "ministral-3b",
                "ministral-14b",
                "mistral-large",
            ],
            Balanced => [
                "mistral-5-flash",
                "mistral-5-0-flash",
                "mistral-small",
                "mistral-large",
                "mistral-5-nano",
                "mistral-5-0-nano",
                "ministral-8b",
                "ministral-3-8b",
                "ministral-14b",
                "ministral-3b",
            ],
            Smart => [
                "mistral-large",
                "mistral-small",
                "mistral-5-flash",
                "mistral-5-0-flash",
                "ministral-14b",
                "ministral-8b",
                "ministral-3-8b",
                "ministral-3b",
                "mistral-5-nano",
                "mistral-5-0-nano",
            ],
        };
        self.models
            .iter()
            .filter(|m| m.chat() && !m.preview)
            .flat_map(Model::names)
            .filter_map(|name| {
                let rank = families.iter().position(|&family| {
                    name == family
                        || (!family.starts_with("mistral-5-")
                            && name
                                .strip_prefix(family)
                                .is_some_and(|s| s.starts_with('-')))
                })?;
                Some((rank, !name.ends_with("-latest"), name))
            })
            .min()
            .map(|(_, _, id)| format!("{VENDOR}/{id}"))
    }
}

pub(in crate::chat) fn inventory(file: &ProvidersFile) -> Option<&Inventory> {
    let settings = file.providers.get(VENDOR)?;
    let saved = file.mistral_inventory.as_ref()?;
    (settings.has_key && saved.root == root(settings)).then_some(saved)
}

fn root(settings: &ProviderSettings) -> String {
    normalize_base_url(VENDOR, &address_of(VENDOR, settings))
}

fn parse(bytes: &[u8], root: String) -> Result<Inventory, KeyCheck> {
    use serde_json::Value;
    let body: Value = serde_json::from_slice(bytes).map_err(|_| KeyCheck::Failed)?;
    let rows = body["data"].as_array().ok_or(KeyCheck::Failed)?;
    let valid = |id: &str| {
        !id.is_empty()
            && id.len() <= 512
            && !id.contains(char::is_whitespace)
            && !id.contains(char::is_control)
    };
    let mut models = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for row in rows {
        let id = row["id"]
            .as_str()
            .filter(|s| valid(s))
            .ok_or(KeyCheck::Failed)?;
        if !seen.insert(id) {
            continue;
        }
        let status = row["status"].as_str().unwrap_or_default();
        if [
            "archived",
            "internal",
            "deprecated",
            "retired",
            "unavailable",
            "disabled",
        ]
        .iter()
        .any(|&s| status == s || row[s] == true)
            || row["available"] == false
            || row["enabled"] == false
            || row["deprecation"].is_object()
            || row["deprecation"].is_string()
        {
            continue;
        }
        let aliases = row["aliases"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter(|s| valid(s) && *s != id)
            .map(str::to_owned)
            .collect();
        let capabilities = row["capabilities"]
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(_, enabled)| enabled.as_bool() == Some(true))
            .map(|(name, _)| name.clone())
            .collect();
        models.push(Model {
            id: id.into(),
            aliases,
            capabilities,
            context: row["max_context_length"]
                .as_u64()
                .and_then(|n| n.try_into().ok()),
            preview: matches!(
                status,
                "preview" | "public-preview" | "public_preview" | "beta" | "labs"
            ) || row["preview"] == true
                || row["is_preview"] == true
                || row["type"] == "fine-tuned",
        });
    }
    // Explicit entries always win over an alias, including a negative capability.
    let mut aliases = std::collections::HashSet::new();
    for model in &mut models {
        model
            .aliases
            .retain(|a| !seen.contains(a.as_str()) && aliases.insert(a.clone()));
    }
    Ok(Inventory {
        root,
        at: chrono::Utc::now().to_rfc3339(),
        models,
    })
}

pub(in crate::chat) async fn discover(
    dir: &Path,
    settings: &ProviderSettings,
    typed: Option<&str>,
    secrets: &crate::tools::auth::Secrets,
) -> Result<Inventory, KeyCheck> {
    if egress::private_in(dir) {
        return Err(KeyCheck::Unsupported);
    }
    let root = root(settings);
    if !super::valid_compatible_address(&root) {
        return Err(KeyCheck::Failed);
    }
    let url = format!("{root}/v1/models");
    let key = match typed {
        Some(text) => Key::new(text, &url),
        None if settings.has_key => Key::load(secrets, &secret_name(VENDOR), &url)
            .await
            .map_err(|_| KeyCheck::Failed)?,
        None => None,
    }
    .ok_or(KeyCheck::Refused)?;
    let folder = dir.to_owned();
    let pass = Pass::new(dir, Purpose::Model).elsewhere().when(move |_| {
        if egress::private_in(&folder) {
            return Err(crate::chat::error::ChatError::Invalid(
                crate::chat::connect::PRIVATE_CHAT.into(),
            ));
        }
        Ok(())
    });
    let client = pass
        .client(&url, super::DISCOVERY_TIMEOUT)
        .map_err(|_| KeyCheck::Failed)?
        .direct();
    let response = client.get(&url).bearer(&key).send().await.map_err(|e| {
        if e.is_unreached() {
            KeyCheck::Unreachable
        } else {
            KeyCheck::Failed
        }
    })?;
    if matches!(response.status().as_u16(), 401 | 403) {
        return Err(KeyCheck::Refused);
    }
    if !response.status().is_success() {
        return Err(KeyCheck::Failed);
    }
    const LIMIT: usize = 4 * 1024 * 1024;
    let bytes = crate::support::http::read_up_to(response, LIMIT + 1)
        .await
        .map_err(|_| KeyCheck::Failed)?;
    if bytes.len() > LIMIT {
        return Err(KeyCheck::Failed);
    }
    parse(&bytes, root)
}

pub(in crate::chat) fn same_root(a: &ProviderSettings, b: &ProviderSettings) -> bool {
    api_root(VENDOR, a.base_url.as_deref()) == api_root(VENDOR, b.base_url.as_deref())
}

// Setup checks before it knows whether the page is still current. Stage one result in
// memory only; a matching save consumes it. Never retain the typed credential here.
struct Checked {
    dir: std::path::PathBuf,
    generation: Option<String>,
    digest: [u8; 32],
    inventory: Inventory,
}

#[derive(Default)]
pub(in crate::chat) struct Discovery {
    checked: std::sync::Mutex<Option<Checked>>,
    pub(in crate::chat) saving: tokio::sync::Mutex<()>,
}

fn digest(key: &str) -> [u8; 32] {
    use sha2::{Digest, Sha256};
    Sha256::digest(key.trim().as_bytes()).into()
}

pub(in crate::chat) async fn check(
    discovery: &Discovery,
    dir: &Path,
    file: &ProvidersFile,
    key: &str,
    secrets: &crate::tools::auth::Secrets,
) -> KeyCheck {
    let settings = file.providers.get(VENDOR).cloned().unwrap_or_default();
    match discover(dir, &settings, Some(key), secrets).await {
        Ok(inventory) => {
            *discovery.checked.lock().unwrap() = Some(Checked {
                dir: dir.into(),
                generation: file.mistral_generation.clone(),
                digest: digest(key),
                inventory,
            });
            KeyCheck::Valid
        }
        Err(reason) => reason,
    }
}

pub(in crate::chat) fn checked(
    discovery: &Discovery,
    dir: &Path,
    file: &ProvidersFile,
    settings: &ProviderSettings,
    key: &str,
) -> Option<Inventory> {
    discovery
        .checked
        .lock()
        .unwrap()
        .take_if(|c| {
            c.dir == dir
                && c.generation == file.mistral_generation
                && c.inventory.root == root(settings)
                && c.digest == digest(key)
        })
        .map(|c| c.inventory)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::profiles::{pick_cloud, Profile::*};

    #[test]
    fn mistral_five_prefers_short_ids_then_declared_or_versioned_names() {
        use serde_json::json;
        let chat = json!({"completion_chat":true,"function_calling":true});
        let mut file = ProvidersFile::default();
        let settings = file.providers.entry(VENDOR.into()).or_default();
        settings.has_key = true;
        settings.enabled = true;
        let base = root(settings);
        for suffix in ["5", "5-0"] {
            let nano = format!("mistral-{suffix}-nano");
            let flash = format!("mistral-{suffix}-flash");
            let mut rows = vec![
                json!({"id":"mistral-large-latest","capabilities":chat}),
                json!({"id":"mistral-small-latest","capabilities":chat}),
                json!({"id":"ministral-8b-latest","capabilities":chat}),
                json!({"id":"mistral-5-0-nano","aliases":[nano],"capabilities":chat}),
                json!({"id":flash,"aliases":["mistral-5-0-flash"],"capabilities":chat}),
            ];
            for _ in 0..2 {
                rows.reverse();
                let bytes = serde_json::to_vec(&json!({"data": rows})).unwrap();
                file.mistral_inventory = Some(parse(&bytes, base.clone()).unwrap());
                let views = super::super::cloud_provider_models(&file, VENDOR);
                for (p, id) in [
                    (Fast, nano.as_str()),
                    (Balanced, flash.as_str()),
                    (Smart, "mistral-large-latest"),
                ] {
                    assert_eq!(
                        pick_cloud(p, &file, VENDOR, &views),
                        Some(format!("mistral/{id}"))
                    );
                }
                let pinned = file.profiles.cloud.entry(VENDOR.into()).or_default();
                pinned.balanced = Some("mistral-small-latest".into());
                assert_eq!(
                    pick_cloud(Balanced, &file, VENDOR, &views).as_deref(),
                    Some("mistral/mistral-small-latest")
                );
                file.profiles.cloud.clear();
            }
        }
    }

    #[test]
    fn mistral_five_never_auto_picks_preview_unavailable_or_incomplete_models() {
        use serde_json::json;
        let chat = json!({"completion_chat":true,"function_calling":true});
        for flags in [
            json!({"preview":true}),
            json!({"status":"preview"}),
            json!({"available":false}),
            json!({"enabled":false}),
            json!({"archived":true}),
            json!({"capabilities":{"completion_chat":true}}),
            json!({"capabilities":{"completion_chat":false,"function_calling":true}}),
            json!({"capabilities":{"completion_chat":true,"function_calling":false}}),
        ] {
            let mut rows = vec![
                json!({"id":"mistral-small-latest","capabilities":chat}),
                json!({"id":"ministral-8b-latest","capabilities":chat}),
            ];
            for family in ["nano", "flash"] {
                let mut row = json!({"id":format!("mistral-5-{family}"),"aliases":[format!("mistral-5-0-{family}")],"capabilities":chat});
                row.as_object_mut()
                    .unwrap()
                    .extend(flags.as_object().unwrap().clone());
                rows.push(row);
            }
            let bytes = serde_json::to_vec(&json!({"data":rows})).unwrap();
            let list = parse(&bytes, String::new()).unwrap();
            assert_eq!(
                list.automatic(Fast).as_deref(),
                Some("mistral/ministral-8b-latest"),
                "{flags}"
            );
            assert_eq!(
                list.automatic(Balanced).as_deref(),
                Some("mistral/mistral-small-latest"),
                "{flags}"
            );
        }
    }

    #[test]
    fn account_models_drive_profiles_without_overwriting_manual_ids() {
        let mut file = ProvidersFile::default();
        let settings = file.providers.entry(VENDOR.into()).or_default();
        settings.enabled = true;
        settings.has_key = true;
        settings.custom_models = vec!["mistral-embed".into()];
        let base = root(settings);
        file.mistral_inventory = Some(parse(br#"{"data":[
            {"id":"mistral-small-2603","aliases":["mistral-small-latest","no-tools"],"max_context_length":12345,"capabilities":{"completion_chat":true,"function_calling":true}},
            {"id":"ministral-8b-latest","capabilities":{"completion_chat":true,"function_calling":true}},
            {"id":"mistral-large-4","capabilities":{"completion_chat":true,"function_calling":true}},
            {"id":"no-tools","capabilities":{"completion_chat":true,"function_calling":false}},
            {"id":"mistral-embed","capabilities":{"completion_chat":false,"function_calling":true}},
            {"id":"internal","archived":true,"capabilities":{"completion_chat":true,"function_calling":true}}
        ]}"#, base.clone()).unwrap());
        let views = super::super::cloud_provider_models(&file, VENDOR);
        assert_eq!(views.len(), 4);
        assert_eq!(views[1].context_window, Some(12345));
        for (profile, expected) in [
            (Fast, "ministral-8b-latest"),
            (Balanced, "mistral-small-latest"),
            (Smart, "mistral-large-4"),
        ] {
            assert_eq!(
                pick_cloud(profile, &file, VENDOR, &views),
                Some(format!("mistral/{expected}"))
            );
        }
        file.profiles.cloud.entry(VENDOR.into()).or_default().fast =
            Some("mistral-small-2603".into());
        file.mistral_inventory = Some(
            parse(
                br#"{"data":[{"id":"voxtral-mini-tts","capabilities":{"audio_speech":true}}]}"#,
                base,
            )
            .unwrap(),
        );
        assert!(super::super::cloud_provider_models(&file, VENDOR).is_empty());
        assert!(pick_cloud(Smart, &file, VENDOR, &[]).is_none());
        assert_eq!(
            pick_cloud(Fast, &file, VENDOR, &[]).as_deref(),
            Some("mistral/mistral-small-2603")
        );
        assert!(!inventory(&file).unwrap().eligible("mistral-small-2603"));
        file.set_provider_address(VENDOR, Some("https://other.invalid".into()));
        assert!(inventory(&file).is_none());
    }
}
