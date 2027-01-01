//! App-wide settings: sync, backups, encryption, storage health, the activity log, document extraction, the vector store, the local API, chat apps and the interface.

use super::*;

/// Telegram settings, with whether a token is saved.
#[tauri::command]
pub async fn chat_telegram(app: AppHandle) -> Result<crate::chat::telegram::Settings, String> {
    let mut s = crate::chat::telegram::load(&config_dir(&app)?);
    s.has_token = crate::chat::telegram::token().await.is_some();
    Ok(s)
}

/// Saves a bot token after checking it with Telegram; empty removes it.
#[tauri::command]
pub async fn chat_set_telegram_token(
    app: AppHandle,
    token: String,
) -> Result<crate::chat::telegram::Settings, String> {
    let dir = config_dir(&app)?;
    let mut s = crate::chat::telegram::load(&dir);
    if token.trim().is_empty() {
        crate::chat::telegram::set_token("").await?;
        s.enabled = false;
        s.bot_name = None;
    } else {
        s.bot_name = Some(crate::chat::telegram::check(token.trim()).await?);
        crate::chat::telegram::set_token(&token).await?;
    }
    crate::chat::telegram::save(&dir, &s)?;
    chat_telegram(app).await
}

/// Changes the Telegram settings: on/off, agent, changes allowed, approvals from the phone and
/// whether irreversible calls may be approved there; opens pairing or unpairs.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn chat_save_telegram(
    app: AppHandle,
    enabled: bool,
    agent_id: Option<String>,
    allow_changes: bool,
    act_outside: bool,
    approvals: bool,
    approve_irreversible: bool,
    open_pairing: bool,
    unpair: Option<i64>,
) -> Result<crate::chat::telegram::Settings, String> {
    let dir = config_dir(&app)?;
    let mut s = crate::chat::telegram::load(&dir);
    s.enabled = enabled;
    s.agent_id = agent_id.filter(|a| !a.is_empty());
    s.allow_changes = allow_changes;
    s.act_outside = act_outside;
    s.approvals = approvals;
    s.approve_irreversible = approve_irreversible;
    if open_pairing {
        let mut b = [0u8; 4];
        rand::fill(&mut b);
        s.pairing_code = Some(format!("{:06}", u32::from_le_bytes(b) % 1_000_000));
    }
    if let Some(id) = unpair {
        if let Some(i) = s.paired.iter().position(|p| *p == id) {
            s.paired.remove(i);
            if i < s.paired_names.len() {
                s.paired_names.remove(i);
            }
        }
    }
    crate::chat::telegram::save(&dir, &s)?;
    if s.enabled || s.approvals {
        crate::chat::telegram::start(&app);
    }
    chat_telegram(app).await
}

#[tauri::command]
pub async fn chat_discord(app: AppHandle) -> Result<crate::chat::discord::Settings, String> {
    let mut s = crate::chat::discord::load(&config_dir(&app)?);
    s.has_token = crate::chat::discord::token().await.is_some();
    Ok(s)
}

/// Saves the bot token after checking it with Discord; empty removes it.
#[tauri::command]
pub async fn chat_set_discord_token(
    app: AppHandle,
    token: String,
) -> Result<crate::chat::discord::Settings, String> {
    let dir = config_dir(&app)?;
    let mut s = crate::chat::discord::load(&dir);
    if token.trim().is_empty() {
        crate::chat::discord::set_token("").await?;
        s.enabled = false;
        s.bot_name = None;
    } else {
        s.bot_name = Some(crate::chat::discord::check(token.trim()).await?);
        crate::chat::discord::set_token(&token).await?;
    }
    crate::chat::discord::save(&dir, &s)?;
    chat_discord(app).await
}

#[tauri::command]
pub async fn chat_save_discord(
    app: AppHandle,
    enabled: bool,
    agent_id: Option<String>,
    allow_changes: bool,
    act_outside: bool,
    open_pairing: bool,
    unpair: Option<String>,
) -> Result<crate::chat::discord::Settings, String> {
    let dir = config_dir(&app)?;
    let mut s = crate::chat::discord::load(&dir);
    s.enabled = enabled;
    s.agent_id = agent_id.filter(|a| !a.is_empty());
    s.allow_changes = allow_changes;
    s.act_outside = act_outside;
    if open_pairing {
        let mut b = [0u8; 4];
        rand::fill(&mut b);
        s.pairing_code = Some(format!("{:06}", u32::from_le_bytes(b) % 1_000_000));
    }
    if let Some(id) = unpair {
        s.paired.retain(|p| *p != id);
    }
    crate::chat::discord::save(&dir, &s)?;
    if s.enabled {
        crate::chat::discord::start(&app);
    }
    chat_discord(app).await
}

#[tauri::command]
pub async fn chat_slack(app: AppHandle) -> Result<crate::chat::slack::Settings, String> {
    let mut s = crate::chat::slack::load(&config_dir(&app)?);
    s.has_tokens = crate::chat::slack::tokens().await.is_some();
    Ok(s)
}

/// Saves the app-level and bot tokens after checking them with Slack; empty removes them.
#[tauri::command]
pub async fn chat_set_slack_tokens(
    app: AppHandle,
    app_token: String,
    bot_token: String,
) -> Result<crate::chat::slack::Settings, String> {
    let dir = config_dir(&app)?;
    let mut s = crate::chat::slack::load(&dir);
    if app_token.trim().is_empty() && bot_token.trim().is_empty() {
        crate::chat::slack::set_tokens("", "").await?;
        s.enabled = false;
        s.team = None;
    } else {
        s.team = Some(crate::chat::slack::check(app_token.trim(), bot_token.trim()).await?);
        crate::chat::slack::set_tokens(&app_token, &bot_token).await?;
    }
    crate::chat::slack::save(&dir, &s)?;
    chat_slack(app).await
}

#[tauri::command]
pub async fn chat_save_slack(
    app: AppHandle,
    enabled: bool,
    agent_id: Option<String>,
    allow_changes: bool,
    act_outside: bool,
    open_pairing: bool,
    unpair: Option<String>,
) -> Result<crate::chat::slack::Settings, String> {
    let dir = config_dir(&app)?;
    let mut s = crate::chat::slack::load(&dir);
    s.enabled = enabled;
    s.agent_id = agent_id.filter(|a| !a.is_empty());
    s.allow_changes = allow_changes;
    s.act_outside = act_outside;
    if open_pairing {
        let mut b = [0u8; 4];
        rand::fill(&mut b);
        s.pairing_code = Some(format!("{:06}", u32::from_le_bytes(b) % 1_000_000));
    }
    if let Some(id) = unpair {
        s.paired.retain(|p| *p != id);
    }
    crate::chat::slack::save(&dir, &s)?;
    if s.enabled {
        crate::chat::slack::start(&app);
    }
    chat_slack(app).await
}

/// The interface languages on offer, as (code, name).
#[tauri::command]
pub fn chat_ui_languages() -> Vec<(String, String)> {
    crate::chat::ui_language::LANGUAGES
        .iter()
        .map(|(c, n)| (c.to_string(), n.to_string()))
        .collect()
}

/// Encryption at rest: whether it is on, and how many files are sealed.
#[tauri::command]
pub async fn chat_encryption_status(
    app: AppHandle,
) -> Result<crate::chat::at_rest::Status, String> {
    let dir = config_dir(&app)?;
    tokio::task::spawn_blocking(move || crate::chat::at_rest::status(&dir))
        .await
        .map_err(|e| e.to_string())
}

/// Why the data is locked, when something in the folder needs the key and it is not in hand.
#[tauri::command]
pub(crate) async fn chat_data_lock(
    app: AppHandle,
) -> Result<Option<crate::chat::at_rest::DataLock>, String> {
    let dir = config_dir(&app)?;
    tokio::task::spawn_blocking(move || crate::chat::at_rest::data_lock(&dir))
        .await
        .map_err(|e| e.to_string())
}

/// "Try again" while everything is locked: with the key back, Cortex starts again, because what
/// it reads only at start was not there to read. Otherwise returns why it is still locked.
#[tauri::command]
pub(crate) async fn chat_unlock_data(
    app: AppHandle,
) -> Result<Option<crate::chat::at_rest::DataLock>, String> {
    let dir = config_dir(&app)?;
    if crate::chat::at_rest::key_is_back(&dir).await? {
        crate::app_windows::close_all(&app).await;
        app.restart();
    }
    chat_data_lock(app).await
}

/// "Encrypt and use": the files the card listed, that were not encrypted and waited. Cortex
/// starts again, because some of it is read, or brought up to date, only at start.
#[tauri::command]
pub(crate) async fn chat_use_plain_files(app: AppHandle, paths: Vec<String>) -> Result<(), String> {
    let dir = config_dir(&app)?;
    tokio::task::spawn_blocking(move || crate::chat::at_rest::accept(&dir, &paths))
        .await
        .map_err(|e| e.to_string())??;
    chat_unlock_data(app).await.map(drop)
}

/// Turns encryption at rest on or off; returns how many files were converted.
#[tauri::command]
pub async fn chat_set_encryption(app: AppHandle, on: bool) -> Result<usize, String> {
    let dir = config_dir(&app)?;
    if on {
        crate::chat::at_rest::enable(&dir)
            .await
            .map_err(String::from)
    } else {
        crate::chat::at_rest::disable(&dir)
            .await
            .map_err(String::from)
    }
}

#[tauri::command]
pub async fn chat_sync_settings(app: AppHandle) -> Result<SyncView, String> {
    let settings = crate::chat::sync::shown_settings(&config_dir(&app)?);
    Ok(SyncView {
        settings,
        has_passphrase: crate::chat::sync::passphrase()
            .await
            .ok()
            .flatten()
            .is_some(),
    })
}

/// Sets the sync folder, interval and passphrase; checks the passphrase against the folder
/// (another device may have set it up) before saving. `folder: None` turns sync off.
#[tauri::command]
pub async fn chat_save_sync_settings(
    app: AppHandle,
    folder: Option<String>,
    every_minutes: u32,
    passphrase: Option<String>,
) -> Result<SyncView, String> {
    let dir = config_dir(&app)?;
    let mut settings = crate::chat::sync::settings(&dir);
    let Some(folder) = folder.filter(|f| !f.trim().is_empty()) else {
        settings.folder = None;
        crate::chat::sync::save_settings(&dir, &settings)?;
        crate::chat::sync::set_passphrase(None).await?;
        return chat_sync_settings(app).await;
    };
    let phrase = match passphrase.filter(|p| !p.is_empty()) {
        Some(p) => p,
        None => crate::chat::sync::passphrase()
            .await?
            .ok_or("Set a passphrase: it encrypts everything in the sync folder.")?,
    };
    let remote = crate::chat::sync::remote_dir(&folder);
    let check = phrase.clone();
    tokio::task::spawn_blocking(move || crate::chat::sync::unlock(&remote, &check))
        .await
        .map_err(|e| e.to_string())??;
    crate::chat::sync::set_passphrase(Some(&phrase)).await?;
    settings.folder = Some(folder);
    settings.every_minutes = every_minutes.min(24 * 60);
    crate::chat::sync::save_settings(&dir, &settings)?;
    chat_sync_settings(app).await
}

/// Opens the folder of the versions that sync set aside. The page names no path.
#[tauri::command]
pub(crate) fn chat_open_sync_kept(app: AppHandle) -> Result<(), String> {
    let folder = crate::chat::sync::kept_folder(&config_dir(&app)?);
    if !folder.is_dir() {
        return Err("Nothing is set aside on this computer.".into());
    }
    open::that_detached(&folder).map_err(|e| format!("The folder could not be opened: {e}"))
}

/// Syncs now; returns how much was done.
#[tauri::command]
pub async fn chat_sync_now(app: AppHandle) -> Result<crate::chat::sync::Totals, String> {
    let elsewhere = crate::chat::live_runs::live_conversations;
    let report = crate::chat::sync::run(&app, &config_dir(&app)?, elsewhere).await?;
    Ok(report.totals())
}

/// The update preferences: whether to check at start, and which channel.
#[tauri::command]
pub fn chat_diagnostics_prefs(
    app: AppHandle,
) -> Result<crate::reporting::DiagnosticsPrefs, String> {
    Ok(crate::reporting::load_prefs(
        &crate::settings::get_config_dir(&app)?,
    ))
}

#[tauri::command]
pub fn chat_set_diagnostics_prefs(
    app: AppHandle,
    prefs: crate::reporting::DiagnosticsPrefs,
) -> Result<(), String> {
    crate::reporting::save_prefs(&crate::settings::get_config_dir(&app)?, &prefs)
}

/// Looks for a newer version now, because the person asked (Settings → Updates → Check now):
/// the same check as the app menu's, which works whatever the automatic setting says.
#[tauri::command]
pub async fn chat_check_for_updates(app: AppHandle) {
    crate::updater::check_and_prompt(&app).await;
}

/// The local API's latest requests, newest first.
#[tauri::command]
pub fn chat_api_server_log(
    server: State<'_, crate::chat::api_server::ApiServer>,
) -> Vec<crate::chat::api_server::LogEntry> {
    crate::chat::api_server::recent(&server)
}

#[tauri::command]
pub async fn chat_api_server(app: AppHandle) -> Result<ApiServerView, String> {
    api_server_view(&app).await
}

/// Saves the local API's settings and starts, restarts or stops it to match.
#[tauri::command]
pub async fn chat_save_api_server(
    app: AppHandle,
    settings: crate::chat::api_server::ApiServerSettings,
    regenerate_token: bool,
) -> Result<ApiServerView, String> {
    crate::chat::api_server::save(&config_dir(&app)?, &settings)?;
    if regenerate_token {
        crate::chat::api_server::token(true).await?;
    }
    crate::chat::api_server::apply(&app).await;
    api_server_view(&app).await
}

/// The languages code blocks can run in, for their Run buttons.
#[tauri::command]
pub fn chat_snippet_languages() -> Vec<&'static str> {
    crate::chat::sandbox::languages()
}

/// Deleted conversations, kept for 30 days.
#[tauri::command]
pub fn chat_trash(app: AppHandle) -> Result<Vec<crate::chat::backup::TrashItem>, String> {
    Ok(crate::chat::backup::list_trash(&config_dir(&app)?))
}

/// The activity log: how many entries of each kind, since when, whether the chain verifies,
/// whether it is locked, and how long it keeps entries; `retention` changes that first.
#[tauri::command]
pub fn chat_audit_summary(
    app: AppHandle,
    retention: Option<crate::chat::audit::Retention>,
) -> Result<serde_json::Value, String> {
    use crate::chat::audit::{Kind, Outcome};
    let dir = config_dir(&app)?;
    if let Some(r) = retention {
        crate::chat::audit::set_retention(&dir, r).map_err(String::from)?;
    }
    // A gap is said as soon as the log can be written again, this look included.
    crate::chat::audit::mend(&dir);
    let not_recording = crate::chat::audit::gap(&dir)
        .map(|g| g.reason)
        .or_else(|| {
            crate::chat::at_rest::held_key_for(&dir)
                .is_none()
                .then_some(crate::chat::audit::Reason::NoKey)
        })
        .or_else(|| crate::chat::audit::writable(&dir).err());
    let unread = crate::chat::audit::holes_of(&dir);
    let (all, verified, policy) = crate::chat::audit::summary(&dir);
    let count =
        |f: &dyn Fn(&crate::chat::audit::Entry) -> bool| all.iter().filter(|e| f(e)).count();
    let tool = |e: &crate::chat::audit::Entry| matches!(e.kind, Kind::Tool | Kind::ExternalTool);
    Ok(serde_json::json!({
        "count": all.len(),
        "since": all.first().map(|e| e.at),
        "tools": count(&|e| tool(e)),
        "errors": count(&|e| tool(e) && e.outcome == Outcome::Error),
        "approvals": count(&|e| e.kind == Kind::Approval),
        "denied": count(&|e| e.kind == Kind::Approval && e.outcome == Outcome::Denied),
        "timedOut": count(&|e| e.kind == Kind::Approval && e.outcome == Outcome::TimedOut),
        "egress": count(&|e| e.kind == Kind::Egress),
        // Requests of agent machines their proxy refused (R6.12), apart from approvals.
        "netBlocked": count(&|e| e.kind == Kind::MachineNetwork && e.outcome == Outcome::Denied),
        "verified": verified,
        // Why new activity is not being recorded, when it is not.
        "notRecording": not_recording,
        // Parts that are there and cannot be read, by the times around them.
        "unread": unread,
        "retention": policy,
    }))
}

/// Entries of the activity log, newest first, for the "Registo de atividade" view: `kind` is
/// `cloud` (requests sent out), `approvals`, `network` (agent machines' requests) or anything
/// else for all; `chat` matches a chat id
/// or an agent's name, `tool` a part of the tool's name. `before` pages back from a `seq`.
#[tauri::command]
pub(crate) fn chat_audit_view(
    app: AppHandle,
    kind: Option<String>,
    chat: Option<String>,
    tool: Option<String>,
    before: Option<u64>,
) -> Result<Vec<crate::chat::audit::Entry>, String> {
    use crate::chat::audit::Kind;
    const PAGE: usize = 500;
    let tool = tool.map(|t| t.to_lowercase()).filter(|t| !t.is_empty());
    let chat = chat.filter(|c| !c.is_empty());
    Ok(crate::chat::audit::entries(&config_dir(&app)?, None)
        .into_iter()
        .rev()
        .filter(|e| before.is_none_or(|b| e.seq < b))
        .filter(|e| match kind.as_deref() {
            Some("cloud") => e.kind == Kind::Egress,
            Some("approvals") => matches!(e.kind, Kind::Approval | Kind::Grant | Kind::Revoke),
            Some("network") => e.kind == Kind::MachineNetwork,
            _ => true,
        })
        .filter(|e| {
            chat.as_deref()
                .is_none_or(|c| e.conversation == c || e.agent.as_deref() == Some(c))
        })
        .filter(|e| {
            tool.as_deref()
                .is_none_or(|t| e.tool.to_lowercase().contains(t))
        })
        .take(PAGE)
        .collect())
}

/// The log as lines a person reads, newest first, after the `skip` already shown.
#[tauri::command]
pub(crate) async fn chat_audit_lines(
    app: AppHandle,
    skip: Option<usize>,
) -> Result<Vec<crate::chat::audit::ActivityLine>, String> {
    const PAGE: usize = 100;
    let dir = config_dir(&app)?;
    let titles = crate::chat::store::list_conversations(&dir)
        .into_iter()
        .map(|c| (c.id, c.title))
        .collect();
    let chats = crate::chat::audit::Chats { titles };
    let entries = crate::chat::audit::entries(&dir, None);
    Ok(crate::chat::audit::lines(&entries, &chats)
        .into_iter()
        .skip(skip.unwrap_or_default())
        .take(PAGE)
        .collect())
}

/// "Always allow" in chats: every grant with its chat's title; `revoke` takes one back first.
/// Grants of chats that are gone are dropped.
#[tauri::command]
pub(crate) fn chat_grants(
    app: AppHandle,
    state: tauri::State<'_, ChatState>,
    revoke: Option<String>,
) -> Result<Vec<serde_json::Value>, String> {
    let dir = config_dir(&app)?;
    if let Some(id) = revoke {
        state
            .part::<crate::chat::terminal::Terminals>()
            .revoke_grant(&dir, &id)
            .map_err(String::from)?;
    }
    let titles: std::collections::HashMap<String, String> =
        crate::chat::store::list_conversations(&dir)
            .into_iter()
            .map(|c| (c.id, c.title))
            .collect();
    Ok(
        crate::chat::grants::forget_missing(&dir, |id| titles.contains_key(id))
            .into_iter()
            .map(|g| {
                serde_json::json!({
                    "id": g.id,
                    "conversation": g.conversation,
                    "title": titles.get(&g.conversation).cloned().unwrap_or_default(),
                    "tool": g.tool,
                    "agent": g.agent,
                    "folder": g.folder.map(|f| f.chosen.unwrap_or(f.path)),
                    "at": g.at,
                })
            })
            .collect(),
    )
}

/// Clears the activity log, leaving one entry that says so, and the page-read log with it.
#[tauri::command]
pub fn chat_clear_audit(app: AppHandle) -> Result<(), String> {
    let dir = config_dir(&app)?;
    crate::chat::audit::start_over(&dir).map_err(String::from)?;
    crate::chat::page_reads::clear(&dir).map_err(String::from)
}

/// The document extraction engine (built-in, Tika or Docling); `change` sets it.
#[tauri::command]
pub fn chat_extraction(
    app: AppHandle,
    change: Option<crate::chat::extraction::Extraction>,
) -> Result<crate::chat::extraction::Extraction, String> {
    let dir = config_dir(&app)?;
    if let Some(e) = change {
        crate::chat::extraction::save(&dir, &e)?;
    }
    Ok(crate::chat::extraction::load(&dir))
}

/// Checks the Qdrant server in the saved settings; returns its version.
#[tauri::command]
pub async fn chat_check_vector_store(app: AppHandle) -> Result<String, String> {
    let dir = config_dir(&app)?;
    let settings = crate::chat::embeddings::load(&dir);
    if settings.qdrant_url.is_empty() {
        return Err("Enter the Qdrant server's address first.".into());
    }
    crate::chat::embeddings::qdrant::check(&dir, &settings)
        .await
        .map_err(String::from)
}

/// What a Qdrant at `url` would receive: whether it is on this computer, whether Privado holds it
/// back, and how many libraries and passages would be copied there, for the window to confirm
/// a switch to a server elsewhere once.
#[tauri::command]
pub fn chat_vector_store_preview(
    app: AppHandle,
    url: String,
) -> Result<crate::chat::embeddings::reach::Preview, String> {
    Ok(crate::chat::embeddings::reach::preview(
        &config_dir(&app)?,
        &url,
    ))
}

/// How the stored data is doing: counts, size, backups, and files that cannot be read.
#[tauri::command]
pub async fn chat_storage_health(app: AppHandle) -> Result<crate::chat::backup::Health, String> {
    let dir = config_dir(&app)?;
    tokio::task::spawn_blocking(move || crate::chat::backup::health(&dir))
        .await
        .map_err(|e| e.to_string())
}
