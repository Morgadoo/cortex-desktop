// The tool contract lives in the cortex-tools crate, re-exported here where the app's code
// expects it; the concrete connectors, the keychain and the window side stay in this module.
pub use cortex_tools::{allowed_folder, command_path, error, oauth, registry, session_scope};
pub mod icons;
use cortex_tools::{child_process, exposure, hidden_text};

pub mod approvals;
pub mod auth;
pub mod commands;
pub mod connector_state;
pub mod connectors;
mod keychain;

use crate::account::{AccountId, ActiveAccount};
use connector_state::{save_connector_state, ConnectorState};
use connectors::{build_mcp_connectors, BashConnector, EmailConnector, FilesystemConnector};
use error::{AuthError, ConnectError};
use log::{error, info, warn};
use registry::{Connector, RegistryHost, ToolRegistry};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

const CONNECTORS_CHANGED_DEBOUNCE: Duration = Duration::from_millis(300);

/// The latest `connectors:changed` announcement asked for, so a burst of changes sends one.
#[derive(Default)]
pub struct ConnectorsChanged(Arc<AtomicU64>);

/// The sole place connectors are registered.
///
/// Connectors leave the registry before their sessions close, so nothing dispatches to the
/// outgoing account mid-shutdown. Pending approvals are denied before the incoming account's
/// connectors are registered, so an approval granted under one account cannot resolve a call
/// under another.
///
/// With no account, the filesystem and bash connectors are left unregistered as well,
/// despite storing no credentials. Their capability grants are per-account.
pub async fn swap_account(app_handle: &AppHandle, account: Option<AccountId>) {
    app_handle
        .state::<ToolRegistry>()
        .result_store
        .activate(account.is_some());
    let outgoing = {
        let registry = app_handle.state::<ToolRegistry>();
        let outgoing = registry.take_connectors();
        if let Some(approvals) = app_handle.try_state::<approvals::PendingApprovals>() {
            approvals.cancel_all();
        }
        registry.reset_exposure();
        registry.set_state(connector_state::ConnectorState::default());
        outgoing
    };

    for connector in outgoing {
        if let Some(session) = connector.as_session() {
            session.drop_session().await;
        }
    }

    match account {
        Some(account) => {
            let email = EmailConnector::from_account(app_handle.clone(), account.clone()).await;
            let mcp = build_mcp_connectors(app_handle, &account)
                .await
                .map_err(|e| error!("failed to build MCP connectors: {e}"))
                .unwrap_or_default();
            {
                let registry = app_handle.state::<ToolRegistry>();
                // Before a tool uses a folder, and only once for each.
                if let Err(e) = crate::settings::settle_folders(app_handle, &account) {
                    error!("could not keep the places of the allowed folders: {e}");
                }
                registry.register(FilesystemConnector::from_settings(app_handle, &account));
                registry.register(BashConnector::from_settings(app_handle, &account));
                registry.register(email);
                registry.register(connectors::browser::BrowserConnector::new());
                match connector_state::load_connector_state(app_handle, &account) {
                    Ok(state) => registry.set_state(state),
                    Err(e) => {
                        error!("failed to load connector state: {e}");
                        let built_in = registry.connectors();
                        let ids = (built_in.iter().map(|c| c.id()))
                            .chain(mcp.iter().map(|c| c.id()))
                            .map(str::to_string);
                        registry.set_state(ConnectorState::unreadable(ids));
                    }
                }
                for connector in mcp {
                    registry.register(connector);
                }
            }
            info!("connectors now serving account {}", account.as_str());
            warm_up_all(app_handle);
        }
        None => info!("no account signed in; no connectors registered"),
    }

    emit_connectors_changed(app_handle);
}

/// Attempts every connector that has a remote, each on its own task, so an unreachable server
/// delays neither the others nor the swap that started them.
///
/// Nothing depends on this succeeding: a cold connector establishes itself on its first tool
/// call. It exists to have the session already open, and to record a failure before the user
/// reads the connector list rather than by their first tool call failing.
fn warm_up_all(app_handle: &AppHandle) {
    let storage_available = app_handle
        .try_state::<auth::SecureStorageStatus>()
        .map(|status| status.available)
        .unwrap_or(false);

    let registry = app_handle.state::<ToolRegistry>();
    for connector in registry.connectors() {
        // One the person turned off, or never turned on, runs and connects nothing.
        if !registry.is_connector_enabled(connector.id()) {
            continue;
        }
        // Without secure storage a credentialed connector cannot read what it needs, but a stdio
        // MCP server that declares no secrets has nothing to read and would otherwise be left
        // looking broken.
        if !storage_available && connector.as_credentialed().is_some() {
            warn!(
                "secure storage is unavailable; not connecting {}",
                connector.id()
            );
            continue;
        }
        warm_up(app_handle, connector.id());
    }
}

/// Ends the sessions of the servers on another machine, once Privado is on. The gate already
/// refuses what they would send (`connectors/mcp/gated.rs`); this closes what they left open.
pub async fn close_remote_sessions(connectors: Vec<Arc<registry::ConnectorHandle>>) {
    let away = connectors.iter().filter_map(|connector| {
        let auth::AuthMechanism::McpServer {
            transport: auth::McpTransportInfo::Http { url },
        } = connector.descriptor().auth
        else {
            return None;
        };
        (!crate::chat::egress::on_this_computer(&url))
            .then(|| connector.as_session())
            .flatten()
    });
    // Each waits for the call under way on it, not for another server's.
    futures::future::join_all(away.map(|session| session.drop_session())).await;
}

/// Attempts one connector on a task of its own.
fn warm_up(app_handle: &AppHandle, connector_id: &str) {
    let handle = app_handle.clone();
    let connector_id = connector_id.to_string();
    tauri::async_runtime::spawn(async move {
        let registry = handle.state::<ToolRegistry>();
        match registry
            .connect(&connector_id, None, auth::Interactive::No)
            .await
        {
            Ok(()) => emit_connector_changed(&handle, &connector_id),
            // A connector the user has not set up, and one with nothing to connect, are both
            // ordinary outcomes of sweeping every connector at startup.
            Err(ConnectError::NothingToConnect(_))
            | Err(ConnectError::Auth(AuthError::RequiresSetup)) => {}
            Err(e) => warn!("warm-up failed for {connector_id}: {}", e.kind()),
        }
    });
}

/// Persists connector health to whichever account is signed in when the write happens, and
/// announces the change to the windows showing it.
///
/// Resolved per write rather than captured, so a record landing after an account switch is
/// dropped instead of being written into the incoming account's file.
pub struct AccountStateFile {
    app_handle: AppHandle,
}

impl AccountStateFile {
    pub fn new(app_handle: AppHandle) -> Self {
        Self { app_handle }
    }
}

impl RegistryHost for AccountStateFile {
    fn persist(&self, state: &ConnectorState) {
        let Some(account) = self.app_handle.state::<ActiveAccount>().get() else {
            return;
        };
        if let Err(e) = save_connector_state(&self.app_handle, &account, state) {
            error!("failed to persist connector state: {e}");
        }
    }

    fn notify_changed(&self, connector_id: &str) {
        emit_connector_changed(&self.app_handle, connector_id);
    }
}

/// Announces that one connector's state moved, undebounced, so the caller that awaited the
/// change sees it immediately. Distinct from the debounced [`emit_connectors_changed`], which
/// says the set of connectors or their shared state moved.
pub fn emit_connector_changed(app_handle: &AppHandle, connector_id: &str) {
    let _ = app_handle.emit("connector:changed", connector_id.to_string());
}

pub fn emit_connectors_changed(app_handle: &AppHandle) {
    let Some(latest) = app_handle.try_state::<ConnectorsChanged>() else {
        return;
    };
    let latest = latest.0.clone();
    let token = latest.fetch_add(1, Ordering::SeqCst) + 1;
    let app_handle = app_handle.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(CONNECTORS_CHANGED_DEBOUNCE).await;
        if latest.load(Ordering::SeqCst) == token {
            let _ = app_handle.emit("connectors:changed", ());
        }
    });
}

#[cfg(test)]
mod registry_tests;
