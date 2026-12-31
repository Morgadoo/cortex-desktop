//! Model providers, models, local models and usage.

use super::*;
use crate::chat::last_calls::LastCalls;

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
    let new_key = provider
        .api_key
        .as_deref()
        .map(str::trim)
        .filter(|k| !k.is_empty());
    let _edit = if provider.clear_key
        || new_key.is_some()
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
    let name = providers::secret_name(&provider.vendor);
    if provider.clear_key {
        secrets()?.delete(&name).await.map_err(provider_key_error)?;
    }
    if let Some(key) = new_key {
        secrets()?
            .store(&name, key)
            .await
            .map_err(provider_key_error)?;
    }
    let has_key = match new_key {
        Some(_) => Some(true),
        None => provider.clear_key.then_some(false),
    };
    let address = provider
        .base_url
        .map(|u| u.trim().to_string())
        .filter(|u| !u.is_empty());
    let mut models: Vec<String> = provider
        .custom_models
        .into_iter()
        .map(|m| m.trim().to_string())
        .filter(|m| !m.is_empty())
        .collect();
    models.dedup();
    // Read now, after the keychain: it may have asked the person and taken its time.
    let file = providers::update(&dir, |file| {
        let entry = file.providers.entry(provider.vendor.clone()).or_default();
        entry.has_key = has_key.unwrap_or(entry.has_key);
        entry.enabled = provider.enabled;
        entry.custom_models = models;
        file.set_provider_address(&provider.vendor, address);
        file.clone()
    })?;
    app.state::<ChatState>()
        .part::<LastCalls>()
        .forget(&provider.vendor);
    providers::views(&file)
        .into_iter()
        .find(|v| v.vendor == provider.vendor)
        .ok_or_else(|| "provider vanished".into())
}

/// Asks a provider whether it accepts a key, before the key is saved (the welcome's check).
#[tauri::command]
pub async fn chat_check_provider_key(
    app: AppHandle,
    vendor: String,
    api_key: String,
) -> Result<crate::chat::key_check::KeyCheck, String> {
    if providers::info(&vendor).is_none() {
        return Err(format!("unknown provider `{vendor}`"));
    }
    let file = providers::load(&config_dir(&app)?);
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
    let default_model =
        crate::chat::profiles::default_model(file.default_model.as_deref(), &models);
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
pub fn chat_usage_breakdown(app: AppHandle) -> Result<(Vec<UsageLine>, Vec<UsageLine>), String> {
    use chrono::Datelike;
    let dir = config_dir(&app)?;
    let now = chrono::Utc::now();
    let agents = crate::chat::agents::load(&dir);
    let mut by_model: std::collections::BTreeMap<String, UsageLine> = Default::default();
    let mut by_agent: std::collections::BTreeMap<String, UsageLine> = Default::default();
    for c in store::list_conversations(&dir)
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
    Ok((sorted(by_model), sorted(by_agent)))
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
