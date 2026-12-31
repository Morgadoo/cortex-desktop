//! Agents and workflows: the team, its organization, templates, notebooks, the arena, saved and drafted workflows, and which version of each is in production.

use super::*;
use crate::chat::agent_process::profile;
use crate::chat::agents::machine as agent_machine;
use crate::chat::agents::restore_points;
use crate::chat::machines::lifecycle::Manager as MachineManager;
use crate::chat::machines::{MachineStart, MachineState};
use crate::chat::models::acp_registry::{Catalog, Offer};

/// Auto's fast and strong models.
#[tauri::command]
pub fn chat_router_models(app: AppHandle) -> Result<(Option<String>, Option<String>), String> {
    let file = crate::chat::providers::load(&config_dir(&app)?);
    Ok((file.router_fast, file.router_strong))
}

#[tauri::command]
pub fn chat_set_router_models(
    app: AppHandle,
    fast: Option<String>,
    strong: Option<String>,
) -> Result<(), String> {
    let dir = config_dir(&app)?;
    let mut file = crate::chat::providers::load(&dir);
    file.router_fast = fast.filter(|m| !m.trim().is_empty() && m != crate::chat::router::AUTO);
    file.router_strong = strong.filter(|m| !m.trim().is_empty() && m != crate::chat::router::AUTO);
    crate::chat::providers::save(&dir, &file).map_err(String::from)
}

#[tauri::command]
pub fn chat_list_agents(app: AppHandle) -> Result<Vec<crate::chat::agents::Agent>, String> {
    Ok(crate::chat::agents::load(&config_dir(&app)?))
}

#[tauri::command]
pub fn chat_agent_templates() -> Vec<crate::chat::agents::Agent> {
    crate::chat::agents::templates()
}

#[tauri::command]
pub fn chat_save_agent(
    app: AppHandle,
    agent: crate::chat::agents::Agent,
) -> Result<Vec<crate::chat::agents::Agent>, String> {
    crate::chat::agents::save(&config_dir(&app)?, agent).map_err(String::from)
}

/// Deletes the agent with its machine (R6.3) and, unless `keep_tasks`, its scheduled tasks.
#[tauri::command]
pub async fn chat_delete_agent(
    app: AppHandle,
    id: String,
    keep_tasks: Option<bool>,
) -> Result<Vec<crate::chat::agents::Agent>, String> {
    let (dir, machines, image) = machine_parts(&app)?;
    let manager = MachineManager::podman(&machines, &image, &dir);
    crate::chat::agents::machine::delete_with_machine(
        &dir,
        &manager,
        &id,
        keep_tasks.unwrap_or(false),
    )
    .await
    .map_err(String::from)
}

type MachineParts = (
    std::path::PathBuf,
    std::sync::Arc<crate::chat::machines::Machines>,
    std::sync::Arc<crate::chat::machines::image::MachineImage>,
);

/// What the machine commands share: the config folder, the machines' and the image's state.
fn machine_parts(app: &AppHandle) -> Result<MachineParts, String> {
    let state = app.state::<ChatState>();
    Ok((config_dir(app)?, state.part(), state.part()))
}

/// Sends the image build's steps to the window as `chat://machine-image`.
fn image_events(app: &AppHandle) -> impl FnMut(crate::chat::machines::image::ImageEvent) + Send {
    use tauri::Emitter;
    let app = app.clone();
    move |event| {
        let _ = app.emit("chat://machine-image", &event);
    }
}

/// The agent's machine now. Asks Podman, so only when the agent's page opens or after an action.
#[tauri::command]
pub(crate) async fn chat_agent_machine(app: AppHandle, id: String) -> Result<MachineState, String> {
    let (dir, machines, image) = machine_parts(&app)?;
    // Domains its proxy refuses reach the page as they happen (R6.12).
    crate::chat::machines::proxy::forward_to(&machines.net, Some(&app));
    let manager = MachineManager::podman(&machines, &image, &dir);
    Ok(agent_machine::status(&dir, &manager, &id).await?)
}

/// Gives the agent a machine, building the image first if it is missing.
#[tauri::command]
pub(crate) async fn chat_agent_machine_create(
    app: AppHandle,
    id: String,
) -> Result<MachineState, String> {
    let (dir, machines, image) = machine_parts(&app)?;
    let manager = MachineManager::podman(&machines, &image, &dir);
    let mut events = image_events(&app);
    Ok(agent_machine::create(&dir, &manager, &id, &mut events).await?)
}

/// Starts the agent's machine, or says which machines fill the two places (C11).
#[tauri::command]
pub(crate) async fn chat_agent_machine_start(
    app: AppHandle,
    id: String,
) -> Result<MachineStart, String> {
    let (dir, machines, image) = machine_parts(&app)?;
    let manager = MachineManager::podman(&machines, &image, &dir);
    let mut events = image_events(&app);
    Ok(agent_machine::start(&dir, &manager, &id, &mut events).await?)
}

#[tauri::command]
pub(crate) async fn chat_agent_machine_stop(
    app: AppHandle,
    id: String,
) -> Result<MachineState, String> {
    let (dir, machines, image) = machine_parts(&app)?;
    let manager = MachineManager::podman(&machines, &image, &dir);
    Ok(agent_machine::stop(&dir, &manager, &id).await?)
}

/// Removes the agent's machine and its home. The window asks first.
#[tauri::command]
pub(crate) async fn chat_agent_machine_destroy(
    app: AppHandle,
    id: String,
) -> Result<MachineState, String> {
    let (dir, machines, image) = machine_parts(&app)?;
    let manager = MachineManager::podman(&machines, &image, &dir);
    Ok(agent_machine::destroy(&dir, &manager, &id).await?)
}

/// Opens the agent's live screen (R6.5): a one-use address on this computer for the panel.
#[tauri::command]
pub(crate) async fn chat_agent_machine_screen(
    app: AppHandle,
    id: String,
) -> Result<crate::chat::machines::stream::MachineScreenSession, String> {
    let (dir, machines, image) = machine_parts(&app)?;
    let manager = MachineManager::podman(&machines, &image, &dir);
    let relay = std::sync::Arc::new(crate::chat::machines::image::Podman);
    // The bridge pauses the agent on the person's clicks: the window and the log hear it.
    crate::chat::machines::control::forward_to(&machines, Some(&app));
    Ok(crate::chat::machines::stream::open(&manager, relay, &id).await?)
}

/// Ends a live screen session: the panel closed.
#[tauri::command]
pub(crate) fn chat_agent_machine_screen_close(app: AppHandle, session: String) {
    let machines = app.state::<ChatState>().part();
    crate::chat::machines::stream::close(&machines, &session);
}

/// Who holds the agent's machine (R6.6), after `request` if one is given: take control, give it
/// back, pause or resume the agent, or cancel its review pause.
#[tauri::command]
pub(crate) async fn chat_agent_machine_control(
    app: AppHandle,
    id: String,
    request: Option<crate::chat::machines::control::ControlRequest>,
) -> Result<cortex_machines::policy::Control, String> {
    use crate::chat::machines::control::{self, ControlRequest};
    if !crate::chat::store::valid_id(&id) {
        return Err("Invalid agent id.".into());
    }
    let (dir, machines, image) = machine_parts(&app)?;
    control::forward_to(&machines, Some(&app));
    let holds = control::request(&machines, &id, None);
    if request == Some(ControlRequest::GiveBack)
        && holds == cortex_machines::policy::Control::Person
    {
        // What the person did by hand can be gone back to before the agent acts on it (R6.13).
        let manager = MachineManager::podman(&machines, &image, &dir);
        let moment = cortex_machines::snapshots::Moment::GiveBack;
        restore_points::automatic(&dir, &manager, &id, moment, "").await;
    }
    Ok(control::request(&machines, &id, request))
}

/// The restore points of the agent machine's disk (R6.13), newest first.
#[tauri::command]
pub(crate) async fn chat_agent_machine_points(
    app: AppHandle,
    id: String,
) -> Result<Vec<cortex_machines::snapshots::RestorePoint>, String> {
    let (dir, machines, image) = machine_parts(&app)?;
    let manager = MachineManager::podman(&machines, &image, &dir);
    Ok(restore_points::list(&dir, &manager, &id).await?)
}

/// "Create restore point", with an optional name.
#[tauri::command]
pub(crate) async fn chat_agent_machine_point_create(
    app: AppHandle,
    id: String,
    name: Option<String>,
) -> Result<crate::chat::machines::snapshots::PointOutcome, String> {
    let (dir, machines, image) = machine_parts(&app)?;
    let manager = MachineManager::podman(&machines, &image, &dir);
    Ok(restore_points::create(&dir, &manager, &id, name.as_deref()).await?)
}

/// "Go back to this point". The window asks first.
#[tauri::command]
pub(crate) async fn chat_agent_machine_point_restore(
    app: AppHandle,
    id: String,
    number: u32,
) -> Result<crate::chat::machines::snapshots::RestoreOutcome, String> {
    let (dir, machines, image) = machine_parts(&app)?;
    let manager = MachineManager::podman(&machines, &image, &dir);
    crate::chat::machines::control::forward_to(&machines, Some(&app));
    let mut events = image_events(&app);
    Ok(restore_points::restore(&dir, &manager, &id, number, &mut events).await?)
}

/// Deletes a restore point. The window asks first.
#[tauri::command]
pub(crate) async fn chat_agent_machine_point_delete(
    app: AppHandle,
    id: String,
    number: u32,
) -> Result<(), String> {
    let (dir, machines, image) = machine_parts(&app)?;
    let manager = MachineManager::podman(&machines, &image, &dir);
    Ok(restore_points::delete(&dir, &manager, &id, number).await?)
}

/// When the app makes restore points of the agent's machine by itself, and how many it keeps.
#[tauri::command]
pub(crate) fn chat_agent_machine_restore_settings(
    app: AppHandle,
    id: String,
    settings: cortex_machines::snapshots::RestoreSettings,
) -> Result<(), String> {
    Ok(restore_points::set_settings(
        &config_dir(&app)?,
        &id,
        settings,
    )?)
}

/// Esc twice in the window: pauses every agent acting on its machine; the ones paused.
#[tauri::command]
pub(crate) fn chat_agent_machines_pause(app: AppHandle) -> Vec<String> {
    let machines = app.state::<ChatState>().part();
    crate::chat::machines::control::forward_to(&machines, Some(&app));
    crate::chat::machines::control::pause_acting(&machines)
}

/// How the agent's machine reaches the network (R6.12): no network, approved domains only, or
/// any public host. Leaving or entering "none" applies at its next start.
#[tauri::command]
pub(crate) fn chat_agent_machine_network(
    app: AppHandle,
    id: String,
    mode: cortex_machines::egress::MachineNetwork,
) -> Result<(), String> {
    let (dir, machines, image) = machine_parts(&app)?;
    let manager = MachineManager::podman(&machines, &image, &dir);
    Ok(agent_machine::set_network(&dir, &manager, &id, mode)?)
}

/// The agent machine's network for its page: mode, approved domains, what was refused recently
/// and what is allowed until it stops.
#[tauri::command]
pub(crate) fn chat_agent_machine_net(
    app: AppHandle,
    id: String,
) -> Result<crate::chat::machines::MachineNetView, String> {
    let (dir, machines, image) = machine_parts(&app)?;
    let manager = MachineManager::podman(&machines, &image, &dir);
    Ok(agent_machine::network_view(&dir, &manager, &id)?)
}

/// Whether the agent's runs with nobody there wait for the person when a site is blocked.
#[tauri::command]
pub(crate) fn chat_agent_machine_wait_for_sites(
    app: AppHandle,
    id: String,
    on: bool,
) -> Result<(), String> {
    Ok(agent_machine::set_wait_for_sites(
        &config_dir(&app)?,
        &id,
        on,
    )?)
}

/// Adds a domain to the agent's list, removes it, or allows it until the machine stops.
#[tauri::command]
pub(crate) fn chat_agent_machine_domain(
    app: AppHandle,
    id: String,
    domain: String,
    action: crate::chat::machines::DomainAction,
) -> Result<crate::chat::machines::DomainChange, String> {
    let (dir, machines, image) = machine_parts(&app)?;
    let manager = MachineManager::podman(&machines, &image, &dir);
    Ok(agent_machine::domain(&dir, &manager, &id, &domain, action)?)
}

/// Whether new chats go to the best-suited agent by themselves.
#[tauri::command]
pub fn chat_agent_routing(app: AppHandle, enabled: Option<bool>) -> Result<bool, String> {
    let dir = config_dir(&app)?;
    if let Some(on) = enabled {
        crate::chat::agents::set_routing(&dir, on)?;
    }
    Ok(crate::chat::agents::routing_enabled(&dir))
}

/// The agent's own files library (made on first use).
#[tauri::command]
pub fn chat_agent_files(
    app: AppHandle,
    id: String,
) -> Result<crate::chat::libraries::Library, String> {
    crate::chat::agents::files_library(&config_dir(&app)?, &id).map_err(String::from)
}

/// Opens an agent's browser profile in a window, to sign in to sites for it; `clear` forgets it.
#[tauri::command]
pub fn chat_agent_browser(
    app: AppHandle,
    agent_id: Option<String>,
    url: Option<String>,
    clear: bool,
) -> Result<(), String> {
    let dir = config_dir(&app)?;
    if clear {
        return crate::chat::webpage::clear_profile(&dir, agent_id.as_deref())
            .map_err(String::from);
    }
    crate::chat::webpage::open_profile(
        &dir,
        agent_id.as_deref(),
        url.as_deref().unwrap_or_default(),
    )
    .map_err(String::from)
}

/// Forgets an agent's code environment (its files and installed packages).
#[tauri::command]
pub fn chat_reset_agent_env(app: AppHandle, id: String) -> Result<(), String> {
    crate::chat::sandbox::reset_agent_env(&config_dir(&app)?, &id).map_err(String::from)
}

#[tauri::command]
pub async fn list_acp_registry(
    app: AppHandle,
    state: State<'_, ChatState>,
) -> Result<Vec<Offer>, String> {
    state
        .part::<Catalog>()
        .open(&config_dir(&app)?)
        .await
        .map_err(String::from)
}

#[tauri::command]
pub async fn install_acp_agent(
    app: AppHandle,
    state: State<'_, ChatState>,
    selection: String,
    confirmed: bool,
) -> Result<Vec<crate::chat::acp::AcpAgent>, String> {
    state
        .part::<Catalog>()
        .install(&config_dir(&app)?, &selection, confirmed)
        .await
        .map_err(String::from)
}

/// Preview a session grant, confirm the one-use selection, or revoke access.
/// Only the display path and model leave Rust; fingerprints and keys stay here.
#[tauri::command]
pub(crate) async fn chat_agent_providers(
    app: AppHandle,
    change: Option<profile::Change>,
) -> Result<profile::Reply, String> {
    let dir = config_dir(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        profile::settings(&app.state::<ChatState>(), &dir, change).map_err(String::from)
    })
    .await
    .map_err(|_| "Agent provider unavailable. Check access in Code.".to_string())?
}

/// The user's ACP agents; `agents` replaces them. Returns every one that can start.
#[tauri::command]
pub fn chat_acp_agents(
    app: AppHandle,
    agents: Option<Vec<crate::chat::acp::AcpAgent>>,
) -> Result<Vec<crate::chat::acp::AcpAgent>, String> {
    let dir = config_dir(&app)?;
    if let Some(list) = agents {
        crate::chat::acp::save(&dir, &list)?;
    }
    Ok(crate::chat::acp::all(&dir))
}

/// An agent added from a file, the tool servers that came with it, which are turned off, and the
/// tools already here that it asked for, which it does not have until the person gives them.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedAgent {
    id: String,
    name: String,
    servers: Vec<ImportedServer>,
    here: Vec<ImportedServer>,
    asks: Vec<String>,
    asks_all: bool,
}

/// A tool server of an imported agent: `runs` is the command it starts or the address it
/// connects to, for the person to see before turning it on.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedServer {
    connector_id: String,
    name: String,
    runs: String,
}

/// Adds an agent from an exported file, or returns `None` when cancelled.
#[tauri::command]
pub async fn chat_import_agent(app: AppHandle) -> Result<Option<ImportedAgent>, String> {
    use tauri_plugin_dialog::DialogExt;
    let Some(path) = crate::support::dialogs::pick_file(
        app.dialog()
            .file()
            .set_title("Import an agent")
            .add_filter("Agent", &["json"]),
    )
    .await?
    else {
        return Ok(None);
    };
    let path = path.into_path().map_err(|e| e.to_string())?;
    let text = crate::chat::at_rest::read_to_string(path).map_err(|e| e.to_string())?;
    let bundle: crate::chat::agents::Bundle = serde_json::from_str(&text)
        .map_err(|_| "This file is not an exported agent.".to_string())?;
    // Its tool servers are added when this computer does not have them yet, turned off: choosing
    // a file is not agreeing to run the programs it names. Their keys are set under Connectors.
    let account = crate::account::AccountId::parse(crate::chat::LOCAL_ACCOUNT)?;
    let existing = crate::tools::connectors::load_mcp_servers(&app, &account)?;
    let servers: Vec<crate::tools::connectors::McpServerConfig> = bundle
        .mcp_servers
        .iter()
        .filter_map(|value| serde_json::from_value(value.clone()).ok())
        .collect();
    let view = |server: &crate::tools::connectors::McpServerConfig| ImportedServer {
        connector_id: format!("mcp-{}", server.id),
        name: server.display_name.clone(),
        runs: server.transport.runs(),
    };
    let is_here = |id: &str| existing.iter().any(|s| s.id == id);
    // As the one here is, not as the file says.
    let here = existing
        .iter()
        .filter(|s| servers.iter().any(|new| new.id == s.id))
        .map(view)
        .collect();
    let new: Vec<_> = servers.into_iter().filter(|s| !is_here(&s.id)).collect();
    let brought: Vec<String> = new.iter().map(|s| view(s).connector_id).collect();
    let installed = crate::chat::agents::install(&config_dir(&app)?, bundle, &brought)?;
    let mut added = Vec::new();
    for server in new {
        let view = view(&server);
        let kept = crate::tools::commands::keep_server(
            server,
            true,
            app.clone(),
            app.state(),
            app.state(),
        );
        match kept.await {
            Ok(()) => added.push(view),
            Err(e) => log::warn!("could not add the agent's tool server {}: {e}", view.name),
        }
    }
    Ok(Some(ImportedAgent {
        id: installed.agent.id,
        name: installed.agent.name,
        servers: added,
        here,
        asks: installed.asks,
        asks_all: installed.asks_all,
    }))
}

/// Takes one recent file off the list, or all of them.
#[tauri::command]
pub fn chat_forget_recent_file(
    app: AppHandle,
    index: Option<usize>,
) -> Result<Vec<crate::chat::recent_files::RecentFile>, String> {
    crate::chat::recent_files::forget(&config_dir(&app)?, index).map_err(String::from)
}

/// An agent's notebook.
#[tauri::command]
pub fn chat_agent_notebook(app: AppHandle, id: String) -> Result<String, String> {
    Ok(crate::chat::agents::notebook(&config_dir(&app)?, &id))
}

#[tauri::command]
pub fn chat_save_agent_notebook(app: AppHandle, id: String, text: String) -> Result<(), String> {
    crate::chat::agents::save_notebook(&config_dir(&app)?, &id, &text).map_err(String::from)
}

/// What each agent's conversations cost this month, by agent id.
#[tauri::command]
pub fn chat_agent_spend(
    app: AppHandle,
) -> Result<std::collections::HashMap<String, crate::chat::agents::Spend>, String> {
    Ok(crate::chat::agents::spend_this_month(&config_dir(&app)?))
}

/// What a sub-agent did, step by step.
#[tauri::command]
pub fn chat_subagent_transcript(
    app: AppHandle,
    call_id: String,
    index: usize,
) -> Result<Vec<crate::chat::subagents::Step>, String> {
    Ok(crate::chat::subagents::transcript(
        &config_dir(&app)?,
        &call_id,
        index,
    ))
}

/// What a described agent needs: the connections to offer and the schedule its text implies
/// (R6.7). Hints are put to a local model only when `ask_local` and one is already served.
#[tauri::command]
pub async fn chat_agent_needs(
    description: String,
    tools: Vec<String>,
    ask_local: bool,
) -> crate::chat::agents::AgentNeeds {
    let decisor = ask_local.then(crate::chat::agents::local_decisor);
    crate::chat::agents::needs(&description, &tools, decisor.as_ref()).await
}

/// Drafts an agent from a description, with the default model.
#[tauri::command]
pub async fn chat_draft_agent(
    app: AppHandle,
    description: String,
    current: Option<crate::chat::agents::Agent>,
    ui_language: Option<String>,
) -> Result<crate::chat::agents::Agent, String> {
    use rig_core::completion::CompletionRequest;
    let dir = config_dir(&app)?;
    if description.trim().len() < 8 {
        return Err("Describe the agent in a sentence or two.".into());
    }
    let reference = providers::load(&dir)
        .default_model
        .ok_or("Choose a default model under Providers & models first.")?;
    let tools: Vec<&str> = TOOL_CHOICES.to_vec();
    let skills: Vec<String> = crate::chat::skills::list(&dir)
        .into_iter()
        .filter(|s| s.enabled)
        .map(|s| s.name)
        .collect();
    // With a draft already made, the description is a change to it (the builder is a conversation).
    let prompt = match &current {
        Some(agent) => crate::chat::agents::refine_prompt(
            agent,
            description.trim(),
            &tools,
            &skills,
            ui_language.as_deref(),
        ),
        None => crate::chat::agents::draft_prompt(
            description.trim(),
            &tools,
            &skills,
            ui_language.as_deref(),
        ),
    };
    let request = CompletionRequest::new(rig_core::completion::Message::user(prompt));
    let asked = engine::ask_text(&dir, &reference, request, 120);
    let text = crate::chat::audit::from("setup", "", None, asked).await?;
    let mut agent = crate::chat::agents::parse_draft(&text, &tools, &skills)?;
    if let Some(c) = current {
        agent.id = c.id;
    }
    Ok(agent)
}

#[tauri::command]
pub fn chat_workflows(app: AppHandle) -> Result<Vec<crate::chat::workflows::WorkflowView>, String> {
    let dir = config_dir(&app)?;
    Ok(crate::chat::workflows::views(
        &dir,
        crate::chat::workflows::load(&dir),
    ))
}

#[tauri::command]
pub fn chat_save_workflow(
    app: AppHandle,
    workflow: crate::chat::workflows::Workflow,
) -> Result<Vec<crate::chat::workflows::WorkflowView>, String> {
    let dir = config_dir(&app)?;
    let all = crate::chat::workflows::save(&dir, workflow)?;
    Ok(crate::chat::workflows::views(&dir, all))
}

#[tauri::command]
pub fn chat_delete_workflow(
    app: AppHandle,
    id: String,
) -> Result<Vec<crate::chat::workflows::WorkflowView>, String> {
    let dir = config_dir(&app)?;
    let all = crate::chat::workflows::delete(&dir, &id)?;
    let _ = crate::chat::versions::set_production(&dir, "workflows", &id, None);
    Ok(crate::chat::workflows::views(&dir, all))
}

/// Marks a version of an agent, workflow or tool as production (`value`), or clears the mark.
#[tauri::command]
pub fn chat_set_production(
    app: AppHandle,
    kind: String,
    id: String,
    value: Option<serde_json::Value>,
) -> Result<Option<crate::chat::versions::Production>, String> {
    crate::chat::versions::set_production(&config_dir(&app)?, &kind, &id, value)
        .map_err(String::from)
}

/// Drafts a workflow from a description, or revises `current` as `request` asks.
#[tauri::command]
pub async fn chat_draft_workflow(
    app: AppHandle,
    request: String,
    current: Option<crate::chat::workflows::Workflow>,
) -> Result<crate::chat::workflows::Workflow, String> {
    use rig_core::completion::CompletionRequest;
    let dir = config_dir(&app)?;
    if request.trim().len() < 4 {
        return Err("Say what the workflow is for, or what to change.".into());
    }
    let reference = providers::load(&dir)
        .default_model
        .ok_or("Choose a default model under Providers & models first.")?;
    let prompt = crate::chat::workflows::draft_prompt(
        request.trim(),
        current
            .as_ref()
            .filter(|w| !w.steps.is_empty() || !w.name.is_empty()),
    );
    let request = CompletionRequest::new(rig_core::completion::Message::user(prompt));
    let asked = engine::ask_text(&dir, &reference, request, 120);
    let text = crate::chat::audit::from("setup", "", None, asked).await?;
    let mut draft = crate::chat::workflows::parse_draft(&text)?;
    if let Some(c) = current {
        draft.id = c.id;
        draft.builtin = c.builtin;
    }
    Ok(draft)
}
