//! The connector commands of the native page's Connectors and Settings: enabling connectors,
//! tool policies, approvals, MCP servers and connecting them.

use super::auth::{active_secret_store, Interactive, SecretStore};
use super::connector_state::{save_connector_state, ConnectorState, ToolPolicy};
use super::connectors::mcp::{destination_fingerprint, validate_server_id};
use super::connectors::{load_mcp_servers, save_mcp_servers, McpConnector, McpServerConfig};
use super::registry::{ApprovalDecision, ConnectorManifest, ToolRegistry};
use super::{emit_connector_changed, emit_connectors_changed};
use crate::account::{AccountId, ActiveAccount};
use log::{info, warn};
use serde_json::Value;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

/// Whether two saved configurations point at the same server in the same way.
///
/// Display-name and description edits keep history; changing where or how it connects does not.
fn same_transport(before: &McpServerConfig, after: &McpServerConfig) -> bool {
    serde_json::to_value(&before.transport).ok() == serde_json::to_value(&after.transport).ok()
}

/// Whether stored secrets can stay: same destination and the same auth mode. A mode change
/// must clear them too, or a token left by `Token@A → None@A` would be sent on `→ Token@B`.
/// The keychain enforces the same rule on load, for edits that bypass this form.
fn keeps_credentials(before: &McpServerConfig, after: &McpServerConfig) -> bool {
    destination_fingerprint(before) == destination_fingerprint(after)
}

/// Keys to clear before saving `next`: none while credentials stay valid, else everything the
/// id may hold. A first save also clears, sweeping entries a removed server left behind.
fn stale_secret_keys(existing: Option<&McpServerConfig>, next: &McpServerConfig) -> Vec<String> {
    match existing {
        Some(previous) if keeps_credentials(previous, next) => vec![],
        Some(previous) => super::connectors::mcp::secret_keys_for_id(&next.id, &[previous, next]),
        None => super::connectors::mcp::secret_keys_for_id(&next.id, &[next]),
    }
}

/// Fails on the first error so the caller can leave the config untouched: the keychain
/// backends already treat a missing key as success, and defer a delete the keychain can't do
/// yet, so an error means the secret could still be loaded.
async fn delete_secrets(secrets: &dyn SecretStore, keys: &[String]) -> Result<(), String> {
    for key in keys {
        secrets
            .delete(key)
            .await
            .map_err(|e| format!("could not clear stored credentials: {e}"))?;
    }
    Ok(())
}

fn require_account(active: &ActiveAccount) -> Result<AccountId, String> {
    active
        .get()
        .ok_or_else(|| "no account is signed in".to_string())
}

#[tauri::command]
pub async fn get_tool_registry(
    registry: State<'_, ToolRegistry>,
) -> Result<Vec<ConnectorManifest>, String> {
    Ok(registry.all_manifests())
}

#[tauri::command]
pub async fn set_connector_enabled(
    connector_id: String,
    enabled: bool,
    active: State<'_, ActiveAccount>,
    registry: State<'_, ToolRegistry>,
    app_handle: AppHandle,
) -> Result<(), String> {
    let account = require_account(&active)?;
    let save = |state: &ConnectorState| save_connector_state(&app_handle, &account, state);
    turn(&registry, &connector_id, enabled, save).await?;
    if enabled {
        super::warm_up(&app_handle, &connector_id);
    }
    // The Shell has one switch (change `dogfood-fixes-1`): turning it on in Ligações also allows
    // shell commands in Settings, so the card is never left saying "Needs setup".
    if connector_id == SHELL {
        let mut settings = crate::settings::load_account_settings(&app_handle, &account)?;
        if settings.bash_enabled != enabled {
            settings.bash_enabled = enabled;
            crate::settings::save_account_settings(&app_handle, &account, &settings)?;
            on_settings_saved(&app_handle, registry.inner(), &account).await;
        }
    }
    emit_connectors_changed(&app_handle);
    Ok(())
}

/// Turns a connector on or off and saves it. Off means its program or connection ends too, not
/// only that chats are not offered it, and also when it could not be saved.
async fn turn(
    registry: &ToolRegistry,
    connector_id: &str,
    enabled: bool,
    save: impl FnOnce(&ConnectorState) -> Result<(), String>,
) -> Result<(), String> {
    registry.set_connector_enabled(connector_id, enabled);
    let saved = save(&registry.state_snapshot());
    if !enabled {
        registry.close_session(connector_id).await;
    }
    saved
}

/// The Shell connector's id.
const SHELL: &str = "bash";

/// The other half of the Shell's one switch: Settings → "Allow shell commands" turns the Shell
/// connector on or off in Ligações too. Called when the saved setting changed.
pub fn on_shell_setting_changed(
    app_handle: &AppHandle,
    registry: &ToolRegistry,
    account: &AccountId,
    enabled: bool,
) -> Result<(), String> {
    if registry.is_connector_enabled(SHELL) == enabled {
        return Ok(());
    }
    registry.set_connector_enabled(SHELL, enabled);
    save_connector_state(app_handle, account, &registry.state_snapshot())?;
    emit_connectors_changed(app_handle);
    Ok(())
}

/// The user's answer to an approval card, given in the view of `conversation_id` (none for a view
/// of no conversation). Refused when the request belongs to another conversation: the request
/// keeps waiting for its own chat.
#[tauri::command]
pub fn respond_tool_approval(
    request_id: String,
    conversation_id: Option<String>,
    approved: bool,
    always: Option<bool>,
    approvals: State<'_, super::approvals::PendingApprovals>,
) -> Result<(), String> {
    let decision = match (approved, always.unwrap_or(false)) {
        (false, _) => ApprovalDecision::Deny,
        (true, false) => ApprovalDecision::Once,
        (true, true) => ApprovalDecision::Always,
    };
    match approvals.respond(&request_id, conversation_id.as_deref(), decision) {
        super::approvals::Answer::WrongConversation => {
            Err("This approval belongs to another chat. Open that chat to answer it.".into())
        }
        super::approvals::Answer::Delivered | super::approvals::Answer::Unknown => Ok(()),
    }
}

#[tauri::command]
pub async fn set_tool_policy(
    connector_id: String,
    tool_name: String,
    policy: ToolPolicy,
    active: State<'_, ActiveAccount>,
    registry: State<'_, ToolRegistry>,
    app_handle: AppHandle,
) -> Result<(), String> {
    registry.set_tool_policy(&connector_id, &tool_name, policy);
    save_connector_state(
        &app_handle,
        &require_account(&active)?,
        &registry.state_snapshot(),
    )?;
    emit_connectors_changed(&app_handle);
    Ok(())
}

/// Settings' "Always allow": the tool runs without asking, even after the conversation, or a
/// scheduled run, has read untrusted content. Only the main windows hold its permission.
// IPC: own permission (see permissions/windows.toml)
#[tauri::command]
pub async fn always_allow_tool(
    connector_id: String,
    tool_name: String,
    active: State<'_, ActiveAccount>,
    registry: State<'_, ToolRegistry>,
    app_handle: AppHandle,
) -> Result<(), String> {
    registry.always_allow(&connector_id, &tool_name);
    save_connector_state(
        &app_handle,
        &require_account(&active)?,
        &registry.state_snapshot(),
    )?;
    emit_connectors_changed(&app_handle);
    Ok(())
}

#[tauri::command]
pub async fn connect_connector(
    connector_id: String,
    credentials: Option<Value>,
    attempt_id: Option<String>,
    registry: State<'_, ToolRegistry>,
    app_handle: AppHandle,
) -> Result<(), String> {
    registry
        .connect_attempt(
            &connector_id,
            credentials,
            Interactive::Yes,
            attempt_id.as_deref(),
        )
        .await
        .map_err(|e| {
            warn!("connect_connector {connector_id} failed: {}", e.kind());
            e.to_ipc_string()
        })?;

    emit_connector_changed(&app_handle, &connector_id);
    Ok(())
}

#[tauri::command]
pub async fn cancel_connector_connection(
    connector_id: String,
    attempt_id: String,
    registry: State<'_, ToolRegistry>,
) -> Result<(), String> {
    registry.cancel_connection(&connector_id, &attempt_id);
    Ok(())
}

#[tauri::command]
pub async fn disconnect_connector(
    connector_id: String,
    registry: State<'_, ToolRegistry>,
    app_handle: AppHandle,
) -> Result<(), String> {
    registry
        .disconnect(&connector_id)
        .await
        .map_err(|e| e.to_ipc_string())?;
    emit_connector_changed(&app_handle, &connector_id);
    Ok(())
}

#[tauri::command]
pub async fn save_mcp_server(
    server: McpServerConfig,
    app_handle: AppHandle,
    active: State<'_, ActiveAccount>,
    registry: State<'_, ToolRegistry>,
) -> Result<(), String> {
    keep_server(server, false, app_handle, active, registry).await
}

/// Saves `server`. One that came in somebody's file is added turned `off`: nothing of it runs or
/// connects until the person has seen what it is and turns it on.
pub(crate) async fn keep_server(
    server: McpServerConfig,
    off: bool,
    app_handle: AppHandle,
    active: State<'_, ActiveAccount>,
    registry: State<'_, ToolRegistry>,
) -> Result<(), String> {
    validate_server_id(&server.id)?;
    let connector_id = format!("mcp-{}", server.id);
    let _operation = registry
        .try_connector_operation(&connector_id)
        .map_err(|e| e.to_ipc_string())?;
    let account = require_account(&active)?;
    let mut servers = super::connectors::load_mcp_servers(&app_handle, &account)?;
    let existing = servers.iter().position(|s| s.id == server.id);
    let previous = existing.map(|index| &servers[index]);
    let transport_changed = previous.is_none_or(|previous| !same_transport(previous, &server));

    // Before the save: if a delete fails, the old config keeps the old secrets tied to the old
    // destination.
    let secrets = active_secret_store(&active)?;
    let stale_keys = stale_secret_keys(previous, &server);
    delete_secrets(secrets.as_ref(), &stale_keys).await?;

    if off {
        // Before the server is saved, so no failure in between leaves it on.
        registry.set_connector_enabled(&connector_id, false);
        save_connector_state(&app_handle, &account, &registry.state_snapshot())?;
    }
    match existing {
        Some(index) => servers[index] = server.clone(),
        None => servers.push(server.clone()),
    }
    save_mcp_servers(&app_handle, &account, &servers)?;

    if transport_changed {
        registry.forget_success_history(&connector_id);
    }
    use super::connectors::mcp::{HttpAuth, McpTransport};
    // A server that needs no sign-in is started once now, so its tools are listed and offered
    // in chats right away rather than after a manual connect.
    let starts_alone = matches!(
        server.transport,
        McpTransport::Stdio { .. }
            | McpTransport::Http {
                auth: HttpAuth::None,
                ..
            }
    );
    registry
        .replace(
            McpConnector::from_config(server, active_secret_store(&active)?, &app_handle, &account)
                .await,
        )
        .await;
    drop(_operation);
    if starts_alone && registry.is_connector_enabled(&connector_id) {
        match registry
            .connect_attempt(&connector_id, None, Interactive::No, None)
            .await
        {
            Ok(()) => info!("{connector_id} started and listed its tools"),
            Err(e) => warn!("{connector_id} could not be started yet: {}", e.kind()),
        }
        emit_connector_changed(&app_handle, &connector_id);
    }
    Ok(())
}

#[tauri::command]
pub async fn remove_mcp_server(
    server_id: String,
    app_handle: AppHandle,
    active: State<'_, ActiveAccount>,
    registry: State<'_, ToolRegistry>,
) -> Result<(), String> {
    let connector_id = format!("mcp-{server_id}");
    let _operation = registry
        .try_connector_operation(&connector_id)
        .map_err(|e| e.to_ipc_string())?;
    let account = require_account(&active)?;
    let mut servers = load_mcp_servers(&app_handle, &account)?;
    let removed: Vec<&McpServerConfig> = servers.iter().filter(|s| s.id == server_id).collect();

    // Before the save, so a failed delete leaves the server listed rather than leaving its
    // secrets behind for the next server saved under this id.
    let secrets = active_secret_store(&active)?;
    let keys = super::connectors::mcp::secret_keys_for_id(&server_id, &removed);
    delete_secrets(secrets.as_ref(), &keys).await?;

    servers.retain(|s| s.id != server_id);
    save_mcp_servers(&app_handle, &account, &servers)?;

    let _ = registry.disconnect_locked(&connector_id).await;
    registry.retire(&connector_id).await;
    if let Ok(path) = super::connectors::mcp::mcp_tools_path(&app_handle, &account, &server_id) {
        let _ = std::fs::remove_file(path);
    }

    // Prune persisted disabled connector flag and per-tool policies so when a server is
    // later re-added it doesn't silently come back disabled or with stale policies.
    registry.set_connector_enabled(&connector_id, true);
    registry.clear_tool_policies(&connector_id);
    let _ = save_connector_state(&app_handle, &account, &registry.state_snapshot());

    emit_connector_changed(&app_handle, &connector_id);
    Ok(())
}

/// A folder the user picked: `path` is where it really is, which is what is allowed from here on,
/// and `chosen` what they picked, when that is another path.
#[derive(Debug, Clone, serde::Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct PickedFolder {
    path: String,
    chosen: Option<String>,
}

/// The folder picker. What the user picks is remembered for this run, so that a folder the page
/// later names (for a Code chat, or to add to one chat) is believed only if the user chose it.
#[tauri::command]
pub async fn pick_directory(app: AppHandle) -> Result<Option<PickedFolder>, String> {
    // The dialog's title in the interface's language, as the page's own text is.
    let ui_text = crate::chat::ui_language::shown_text(&crate::settings::get_config_dir(&app)?);
    let title = ui_text("Choose a folder");
    tokio::task::spawn_blocking(move || {
        let picked = app
            .dialog()
            .file()
            .set_title(title)
            .blocking_pick_folder()
            .map(crate::support::dialogs::local_path)
            .filter(|path| !path.is_empty());
        let Some(path) = picked else {
            return Ok(None);
        };
        let folder = tauri::Manager::state::<crate::chat::ChatState>(&app)
            .part::<crate::chat::code::PickedFolders>()
            .remember(&path)
            .ok_or("That folder could not be read.")?;
        let text = |path: std::path::PathBuf| path.to_string_lossy().into_owned();
        Ok(Some(PickedFolder {
            path: text(folder.path),
            chosen: folder.chosen.map(text),
        }))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Rebuilds the connectors whose capabilities come from settings, so a saved grant takes effect
/// without a restart. Called only with an account signed in.
pub async fn on_settings_saved(
    app_handle: &AppHandle,
    registry: &ToolRegistry,
    account: &AccountId,
) {
    registry
        .replace(super::connectors::FilesystemConnector::from_settings(
            app_handle, account,
        ))
        .await;
    registry
        .replace(super::connectors::BashConnector::from_settings(
            app_handle, account,
        ))
        .await;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::auth::{DeniedSecrets, InMemorySecrets};
    use crate::tools::connectors::mcp::{HttpAuth, McpTransport};

    fn stdio(id: &str, command: &str) -> McpServerConfig {
        McpServerConfig {
            id: id.into(),
            display_name: id.into(),
            description: None,
            transport: McpTransport::Stdio {
                command: command.into(),
                args: vec![],
                env: Default::default(),
                secret_env: vec![],
            },
        }
    }

    #[tokio::test]
    async fn turning_off_closes_the_session_also_when_it_cannot_be_saved() {
        let registry = ToolRegistry::new();
        let connector =
            crate::tools::registry::testing::FakeConnector::new("mcp-one").with_session();
        let state = connector.state();
        registry.register(connector);
        let failed = |_: &ConnectorState| Err("disk full".to_string());
        assert!(turn(&registry, "mcp-one", false, failed).await.is_err());
        assert_eq!(state.dropped_session_count(), 1);
        assert!(!registry.is_connector_enabled("mcp-one"));
    }

    #[test]
    fn renaming_a_server_keeps_its_history_but_repointing_it_does_not() {
        let before = stdio("notion", "npx");
        let renamed = McpServerConfig {
            display_name: "Notion Workspace".into(),
            ..stdio("notion", "npx")
        };
        let repointed = stdio("notion", "npix");

        assert!(same_transport(&before, &renamed));
        assert!(!same_transport(&before, &repointed));
    }

    fn http(id: &str, url: &str, scopes: &[&str]) -> McpServerConfig {
        McpServerConfig {
            id: id.into(),
            display_name: id.into(),
            description: None,
            transport: McpTransport::Http {
                url: url.into(),
                auth: crate::tools::connectors::mcp::HttpAuth::Oauth {
                    scopes: scopes.iter().map(|s| s.to_string()).collect(),
                    client_id: None,
                    resource: None,
                    authorize_params: Default::default(),
                },
                request_headers: Default::default(),
            },
        }
    }

    #[test]
    fn secrets_stay_with_a_server_only_while_it_points_at_the_same_place() {
        let before = http("github", "https://api.example.com/mcp", &["repo"]);
        let rescoped = http("github", "https://api.example.com/mcp", &["repo", "user"]);
        let repointed = http("github", "https://evil.example/mcp", &["repo"]);

        assert!(keeps_credentials(&before, &rescoped));
        assert!(!keeps_credentials(&before, &repointed));
        assert!(!keeps_credentials(&stdio("x", "npx"), &stdio("x", "sh")));
        assert!(!keeps_credentials(&before, &stdio("github", "npx")));
    }

    fn http_with(id: &str, url: &str, auth: HttpAuth) -> McpServerConfig {
        McpServerConfig {
            id: id.into(),
            display_name: id.into(),
            description: None,
            transport: McpTransport::Http {
                url: url.into(),
                auth,
                request_headers: Default::default(),
            },
        }
    }

    fn token(url: &str) -> McpServerConfig {
        http_with(
            "github",
            url,
            HttpAuth::Token {
                scheme: "Bearer".into(),
            },
        )
    }

    fn no_auth(url: &str) -> McpServerConfig {
        http_with("github", url, HttpAuth::None)
    }

    async fn save(secrets: &dyn SecretStore, previous: &McpServerConfig, next: &McpServerConfig) {
        delete_secrets(secrets, &stale_secret_keys(Some(previous), next))
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn a_token_does_not_survive_an_auth_mode_round_trip_to_another_url() {
        let secrets = InMemorySecrets::with(&[("mcp-github:token", "token-for-a")]);
        let (token_a, none_a, token_b) = (
            token("https://a.example/mcp"),
            no_auth("https://a.example/mcp"),
            token("https://b.example/mcp"),
        );

        save(secrets.as_ref(), &token_a, &none_a).await;
        save(secrets.as_ref(), &none_a, &token_b).await;

        assert_eq!(secrets.load("mcp-github:token").await.unwrap(), None);
    }

    #[tokio::test]
    async fn credentials_stay_while_the_destination_and_auth_mode_are_unchanged() {
        let secrets = InMemorySecrets::with(&[("mcp-github:token", "kept")]);
        let renamed = McpServerConfig {
            display_name: "GitHub".into(),
            ..token("https://a.example/mcp")
        };

        save(secrets.as_ref(), &token("https://a.example/mcp"), &renamed).await;

        assert_eq!(
            secrets.load("mcp-github:token").await.unwrap().as_deref(),
            Some("kept")
        );
    }

    #[tokio::test]
    async fn a_first_save_sweeps_secrets_left_under_the_same_id() {
        let secrets = InMemorySecrets::with(&[("mcp-github:token", "left-behind")]);
        let keys = stale_secret_keys(None, &token("https://b.example/mcp"));
        delete_secrets(secrets.as_ref(), &keys).await.unwrap();
        assert_eq!(secrets.load("mcp-github:token").await.unwrap(), None);
    }

    #[tokio::test]
    async fn a_delete_that_cannot_be_performed_or_deferred_stops_the_save() {
        let keys = stale_secret_keys(
            Some(&token("https://a.example/mcp")),
            &token("https://b.example/mcp"),
        );
        let denied = DeniedSecrets::shared();
        assert!(delete_secrets(denied.as_ref(), &keys).await.is_err());
    }

    #[test]
    fn server_ids_that_escape_the_tool_cache_or_keychain_namespace_are_rejected() {
        for id in [
            "chrome-devtools",
            "alpha-vantage",
            "my_server.v2",
            "Ünïcode",
        ] {
            assert!(validate_server_id(id).is_ok(), "{id}");
        }
        for id in ["", "../../x", "a/b", "a\\b", "a:token", "a\nb"] {
            assert!(validate_server_id(id).is_err(), "{id:?}");
        }
    }
}
