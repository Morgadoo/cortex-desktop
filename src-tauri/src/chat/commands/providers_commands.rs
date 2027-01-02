//! Model providers, models, local models and usage.

use super::*;
use crate::chat::last_calls::LastCalls;
use crate::chat::providers::mistral::{self, Discovery};

#[tauri::command]
pub fn chat_list_providers(
    app: AppHandle,
    state: State<'_, ChatState>,
) -> Result<Vec<ProviderView>, String> {
    let calls = state.part::<LastCalls>();
    let mut views = providers::views(&providers::load(&config_dir(&app)?));
    for view in &mut views {
        view.last_call = calls.of(&view.vendor);
    }
    Ok(views)
}

#[tauri::command]
pub async fn chat_save_provider(
    app: AppHandle,
    provider: SaveProvider,
) -> Result<ProviderView, String> {
    if providers::info(&provider.vendor).is_none() {
        return Err(format!("unknown provider `{}`", provider.vendor));
    }
    let dir = config_dir(&app)?;
    let new_key = provider.api_key.as_deref().map(str::trim);
    let new_key = new_key.is_some_and(|k| !k.is_empty());
    let _edit = if provider.clear_key
        || new_key
        || !provider.enabled
        || provider
            .base_url
            .as_deref()
            .is_some_and(|u| !u.trim().is_empty())
    {
        Some(
            crate::chat::agent_process::profile::editing_provider(
                &app.state::<ChatState>(),
                &provider.vendor,
            )
            .await?,
        )
    } else {
        None
    };
    // The person may have created or unlocked the default keychain since startup.
    // Recover before reading settings: a locked profile must not look like an empty one.
    crate::chat::at_rest::ready_to_write(&dir)
        .await
        .map_err(keychain_code)?;
    let vendor = provider.vendor.clone();
    let discovery = app.state::<ChatState>().part::<Discovery>();
    let file = save_provider(&discovery, &dir, &secrets()?, provider).await?;
    app.state::<ChatState>().part::<LastCalls>().forget(&vendor);
    providers::views(&file)
        .into_iter()
        .find(|v| v.vendor == vendor)
        .ok_or_else(|| "provider vanished".into())
}

/// Keeps the key of `provider` for the address it now has, then the rest of its settings. A key that
/// was given for another server is not kept, and the provider asks for one.
async fn save_provider(
    discovery: &Discovery,
    dir: &std::path::Path,
    secrets: &crate::tools::auth::Secrets,
    provider: SaveProvider,
) -> Result<providers::ProvidersFile, String> {
    let address = provider
        .base_url
        .map(|u| u.trim().to_string())
        .filter(|u| !u.is_empty());
    let before = providers::load(dir);
    let saved = before
        .providers
        .get(&provider.vendor)
        .cloned()
        .unwrap_or_default();
    let next = providers::ProviderSettings {
        base_url: address.clone(),
        ..saved.clone()
    };
    let mistral = provider.vendor == "mistral";
    let typed = provider
        .api_key
        .as_deref()
        .map(str::trim)
        .filter(|k| !k.is_empty());
    let discovered = if mistral && provider.use_checked_models {
        Some(
            mistral::checked(discovery, dir, &before, &next, typed.ok_or("failed")?)
                .ok_or("failed")?,
        )
    } else if mistral && provider.refresh_models && !provider.clear_key {
        if typed.is_none() && !mistral::same_root(&saved, &next) {
            return Err("refused".into());
        }
        Some(
            mistral::discover(dir, &next, typed, secrets)
                .await
                .map_err(|reason| {
                    use crate::chat::key_check::KeyCheck;
                    match reason {
                        KeyCheck::Unsupported => "private",
                        KeyCheck::Refused => "refused",
                        KeyCheck::Unreachable => "unreachable",
                        _ => "failed",
                    }
                })?,
        )
    } else {
        None
    };
    // Let a key removal or replacement complete while a refresh is waiting for the server.
    let _guard = if mistral {
        Some(discovery.saving.lock().await)
    } else {
        None
    };
    if mistral && discovered.is_some() {
        let current = providers::load(dir);
        if current.profiles.private {
            return Err("private".into());
        }
        if current.mistral_generation != before.mistral_generation {
            return Err("failed".into());
        }
    }
    let has_key = crate::chat::egress::Key::settle(
        secrets,
        &providers::secret_name(&provider.vendor),
        (
            Some(&providers::address_of(&provider.vendor, &saved)),
            saved.has_key,
        ),
        Some(&providers::address_of(&provider.vendor, &next)),
        (provider.api_key.as_deref(), provider.clear_key),
    )
    .await
    .map_err(|e| provider_key_error(e.into()))?;
    let mut models: Vec<String> = provider
        .custom_models
        .into_iter()
        .map(|m| m.trim().to_string())
        .filter(|m| !m.is_empty())
        .collect();
    models.dedup();
    // Read now, after the keychain: it may have asked the person and taken its time.
    let file = providers::update(dir, |file| {
        let entry = file.providers.entry(provider.vendor.clone()).or_default();
        entry.has_key = has_key;
        entry.enabled = provider.enabled;
        entry.custom_models = models;
        file.set_provider_address(&provider.vendor, address);
        if mistral {
            file.mistral_generation = Some(uuid::Uuid::new_v4().to_string());
            if discovered.is_some() || typed.is_some() || !has_key {
                file.mistral_inventory = discovered;
            }
        }
        file.clone()
    });
    Ok(file?)
}

/// Asks a provider whether it accepts a key, before the key is saved (the welcome's check).
#[tauri::command]
pub async fn chat_check_provider_key(
    app: AppHandle,
    vendor: String,
    api_key: String,
    base_url: Option<String>,
) -> Result<crate::chat::key_check::KeyCheck, String> {
    if providers::info(&vendor).is_none() {
        return Err(format!("unknown provider `{vendor}`"));
    }
    let dir = config_dir(&app)?;
    let file = providers::load(&dir);
    if vendor == "mistral" {
        // The key was pasted for the destination shown when Setup opened.
        if file
            .providers
            .get(&vendor)
            .and_then(|s| s.base_url.as_deref())
            != base_url.as_deref()
        {
            return Ok(crate::chat::key_check::KeyCheck::Failed);
        }
        let discovery = app.state::<ChatState>().part::<Discovery>();
        return Ok(mistral::check(&discovery, &dir, &file, &api_key, &secrets()?).await);
    }
    let base_url = file.providers.get(&vendor).and_then(|s| s.base_url.clone());
    Ok(crate::chat::key_check::check(&vendor, &api_key, base_url.as_deref()).await)
}

/// Check the welcome's explicit destination without saving or looking up credentials.
#[tauri::command]
pub async fn chat_check_compatible_server(
    app: AppHandle,
    base_url: String,
    api_key: String,
) -> Result<providers::CompatibleModels, String> {
    let dir = config_dir(&app).map_err(|_| "failed")?;
    providers::check_compatible_server(&dir, &base_url, &api_key)
        .await
        .map_err(String::from)
}

#[tauri::command]
pub async fn chat_discover_models(
    app: AppHandle,
    base_url: String,
    api_key: Option<String>,
) -> Result<Vec<String>, String> {
    providers::discover_models(&providers::load(&config_dir(&app)?), &base_url, api_key)
        .await
        .map_err(String::from)
}

#[tauri::command]
pub async fn chat_list_models(app: AppHandle) -> Result<ModelList, String> {
    let dir = config_dir(&app)?;
    let file = providers::load(&dir);
    let mut models = providers::models(&file).await;
    // ACP agents (Agent Client Protocol), installed or added by the user.
    models.extend(crate::chat::acp::models(&dir));
    if let Ok(root) = crate::chat::local_models::root() {
        models.extend(crate::chat::local_models::models(&root));
    }
    // The profiles, once there is a model for them to use.
    let profiles = crate::chat::profiles::model_views();
    if models.iter().any(|m| {
        m.vendor == crate::chat::local_models::VENDOR || providers::info(&m.vendor).is_some()
    }) {
        models.extend(profiles);
    }
    let default_model = match file.default_model.as_deref() {
        Some(saved)
            if saved.starts_with("mistral/") && providers::mistral::inventory(&file).is_some() =>
        {
            Some(saved.to_owned())
        }
        saved => crate::chat::profiles::default_model(saved, &models),
    };
    Ok(ModelList {
        models,
        default_model,
    })
}

#[tauri::command]
pub fn chat_set_default_model(app: AppHandle, reference: String) -> Result<(), String> {
    let dir = config_dir(&app)?;
    providers::update(&dir, |file| {
        // Moving to a profile from a provider's model keeps the profiles on that provider.
        if crate::chat::profiles::Profile::parse(&reference).is_some()
            && file.profiles.provider.is_none()
        {
            file.profiles.provider = crate::chat::profiles::cloud_provider(file);
        }
        file.default_model = Some(reference);
    })
    .map_err(String::from)
}

/// The model profiles: their settings and the model each uses, in the cloud and with Privado.
#[tauri::command]
pub async fn chat_model_profiles(
    app: AppHandle,
) -> Result<crate::chat::profiles::ProfilesView, String> {
    Ok(crate::chat::profiles::view(&config_dir(&app)?).await)
}

/// Saves the profiles' settings: their provider and the user's choices. Privado stays as it is:
/// it has a switch of its own ([`chat_set_private`]).
#[tauri::command]
pub fn chat_set_model_profiles<R: tauri::Runtime>(
    app: AppHandle<R>,
    settings: crate::chat::profiles::ProfileSettings,
) -> Result<(), String> {
    providers::update(&config_dir(&app)?, |file| {
        let private = file.profiles.private;
        file.profiles = settings.cleaned();
        file.profiles.private = private;
    })
    .map_err(String::from)
}

/// The Privado switch: changes nothing else, and once it is on answers when the sessions with
/// servers elsewhere are closed.
#[tauri::command]
pub async fn chat_set_private<R: tauri::Runtime>(
    app: AppHandle<R>,
    on: bool,
) -> Result<(), String> {
    providers::update(&config_dir(&app)?, |file| file.profiles.private = on)?;
    if on {
        let connectors = app
            .state::<crate::tools::registry::ToolRegistry>()
            .connectors();
        crate::tools::close_remote_sessions(connectors).await;
    }
    Ok(())
}

/// Sends one tiny request, so the settings page can confirm a key and base URL work.
#[tauri::command]
pub async fn chat_test_model<R: tauri::Runtime>(
    app: AppHandle<R>,
    reference: String,
) -> Result<String, String> {
    let model = engine::connect_model(&config_dir(&app)?, &reference).await?;
    let request = rig_core::completion::CompletionRequest::new(
        rig_core::completion::message::Message::user("Reply with the single word: ready"),
    )
    .max_tokens(16u64);
    let response = tokio::time::timeout(std::time::Duration::from_secs(30), model.call(request))
        .await
        .map_err(|_| "The provider did not answer within 30 seconds.".to_string())
        .and_then(|answered| answered.map_err(|e| crate::chat::egress::rig_reason(&e)));
    app.state::<ChatState>()
        .part::<LastCalls>()
        .ended(&reference, response.as_ref().err());
    Ok(response?.text())
}

/// The model replies switch to when theirs fails.
#[tauri::command]
pub fn chat_backup_model(app: AppHandle) -> Result<Option<String>, String> {
    Ok(crate::chat::providers::load(&config_dir(&app)?).backup_model)
}

#[tauri::command]
pub fn chat_set_backup_model(app: AppHandle, reference: Option<String>) -> Result<(), String> {
    let dir = config_dir(&app)?;
    let reference = reference.filter(|m| !m.trim().is_empty());
    providers::update(&dir, |file| file.backup_model = reference).map_err(String::from)
}

/// How each of `references` is priced: the person's own price, the catalog's, free here, or
/// unknown (change `agent-computer-ux`).
#[tauri::command]
pub fn chat_model_prices(
    app: AppHandle,
    references: Vec<String>,
) -> Result<Vec<crate::chat::pricing::PriceView>, String> {
    Ok(crate::chat::pricing::views(&config_dir(&app)?, &references))
}

/// Saves the person's price for a model, or removes it with `None`.
#[tauri::command]
pub fn chat_set_model_price(
    app: AppHandle,
    reference: String,
    price: Option<crate::chat::pricing::ModelPrice>,
) -> Result<(), String> {
    crate::chat::pricing::set(&config_dir(&app)?, &reference, price).map_err(String::from)
}

/// The model that reviews what the assistant writes for itself.
#[tauri::command]
pub fn chat_review_model(app: AppHandle) -> Result<Option<String>, String> {
    Ok(crate::chat::providers::load(&config_dir(&app)?).review_model)
}

#[tauri::command]
pub fn chat_set_review_model(app: AppHandle, reference: Option<String>) -> Result<(), String> {
    let dir = config_dir(&app)?;
    let reference = reference.filter(|m| !m.trim().is_empty());
    providers::update(&dir, |file| file.review_model = reference).map_err(String::from)
}

/// The built-in models: which can be downloaded, and which are.
#[tauri::command]
pub async fn chat_local_models() -> Result<Vec<crate::chat::local_models::View>, String> {
    let root = crate::chat::local_models::root()?;
    Ok(crate::chat::local_models::catalogue(&root).await)
}

/// Downloads a built-in model, reporting progress as `local-model-progress` events.
#[tauri::command]
pub async fn chat_download_local_model(app: AppHandle, id: String) -> Result<(), String> {
    use tauri::Emitter as _;
    let root = crate::chat::local_models::root()?;
    let emitter = app.clone();
    let model = id.clone();
    crate::chat::local_models::download(&root, &id, move |done, total| {
        let _ = emitter.emit(
            "local-model-progress",
            serde_json::json!({ "id": model, "done": done, "total": total }),
        );
    })
    .await
    .map_err(String::from)
}

#[tauri::command]
pub fn chat_delete_local_model(id: String) -> Result<(), String> {
    crate::chat::local_models::remove(&crate::chat::local_models::root()?, &id)
        .map_err(String::from)
}

/// The model settings every chat starts from.
#[tauri::command]
pub fn chat_get_defaults(app: AppHandle) -> Result<store::ChatParams, String> {
    Ok(store::chat_defaults(&config_dir(&app)?))
}

#[tauri::command]
pub fn chat_set_defaults(
    app: AppHandle,
    params: store::ChatParams,
) -> Result<store::ChatParams, String> {
    store::save_chat_defaults(&config_dir(&app)?, params).map_err(String::from)
}

#[tauri::command]
pub async fn chat_usage_breakdown(app: AppHandle, days: u8) -> Result<serde_json::Value, String> {
    breakdown(config_dir(&app)?, days)
}

fn breakdown(dir: std::path::PathBuf, days: u8) -> Result<serde_json::Value, String> {
    use chrono::Datelike;
    use serde_json::json;
    if crate::chat::at_rest::is_locked(&dir) {
        return Err("locked".into());
    }
    let now = chrono::Utc::now();
    let chats = store::list_conversations(&dir);
    let by_id: std::collections::HashMap<_, _> = chats.iter().map(|c| (c.id.as_str(), c)).collect();
    let from = now - chrono::Duration::days(if days == 30 { 30 } else { 7 });
    let report =
        cortex_traces::performance(&dir, from.timestamp_millis(), |id| match by_id.get(id) {
            Some(c) if c.confidential => json!({"private":true}),
            Some(c)
                if !crate::chat::audit::is_temporary(&dir, id)
                    && !c.title.contains(['/', '\\', '@', ':']) =>
            {
                json!({"title":c.title})
            }
            _ => json!({}),
        })
        .ok_or("unavailable")?;
    let agents = crate::chat::agents::load(&dir);
    let mut by_model: std::collections::BTreeMap<String, UsageLine> = Default::default();
    let mut by_agent: std::collections::BTreeMap<String, UsageLine> = Default::default();
    for c in chats
        .into_iter()
        .filter(|c| c.updated_at.year() == now.year() && c.updated_at.month() == now.month())
    {
        let model = c.model.clone().unwrap_or_else(|| "unknown".into());
        let agent = c
            .agent_id
            .as_ref()
            .and_then(|id| agents.iter().find(|a| &a.id == id))
            .map_or_else(|| "Without an agent".to_string(), |a| a.name.clone());
        for (map, key) in [(&mut by_model, model), (&mut by_agent, agent)] {
            let line = map.entry(key.clone()).or_insert(UsageLine {
                name: key,
                chats: 0,
                tokens: 0,
                cost: 0.0,
            });
            line.chats += 1;
            line.tokens += c.tokens;
            line.cost += c.cost;
        }
    }
    let sorted = |m: std::collections::BTreeMap<String, UsageLine>| {
        let mut v: Vec<UsageLine> = m
            .into_values()
            .filter(|l| l.tokens > 0 || l.cost > 0.0)
            .collect();
        v.sort_by(|a, b| b.cost.total_cmp(&a.cost).then(b.tokens.cmp(&a.tokens)));
        v
    };
    Ok(json!({"report":report,"month":[sorted(by_model),sorted(by_agent)]}))
}

#[tauri::command]
pub fn chat_cancel_local_model(id: String) {
    crate::chat::local_models::cancel(&id);
}

/// The screen "Este computador consegue correr": what was detected and what each profile can run.
#[tauri::command]
pub(crate) async fn chat_this_computer(
    app: AppHandle,
) -> Result<crate::chat::local_models::device::ThisComputer, String> {
    crate::chat::local_models::device::probe::this_computer(
        &config_dir(&app)?,
        &crate::chat::local_models::root()?,
    )
    .await
    .map_err(String::from)
}

/// Runs the short startup test. With `only_if_never_run` (the first use of Privado) it does
/// nothing when a result is stored, and gives `None`.
#[tauri::command]
pub(crate) async fn chat_device_test(
    app: AppHandle,
    only_if_never_run: bool,
) -> Result<Option<crate::chat::local_models::device::ThisComputer>, String> {
    crate::chat::local_models::device::probe::run_test(
        &config_dir(&app)?,
        &crate::chat::local_models::root()?,
        only_if_never_run,
    )
    .await
    .map_err(String::from)
}

/// Chooses the device for the built-in models by hand, or `None` for "Automático".
#[tauri::command]
pub(crate) async fn chat_set_local_device(
    app: AppHandle,
    id: Option<String>,
) -> Result<crate::chat::local_models::device::ThisComputer, String> {
    crate::chat::local_models::device::probe::set_device(
        &config_dir(&app)?,
        &crate::chat::local_models::root()?,
        id,
    )
    .await
    .map_err(String::from)
}

/// Saves "Modelo do Decisor" for this computer: Laya, the generative model, or off (R5.11).
#[tauri::command]
pub(crate) async fn chat_set_decisor_model(
    app: AppHandle,
    choice: crate::chat::local_models::device::DecisorModel,
) -> Result<crate::chat::local_models::device::ThisComputer, String> {
    crate::chat::local_models::device::probe::set_decisor(
        &config_dir(&app)?,
        &crate::chat::local_models::root()?,
        choice,
    )
    .await
    .map_err(String::from)
}

/// Downloads the model the hardware table gives `profile` on this computer (with the projector
/// for Equilibrado), reporting progress as `local-model-progress` events. The model's id.
#[tauri::command]
pub(crate) async fn chat_download_profile_model(
    app: AppHandle,
    profile: crate::chat::profiles::Profile,
) -> Result<String, String> {
    use tauri::Emitter as _;
    let root = crate::chat::local_models::root()?;
    let emitter = app.clone();
    crate::chat::local_models::download_profile(&root, profile, move |done, total| {
        let _ = emitter.emit(
            "local-model-progress",
            serde_json::json!({ "profile": profile, "done": done, "total": total }),
        );
    })
    .await
    .map_err(String::from)
}

/// Chooses one of the table's models for `profile` on this computer, or `None` for the
/// recommended one (the advanced setting "Modelo local de cada perfil").
#[tauri::command]
pub(crate) async fn chat_set_profile_model(
    app: AppHandle,
    profile: crate::chat::profiles::Profile,
    id: Option<String>,
) -> Result<crate::chat::local_models::device::ThisComputer, String> {
    crate::chat::local_models::device::probe::set_choice(
        &config_dir(&app)?,
        &crate::chat::local_models::root()?,
        profile,
        id,
    )
    .await
    .map_err(String::from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::auth::InMemorySecrets;

    #[test]
    fn performance_hides_private_titles_and_checks_the_lock() {
        use crate::chat::at_rest;
        if !crate::chat::audit::isolated("performance_hides_private_titles_and_checks_the_lock") {
            return;
        }
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        for id in ["ordinary", "private", "temporary", "deleted", "path"] {
            let mut chat = store::Conversation::new(id.into(), None, None);
            chat.title = match id {
                "ordinary" => "School fair",
                "path" => "/secret/file",
                _ => "secret",
            }
            .into();
            chat.confidential = id == "private";
            chat.temporary = id == "temporary";
            if id != "deleted" {
                store::save_conversation(dir, &chat).unwrap();
            }
            assert!(cortex_traces::start_run(dir, id, id, None, "m"));
        }
        let result = breakdown(dir.into(), 7).unwrap().to_string();
        assert!(result.contains("School fair") && result.contains("private"));
        assert!(!result.contains("secret"));
        at_rest::enable_with(dir, at_rest::new_key()).unwrap();
        at_rest::unlock(dir.into(), Some(at_rest::new_key()));
        assert_eq!(breakdown(dir.into(), 30).unwrap_err(), "locked");
    }

    fn given(address: &str, key: Option<&str>) -> SaveProvider {
        let given = serde_json::json!({
            "vendor": "openai", "enabled": true, "baseUrl": address, "customModels": [], "apiKey": key,
        });
        serde_json::from_value(given).unwrap()
    }

    #[tokio::test]
    async fn mistral_check_is_one_get_and_saved_discovery_survives_offline() {
        use crate::chat::{egress, key_check::KeyCheck};
        let discovery = Discovery::default();
        use axum::response::{IntoResponse, Redirect};
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path();
        let secrets = InMemorySecrets::with(&[]);
        let (tx, mut calls) = tokio::sync::mpsc::unbounded_channel();
        let app = axum::Router::new().fallback(move |req: axum::extract::Request| async move {
            tx.send(req.uri().path().to_owned()).unwrap();
            assert_eq!(req.method(), axum::http::Method::GET);
            assert_eq!(req.headers()["authorization"], "Bearer fresh");
            match req.uri().path() {
                "/team/v1/models" => {
                    r#"{"data":[{"id":"voice","capabilities":{"audio_speech":true}}]}"#
                        .into_response()
                }
                "/redirect/v1/models" => Redirect::temporary("/team/v1/models").into_response(),
                _ => "invalid".into_response(),
            }
        });
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let make = |path: &str, key| {
            let mut p = given(&format!("{base}/{path}/v1/"), key);
            p.vendor = "mistral".into();
            p
        };
        let file = save_provider(&discovery, dir, &secrets, make("team", None))
            .await
            .unwrap();
        egress::set_private(dir, true);
        assert_eq!(
            mistral::check(&discovery, dir, &file, "fresh", &secrets).await,
            KeyCheck::Unsupported
        );
        egress::set_private(dir, false);
        assert_eq!(
            mistral::check(&discovery, dir, &file, "fresh", &secrets).await,
            KeyCheck::Valid
        );
        let mut setup = make("team", Some("fresh"));
        setup.use_checked_models = true;
        save_provider(&discovery, dir, &secrets, setup)
            .await
            .unwrap();
        assert_eq!(calls.try_recv().unwrap(), "/team/v1/models");
        for path in ["redirect", "invalid"] {
            let mut p = make(path, Some("fresh"));
            p.refresh_models = true;
            assert!(save_provider(&discovery, dir, &secrets, p).await.is_err());
            assert_eq!(calls.try_recv().unwrap(), format!("/{path}/v1/models"));
        }
        assert!(calls.try_recv().is_err());
        server.abort();
        let _ = server.await;
        let mut refresh = make("team", None);
        refresh.refresh_models = true;
        assert!(save_provider(&discovery, dir, &secrets, refresh)
            .await
            .is_err());
        let file = providers::load(dir);
        assert!(mistral::inventory(&file).unwrap().models[0].supports("audio_speech"));
        assert!(!file.providers.contains_key("openai"));
        let replaced = save_provider(&discovery, dir, &secrets, make("team", Some("other")))
            .await
            .unwrap();
        assert!(mistral::inventory(&replaced).is_none());
    }

    /// The key the provider would use, at the address its saved settings have.
    async fn key(dir: &std::path::Path, secrets: &crate::tools::auth::Secrets) -> Option<String> {
        let settings = providers::load(dir).providers.remove("openai")?;
        let address = providers::address_of("openai", &settings);
        let name = providers::secret_name("openai");
        let key = crate::chat::egress::Key::load(secrets, &name, &address).await;
        key.unwrap()
            .filter(|_| settings.has_key)
            .map(|key| key.open(&address).unwrap().to_string())
    }

    #[tokio::test]
    async fn a_key_does_not_follow_a_provider_to_another_address() {
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path();
        let secrets = InMemorySecrets::with(&[]);
        let (ours, theirs) = ("https://ours.example/v1", "https://theirs.example/v1");
        let discovery = Discovery::default();
        let save = |address, key| save_provider(&discovery, dir, &secrets, given(address, key));
        save(ours, Some("sk-ours")).await.unwrap();
        assert_eq!(key(dir, &secrets).await.as_deref(), Some("sk-ours"));
        // Saving something else keeps it, also at another path of the same server.
        save("https://ours.example/team/v1", None).await.unwrap();
        assert_eq!(key(dir, &secrets).await.as_deref(), Some("sk-ours"));

        let file = save(theirs, None).await.unwrap();
        assert!(!file.providers["openai"].has_key);
        assert_eq!(key(dir, &secrets).await, None);
        // Nor is it there again when the address comes back.
        save(ours, None).await.unwrap();
        assert_eq!(key(dir, &secrets).await, None);
        let refused = save("http://192.168.1.10/v1", Some("sk-lan")).await;
        assert_eq!(refused.unwrap_err(), "key-needs-https");
    }

    #[tokio::test]
    async fn a_key_whose_address_could_not_be_saved_goes_nowhere() {
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path();
        let secrets = InMemorySecrets::with(&[]);
        let discovery = Discovery::default();
        let save = |address, key| save_provider(&discovery, dir, &secrets, given(address, key));
        save("https://ours.example/v1", Some("sk-ours"))
            .await
            .unwrap();
        // The lock of the settings cannot be taken, so they are not saved.
        let lock = dir.join("chat/providers.lock");
        std::fs::remove_file(&lock).unwrap();
        std::fs::create_dir(&lock).unwrap();
        assert!(save("https://theirs.example/v1", Some("sk-theirs"))
            .await
            .is_err());
        let settings = &providers::load(dir).providers["openai"];
        assert_eq!(
            settings.base_url.as_deref(),
            Some("https://ours.example/v1")
        );
        assert_eq!(key(dir, &secrets).await, None);
    }
}
