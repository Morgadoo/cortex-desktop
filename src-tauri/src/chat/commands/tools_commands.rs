//! Tools: connectors, OpenAPI servers, the user's script tools, computer use, the sandbox, the vault, hooks and privacy.

use super::*;

/// The workbench's state, in the app's state.
fn bench(app: &AppHandle) -> std::sync::Arc<crate::chat::workbench::Bench> {
    app.state::<ChatState>()
        .part::<crate::chat::workbench::Bench>()
}

/// The view `view` of the window shows the trial of an app that `call_id` makes (none given: the
/// one a turn makes by itself), and drew the picture `have`; none when it no longer shows it. Said
/// again every two seconds: without it the trial makes no picture. Gives what the trial does now,
/// which goes on in the event `chat://trial`.
#[tauri::command]
pub(crate) fn chat_watch_trial(
    state: State<'_, ChatState>,
    conversation_id: String,
    call_id: String,
    view: String,
    have: Option<u32>,
) -> Option<crate::chat::canvas::trial::watch::TrialShown> {
    let trials = state.part::<crate::chat::canvas::trial::watch::Trials>();
    trials.watch((conversation_id, call_id), view, have)
}

/// The agent workbench (workbench.rs): whether it is on, and its state.
#[tauri::command]
pub async fn chat_workbench_status(app: AppHandle) -> Result<serde_json::Value, String> {
    let dir = config_dir(&app)?;
    Ok(serde_json::json!({
        "enabled": crate::chat::workbench::enabled(&dir),
        "image": crate::chat::workbench::image_tag(),
        "status": crate::chat::workbench::status(&bench(&app)).await,
    }))
}

#[tauri::command]
pub fn chat_workbench_set_enabled(app: AppHandle, enabled: bool) -> Result<(), String> {
    crate::chat::workbench::set_enabled(&config_dir(&app)?, enabled).map_err(String::from)
}

/// Builds the workbench image (a large download, so only when the user asks).
#[tauri::command]
pub async fn chat_workbench_build(
    app: AppHandle,
) -> Result<crate::chat::workbench::Status, String> {
    Ok(crate::chat::workbench::build(&bench(&app), &config_dir(&app)?).await)
}

/// The agent machines' image (machines/image.rs), in the app's state.
fn machine_image(app: &AppHandle) -> std::sync::Arc<crate::chat::machines::image::MachineImage> {
    app.state::<ChatState>()
        .part::<crate::chat::machines::image::MachineImage>()
}

/// Whether the agent machines' image is built. Asks Podman, so only on request.
#[tauri::command]
pub(crate) async fn chat_machine_image_status(
    app: AppHandle,
) -> Result<crate::chat::machines::image::ImageStatus, String> {
    Ok(crate::chat::machines::image::status(&machine_image(&app)).await)
}

/// Builds the agent machines' image if it is missing (about a gigabyte the first time, so only
/// when the person asks for a machine), with each step as the event `chat://machine-image`.
#[tauri::command]
pub(crate) async fn chat_machine_image_build(
    app: AppHandle,
) -> Result<crate::chat::machines::image::ImageStatus, String> {
    use tauri::Emitter;
    let dir = config_dir(&app)?;
    let window = app.clone();
    Ok(
        crate::chat::machines::image::build(&machine_image(&app), &dir, &mut |event| {
            let _ = window.emit("chat://machine-image", &event);
        })
        .await,
    )
}

/// The Ligação "Podman / Docker": detects the container engine now. Called only when
/// Ligações opens or the person presses "Verificar", never at app start.
#[tauri::command]
pub async fn chat_containers_status(
    app: AppHandle,
) -> Result<cortex_machines::status::ContainersStatus, String> {
    crate::tools::connectors::containers::status(&config_dir(&app)?).await
}

/// Saves which engine to prefer ("Motor de contentores", advanced).
#[tauri::command]
pub fn chat_containers_set_preference(
    app: AppHandle,
    preference: cortex_machines::Preference,
) -> Result<(), String> {
    crate::tools::connectors::containers::set_preference(&config_dir(&app)?, preference)
}

/// The vault's secrets (names and notes; values stay in the keychain).
#[tauri::command]
pub fn chat_vault_list(app: AppHandle) -> Result<Vec<crate::chat::vault::Secret>, String> {
    Ok(crate::chat::vault::list(&config_dir(&app)?))
}

/// Adds or updates a vault secret; `value` is stored in the keychain when given.
#[tauri::command]
pub async fn chat_vault_save(
    app: AppHandle,
    secret: crate::chat::vault::Secret,
    value: Option<String>,
) -> Result<Vec<crate::chat::vault::Secret>, String> {
    crate::chat::vault::save(&config_dir(&app)?, secret, value)
        .await
        .map_err(String::from)
}

/// Removes a vault secret, its stored value, and every agent's access to it.
#[tauri::command]
pub async fn chat_vault_delete(
    app: AppHandle,
    name: String,
) -> Result<Vec<crate::chat::vault::Secret>, String> {
    let dir = config_dir(&app)?;
    for mut agent in crate::chat::agents::load(&dir)
        .into_iter()
        .filter(|a| a.secrets.contains(&name))
    {
        agent.secrets.retain(|s| s != &name);
        crate::chat::agents::save(&dir, agent)?;
    }
    crate::chat::vault::delete(&dir, &name)
        .await
        .map_err(String::from)
}

/// The user's hooks.
#[tauri::command]
pub fn chat_get_hooks(app: AppHandle) -> Result<Vec<crate::chat::hooks::Hook>, String> {
    Ok(crate::chat::hooks::load(&config_dir(&app)?))
}

/// Saves the user's hooks.
#[tauri::command]
pub fn chat_save_hooks(app: AppHandle, hooks: Vec<crate::chat::hooks::Hook>) -> Result<(), String> {
    crate::chat::hooks::save(&config_dir(&app)?, &hooks).map_err(String::from)
}

#[tauri::command]
pub fn chat_openapi_servers(app: AppHandle) -> Result<Vec<crate::chat::openapi::Server>, String> {
    Ok(crate::chat::openapi::list(&config_dir(&app)?))
}

/// Adds an OpenAPI tool server from its spec address. Its key, if it needs one, comes after, once
/// the person has seen the address the spec sends it to ([`chat_set_openapi_key`]).
#[tauri::command]
pub async fn chat_add_openapi_server(
    app: AppHandle,
    name: String,
    spec_url: String,
) -> Result<Vec<crate::chat::openapi::Server>, String> {
    crate::chat::openapi::add(&config_dir(&app)?, &name, &spec_url)
        .await
        .map_err(String::from)
}

/// Keeps the bearer key of a server for `base_url`, the address the person was shown.
#[tauri::command]
pub async fn chat_set_openapi_key(
    app: AppHandle,
    id: String,
    base_url: String,
    key: String,
) -> Result<Vec<crate::chat::openapi::Server>, String> {
    let dir = config_dir(&app)?;
    let server = crate::chat::openapi::for_key(&dir, &id, &base_url)?;
    let name = crate::chat::openapi::secret_name(&server.id);
    crate::chat::egress::Key::store(&secrets()?, &name, &key, &base_url).await?;
    match crate::chat::openapi::key_kept(&dir, &server.id, &base_url) {
        Ok(servers) => Ok(servers),
        Err(e) => {
            let _ = secrets()?.delete(&name).await;
            Err(e.into())
        }
    }
}

#[tauri::command]
pub async fn chat_refresh_openapi_server(
    app: AppHandle,
    id: String,
) -> Result<Vec<crate::chat::openapi::Server>, String> {
    crate::chat::openapi::refresh(&config_dir(&app)?, &id)
        .await
        .map_err(String::from)
}

#[tauri::command]
pub fn chat_toggle_openapi_server(
    app: AppHandle,
    id: String,
    enabled: bool,
) -> Result<Vec<crate::chat::openapi::Server>, String> {
    let off = app.state::<ChatState>().part::<crate::chat::openapi::Off>();
    off.turn(&config_dir(&app)?, &id, enabled)
        .map_err(String::from)
}

#[tauri::command]
pub async fn chat_delete_openapi_server(
    app: AppHandle,
    id: String,
) -> Result<Vec<crate::chat::openapi::Server>, String> {
    let _ = secrets()?
        .delete(&crate::chat::openapi::secret_name(&id))
        .await;
    crate::chat::openapi::remove(&config_dir(&app)?, &id).map_err(String::from)
}

#[tauri::command]
pub fn chat_computer_settings(
    app: AppHandle,
) -> Result<crate::chat::computer::ComputerSettings, String> {
    Ok(crate::chat::computer::load(&config_dir(&app)?))
}

#[tauri::command]
pub fn chat_save_computer_settings(
    app: AppHandle,
    settings: crate::chat::computer::ComputerSettings,
) -> Result<(), String> {
    crate::chat::computer::save(&config_dir(&app)?, &settings).map_err(String::from)
}

/// The script tools, the assistant's and the user's own, for Settings → Developer → Your tools.
#[tauri::command]
pub fn chat_script_tools(
    app: AppHandle,
) -> Result<Vec<crate::chat::script_tools::ToolView>, String> {
    Ok(crate::chat::script_tools::views(&config_dir(&app)?))
}

/// Saves a script tool the user wrote, tests it, and turns it on when the test runs.
#[tauri::command]
pub async fn chat_write_script_tool(
    app: AppHandle,
    tool: crate::chat::script_tools::Written,
) -> Result<crate::chat::script_tools::Tested, String> {
    crate::chat::script_tools::write(&config_dir(&app)?, tool)
        .await
        .map_err(String::from)
}

/// Approves again a script tool that waits for it, as the list showed it (`seen`).
#[tauri::command]
pub(crate) async fn chat_approve_script_tool(
    app: AppHandle,
    name: String,
    seen: String,
) -> Result<(), String> {
    crate::chat::script_tools::approve_again(&config_dir(&app)?, &name, &seen)
        .await
        .map_err(String::from)
}

/// Retires a script tool: no longer offered until it is promoted again.
#[tauri::command]
pub fn chat_retire_script_tool(app: AppHandle, name: String) -> Result<(), String> {
    crate::chat::script_tools::retire(&config_dir(&app)?, &name).map_err(String::from)
}

#[tauri::command]
pub fn chat_get_privacy(app: AppHandle) -> Result<crate::chat::privacy::PrivacyView, String> {
    Ok(crate::chat::privacy::view(&config_dir(&app)?))
}

#[tauri::command]
pub fn chat_set_privacy(
    app: AppHandle,
    settings: crate::chat::privacy::PrivacySettings,
) -> Result<(), String> {
    crate::chat::privacy::save(&config_dir(&app)?, &settings).map_err(String::from)
}
