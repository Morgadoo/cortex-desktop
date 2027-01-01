//! The `connections` capability of mini apps (R6.10; report 09 §11.2): an app that declared
//! `connection:<server>` calls that MCP server's tools through the host bridge
//! (`canvas/app-bridge.ts`, JSON-RPC `tools/call`).
//!
//! - Undeclared: refused without asking. Declared but not granted for the version that runs: the
//!   bridge asks the person, then [`grant`] records it from that version on, per Ligação
//!   (`app_permission.rs`).
//! - A grant is for the server and its tools as they were then (`Pins`): another address, or a tool
//!   that changed or is new, asks again.
//! - Only MCP servers (`mcp-<server>`) for now; the tool must exist there and be callable by an
//!   interface (MCP Apps' `visibility`).
//! - The arguments are a JSON object of at most [`MAX_ARGUMENTS`] bytes; at most
//!   [`PER_MINUTE`] calls a minute and [`PER_HOUR`] an hour per app.
//! - This module decides whether the call may be made; `turn/app_calls.rs` makes it, through the
//!   model's gate. A confidential or restricted app's calls all ask the person there.

use std::collections::{HashMap, VecDeque};
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use cortex_artifacts::{ArtifactType, Capability, Envelope, Uuid7};
use cortex_store::artifacts::ArtifactStore;
use cortex_store::settings_file::SettingsFile;
use serde::Serialize;
use serde_json::Value;

use super::app_permission;
use crate::chat::error::ChatError;
use crate::tools::registry::{ToolDefinition, ToolRegistry};

/// Calls an app may make in a minute.
pub(crate) const PER_MINUTE: usize = 30;
/// Calls an app may make in an hour.
pub(crate) const PER_HOUR: usize = 300;
/// Bytes of JSON an app may send as one call's arguments.
pub(crate) const MAX_ARGUMENTS: usize = 16 * 1024;
/// Bytes of JSON one call may return to the app.
pub(crate) const MAX_RESULT: usize = 256 * 1024;

/// Said when the app never declared the Ligação it calls.
pub(crate) const UNDECLARED: &str = "This app did not ask to use that connection.";

/// The connector of MCP server `server`.
pub(crate) fn connector_of(server: &str) -> String {
    format!("mcp-{server}")
}

/// What a call needs next.
#[derive(Debug)]
pub(crate) enum Prepared {
    /// The person has not allowed this Ligação for this version of the app; the bridge asks.
    NeedsApproval { title: String, server: String },
    /// May be made, through the gate.
    Call {
        connector_id: String,
        tool: ToolDefinition,
        /// What the person allowed it as; the call is for that and no other.
        pin: String,
        /// A confidential or restricted app: every call asks.
        always_ask: bool,
    },
}

/// What the window gets back.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub(crate) enum ConnectionAnswer {
    /// The tool's result (an MCP `CallToolResult`).
    Answered { result: Value },
    /// The bridge asks the person whether the app may use `server` (its name in `label`).
    NeedsApproval {
        title: String,
        server: String,
        label: String,
    },
}

/// Each app's calls in the last hour, kept while the app runs.
#[derive(Default)]
pub(crate) struct ConnectionCalls(Mutex<HashMap<String, VecDeque<Instant>>>);

impl ConnectionCalls {
    /// Counts one call of app `id`, or says why not.
    fn take(&self, id: &str) -> Result<(), ChatError> {
        let mut calls = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let times = calls.entry(id.to_string()).or_default();
        let now = Instant::now();
        let within = |t: &Instant, secs: u64| now.duration_since(*t) <= Duration::from_secs(secs);
        while times.front().is_some_and(|t| !within(t, 3600)) {
            times.pop_front();
        }
        if times.len() >= PER_HOUR {
            return Err(ChatError::Invalid(format!(
                "This app called its connections {PER_HOUR} times in the last hour; try again later."
            )));
        }
        if times.iter().filter(|t| within(t, 60)).count() >= PER_MINUTE {
            return Err(ChatError::Invalid(format!(
                "This app called its connections {PER_MINUTE} times in the last minute; wait a moment."
            )));
        }
        times.push_back(now);
        Ok(())
    }
}

fn app(store: &ArtifactStore, id: &str) -> Result<Envelope, ChatError> {
    let uuid: Uuid7 = id
        .parse()
        .map_err(|_| ChatError::Invalid("There is no such app.".into()))?;
    let envelope = store.load(&uuid)?;
    if envelope.artifact_type != ArtifactType::App {
        return Err(ChatError::Invalid("That artifact is not an app.".into()));
    }
    Ok(envelope)
}

/// The MCP servers app `envelope` declared, in order.
pub(crate) fn declared(envelope: &Envelope) -> Vec<String> {
    envelope
        .capabilities
        .iter()
        .flat_map(|c| c.requested.iter())
        .filter_map(|c| match c {
            Capability::Connection(server) => Some(server.clone()),
            _ => None,
        })
        .collect()
}

/// The server a call names: `connection`, or the only one the app declared.
fn server_of(envelope: &Envelope, connection: Option<&str>) -> Result<String, ChatError> {
    let declared = declared(envelope);
    let server = match connection.map(str::trim).filter(|c| !c.is_empty()) {
        Some(named) => named
            .strip_prefix("connection:")
            .unwrap_or(named)
            .to_string(),
        None if declared.len() == 1 => declared[0].clone(),
        None if declared.is_empty() => return Err(ChatError::Invalid(UNDECLARED.into())),
        None => {
            return Err(ChatError::Invalid(
                "This app uses several connections; say which one with `connection`.".into(),
            ))
        }
    };
    if !declared.contains(&server) {
        return Err(ChatError::Invalid(UNDECLARED.into()));
    }
    Ok(server)
}

/// What each app was allowed: by app and server, each tool's pin
/// ([`ToolRegistry::pin`]) when the person said yes. Beside the envelope, whose shape other
/// versions of Cortex read too.
type Pins = HashMap<String, HashMap<String, HashMap<String, String>>>;

const PINS: SettingsFile<Pins> = SettingsFile::sealed("chat/app-connections.json");

/// The person allowed app `id` to use MCP server `server` while its version `version` ran.
pub(in crate::chat) fn grant(
    config_dir: &Path,
    registry: &ToolRegistry,
    (id, version): (&str, usize),
    server: &str,
) -> Result<(), ChatError> {
    let store = ArtifactStore::local(config_dir);
    let envelope = app(&store, id)?;
    let server = server.strip_prefix("connection:").unwrap_or(server);
    if !declared(&envelope).iter().any(|s| s == server) {
        return Err(ChatError::Invalid(UNDECLARED.into()));
    }
    let version = app_permission::running(&envelope, version)?;
    let connector = connector_of(server);
    let tools = registry.get_manifest(&connector).map(|m| m.tools);
    let pinned = tools.into_iter().flatten().filter_map(|tool| {
        let pin = registry.pin(&connector, &tool.name)?;
        Some((tool.name, pin))
    });
    let _one_writer = cortex_store::file_lock::hold(&PINS.path(config_dir));
    let mut pins = PINS.try_load(config_dir)?;
    let of_app = pins.entry(id.to_string()).or_default();
    of_app.insert(server.to_string(), pinned.collect());
    PINS.save(config_dir, &pins)?;
    let connection = Capability::Connection(server.to_string());
    store.grant_capability(&envelope.id, connection, &version)?;
    Ok(())
}

/// Checks the call of `name` that version `version` of app `id` makes on its Ligação (see the module's comment). Counts the call
/// only when it may be made.
pub(in crate::chat) fn prepare(
    config_dir: &Path,
    registry: &ToolRegistry,
    calls: &ConnectionCalls,
    (id, version): (&str, usize),
    connection: Option<&str>,
    name: &str,
    arguments: &Value,
) -> Result<Prepared, ChatError> {
    let envelope = app(&ArtifactStore::local(config_dir), id)?;
    let server = server_of(&envelope, connection)?;
    let version = app_permission::running(&envelope, version)?;
    if !app_permission::covers(&envelope, &Capability::Connection(server.clone()), &version) {
        return Ok(Prepared::NeedsApproval {
            title: envelope.title,
            server,
        });
    }
    let connector_id = connector_of(&server);
    let tool = registry.tool(&connector_id, name).ok_or_else(|| {
        ChatError::Invalid(format!("The connection “{server}” has no tool `{name}`."))
    })?;
    let allowed = PINS.load(config_dir);
    let allowed = allowed
        .get(id)
        .and_then(|servers| servers.get(&server)?.get(name));
    let now = registry.pin(&connector_id, name);
    let Some(pin) = now.filter(|now| allowed == Some(now)) else {
        return Ok(Prepared::NeedsApproval {
            title: envelope.title,
            server,
        });
    };
    if !tool.callable_by_app() {
        return Err(ChatError::Invalid(format!(
            "`{name}` is for the assistant only; an app cannot call it."
        )));
    }
    if !arguments.is_object() {
        return Err(ChatError::Invalid(
            "Send the tool's arguments as an object.".into(),
        ));
    }
    if arguments.to_string().len() > MAX_ARGUMENTS {
        return Err(ChatError::Invalid(
            "These arguments are too long for a call from an app (16 KB at most).".into(),
        ));
    }
    calls.take(id)?;
    Ok(Prepared::Call {
        connector_id,
        tool,
        pin,
        always_ask: envelope.classification.stays_here(),
    })
}

/// A tool's text answer as the app gets it: the `CallToolResult` the server sent, or one text
/// block for anything else. An answer longer than [`MAX_RESULT`] is refused, not cut, so an app
/// never parses half a JSON document.
pub(crate) fn result_of(text: &str, is_error: bool) -> Result<Value, ChatError> {
    if text.len() > MAX_RESULT {
        return Err(ChatError::Invalid(
            "The tool's answer is too long for an app (256 KB at most).".into(),
        ));
    }
    match serde_json::from_str::<Value>(text) {
        Ok(value) if value.get("content").is_some_and(Value::is_array) => Ok(value),
        _ => Ok(serde_json::json!({
            "content": [{"type": "text", "text": text}],
            "isError": is_error,
        })),
    }
}

#[cfg(test)]
mod tests;
