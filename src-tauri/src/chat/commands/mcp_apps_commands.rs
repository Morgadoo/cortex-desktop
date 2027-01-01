//! MCP Apps (R6.10): MCP servers' interfaces in the chat, and mini apps' calls to their Ligações.

use super::*;
use crate::chat::canvas::app_connections::{ConnectionAnswer, ConnectionCalls};
use crate::chat::mcp_views::{McpViews, Opened, ViewTool};
use crate::chat::turn::host::TauriHost;
use crate::tools::registry::ToolRegistry;

/// The tools whose results show their server's interface, so the chat recognises their steps.
#[tauri::command]
pub(crate) fn chat_mcp_view_tools(registry: State<'_, ToolRegistry>) -> Vec<ViewTool> {
    crate::chat::mcp_views::view_tools(&registry)
}

/// Opens the interface of a tool of an MCP server, read from that server once a session.
#[tauri::command]
pub(crate) async fn chat_mcp_view_open(
    app: AppHandle,
    connector_id: String,
    tool_name: String,
) -> Result<Opened, String> {
    let views = app.state::<ChatState>().part::<McpViews>();
    let registry = app.state::<ToolRegistry>();
    views
        .open(&registry, &connector_id, &tool_name)
        .await
        .map_err(String::from)
}

/// An interface shown in chat `conversation_id` calls a tool of its own server.
#[tauri::command]
pub(crate) async fn chat_mcp_view_call(
    app: AppHandle,
    token: String,
    conversation_id: String,
    name: String,
    arguments: serde_json::Value,
) -> Result<serde_json::Value, String> {
    let views = app.state::<ChatState>().part::<McpViews>();
    let host = TauriHost::scoped(app.clone(), &conversation_id);
    crate::chat::app_calls::view_call(&host, &views, &token, &conversation_id, &name, arguments)
        .await
        .map_err(String::from)
}

/// A mini app calls a tool of a Ligação it declared, once the person allowed it.
#[tauri::command]
pub(crate) async fn chat_app_connection_call(
    app: AppHandle,
    id: String,
    version: usize,
    connection: Option<String>,
    name: String,
    arguments: serde_json::Value,
) -> Result<ConnectionAnswer, String> {
    let calls = app.state::<ChatState>().part::<ConnectionCalls>();
    let host = TauriHost::scoped(app.clone(), &crate::chat::app_calls::app_scope(&id));
    crate::chat::app_calls::app_call(
        &host,
        &calls,
        (&id, version),
        connection.as_deref(),
        &name,
        arguments,
    )
    .await
    .map_err(String::from)
}
