pub mod bash;
pub mod browser;
pub(crate) mod containers;
pub mod email;
pub mod filesystem;
pub mod mcp;

pub use bash::BashConnector;
pub use email::EmailConnector;
pub(crate) use filesystem::sanitize_user_path;
pub use filesystem::FilesystemConnector;
pub use mcp::{
    build_mcp_connectors, load_mcp_servers, save_mcp_servers, McpConnector, McpServerConfig,
};

/// The names of the credentials that an account's saved connectors can have in the keychain. A
/// configuration that cannot be read gives none of its servers.
pub(crate) fn credential_names(
    app_handle: &tauri::AppHandle,
    account: &crate::account::AccountId,
) -> Vec<String> {
    let servers = load_mcp_servers(app_handle, account).unwrap_or_else(|e| {
        log::warn!("the credentials of MCP servers are not known: {e}");
        Vec::new()
    });
    let mut names = vec![email::SECRET_NAME.to_string()];
    for server in &servers {
        names.extend(mcp::secret_keys_for_id(&server.id, &[server]));
    }
    names
}

/// Whether `name` is one that connectors keep a credential under.
#[cfg(any(not(windows), test))]
pub(super) fn is_credential(name: &str) -> bool {
    name == email::SECRET_NAME || mcp::is_credential(name)
}
