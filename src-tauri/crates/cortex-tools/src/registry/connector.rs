//! The traits a connector implements, and the shapes the registry and frontend exchange.

use super::super::error::{AuthError, ToolError};
use super::super::exposure::ApprovalReason;
use super::Switch;
#[cfg(doc)]
use super::ToolRegistry;
use crate::credentials::{
    Activity, AuthMechanism, ConnectorStatus, Interactive, Readiness, Stored,
};
use crate::session_scope::SessionScope;
use crate::state::{ConnectorState, ToolPolicy};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The user's answer to an approval request. A timeout or a dismissed card denies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApprovalDecision {
    Deny,
    Once,
    /// Approve, and auto-approve this tool from now on. Untrusted content still makes it ask.
    Always,
}

#[async_trait]
pub trait ApprovalGate: Send + Sync {
    /// Asks the user about a call. `conversation` is the conversation the call belongs to, if
    /// any: the card is drawn there only, and only that conversation's view may answer it.
    async fn request(
        &self,
        connector_id: &str,
        tool_name: &str,
        input: &Value,
        reason: Option<&ApprovalReason>,
        conversation: Option<&str>,
        confidential: bool,
    ) -> ApprovalDecision;
}

/// Where the registry persists state, and who it tells when a connector's health moves.
pub trait RegistryHost: Send + Sync {
    fn persist(&self, state: &ConnectorState);

    /// Announces that one connector's reported state changed.
    ///
    /// Called on a transition only, not once per successful call.
    fn notify_changed(&self, connector_id: &str);
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ToolDefinition {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub description: String,
    pub input_schema: Value,
    /// Only explicit true permits this tool in a read-only scheduled run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read_only: Option<bool>,
    /// The tool reaches beyond the service it belongs to (MCP `openWorldHint`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open_world: Option<bool>,
    #[serde(default)]
    pub policy: ToolPolicy,
    /// The tool's interface and who may call it (MCP Apps' `_meta.ui`); none for most tools.
    /// Not part of [`fingerprint`](Self::fingerprint): an approval is about what the tool does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ui: Option<ToolUi>,
}

/// What an MCP Apps server says about a tool's interface (`_meta.ui`): the `ui://` resource
/// shown with its result, and who may call it. The extension's default is both the model and
/// the server's own interface.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolUi {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resource_uri: Option<String>,
    /// Offered to the model (`visibility` has `model`).
    pub model: bool,
    /// Callable by the server's interface or a mini app (`visibility` has `app`).
    pub app: bool,
}

impl ToolDefinition {
    /// Whether the model is offered this tool: every tool, unless its server keeps it for its
    /// own interface (`visibility: ["app"]`).
    pub fn offered_to_model(&self) -> bool {
        self.ui.as_ref().is_none_or(|ui| ui.model)
    }

    /// Whether an interface may call this tool: every tool, unless its server keeps it for the
    /// model (`visibility: ["model"]`).
    pub fn callable_by_app(&self) -> bool {
        self.ui.as_ref().is_none_or(|ui| ui.app)
    }

    /// The `ui://` resource shown with this tool's result, if it has one.
    pub fn ui_resource(&self) -> Option<&str> {
        self.ui.as_ref().and_then(|ui| ui.resource_uri.as_deref())
    }
}

impl ToolDefinition {
    /// Hash of what the model and the gate are told about the tool, the policy aside.
    pub fn fingerprint(&self) -> String {
        use sha2::{Digest, Sha256};
        fn sorted(value: &Value) -> Value {
            match value {
                Value::Object(map) => {
                    let mut entries: Vec<_> = map.iter().collect();
                    entries.sort_by_key(|(key, _)| *key);
                    Value::Object(
                        entries
                            .into_iter()
                            .map(|(key, item)| (key.clone(), sorted(item)))
                            .collect(),
                    )
                }
                Value::Array(items) => Value::Array(items.iter().map(sorted).collect()),
                other => other.clone(),
            }
        }
        let described = serde_json::json!([
            self.title,
            self.description,
            sorted(&self.input_schema),
            self.read_only,
            self.open_world,
        ]);
        format!("{:x}", Sha256::digest(described.to_string().as_bytes()))
    }
}

/// Which optional capabilities a connector has, fixed at construction.
///
/// Carried in the manifest so the frontend can gate its buttons on them.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Capabilities {
    pub credentials: bool,
    pub session: bool,
}

impl Capabilities {
    pub fn has_remote(&self) -> bool {
        self.credentials || self.session
    }
}

/// The unchanging half of a connector's identity.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectorDescriptor {
    pub id: String,
    pub display_name: String,
    /// Optional public capability summary, available before tool discovery.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub version: String,
    pub icon: Option<String>,
    pub auth: AuthMechanism,
}

/// A connector as the frontend sees it.
///
/// A display snapshot, assembled only by [`ToolRegistry::manifest_of`]. Nothing dispatches or
/// gates on it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectorManifest {
    pub id: String,
    pub display_name: String,
    /// Optional public capability summary, available before tool discovery.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub version: String,
    pub icon: Option<String>,
    pub auth: AuthMechanism,
    pub capabilities: Capabilities,
    pub tools: Vec<ToolDefinition>,
    /// Tools the user lets run even after the conversation has read untrusted content.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub always_allowed: Vec<String>,
    pub enabled: bool,
    pub readiness: Readiness,
    /// Absent for a connector with no remote.
    pub activity: Option<Activity>,
    pub status: ConnectorStatus,
}

#[async_trait]
pub trait Connector: Send + Sync {
    fn id(&self) -> &str;
    fn descriptor(&self) -> ConnectorDescriptor;
    fn tools(&self) -> Vec<ToolDefinition>;

    /// Whether a call is worth attempting.
    ///
    /// Answered for every connector on every settings render, so it must not touch the network.
    fn readiness(&self) -> Readiness;

    /// Whether the app vouches for what this connector says about its tools: their read-only and
    /// open-world hints and their descriptions. An MCP server added by hand could say anything.
    fn vetted(&self) -> bool {
        true
    }

    /// What the person approved to be reached, hashed: a server's address, or its program with its
    /// arguments and environment. Empty for what is built into the app.
    fn destination(&self) -> String {
        String::new()
    }

    async fn invoke(&self, tool_name: &str, input: Value) -> Result<Value, ToolError>;

    /// [`invoke`](Self::invoke) on behalf of one session. Only connectors that reach the
    /// session's folders (files, shell) override it; the default ignores the scope, so a
    /// connector that forgets to override it sees only the folders open to every chat and fails
    /// closed for a session's own.
    async fn invoke_in(
        &self,
        tool_name: &str,
        input: Value,
        _scope: &SessionScope,
    ) -> Result<Value, ToolError> {
        self.invoke(tool_name, input).await
    }

    /// [`invoke_read_only`](Self::invoke_read_only) on behalf of one session; see
    /// [`invoke_in`](Self::invoke_in).
    async fn invoke_read_only_in(
        &self,
        tool_name: &str,
        input: Value,
        _scope: &SessionScope,
    ) -> Result<Value, ToolError> {
        self.invoke_read_only(tool_name, input).await
    }

    /// [`readiness`](Self::readiness) for one session: a session's own folder can make the file
    /// and shell connectors ready when no folder is open to every chat.
    fn readiness_in(&self, _scope: &SessionScope) -> Readiness {
        self.readiness()
    }

    /// [`tools`](Self::tools) for one session: the folders named in their descriptions, and
    /// the write tools where the session may write.
    fn tools_in(&self, _scope: &SessionScope) -> Vec<ToolDefinition> {
        self.tools()
    }

    /// Whether the connector is on for one session even while the user switched it off: the
    /// Shell's `run` in a code task, which runs in the task's sandbox and not on this computer
    /// (change `sandboxed-background`, D4). Off by default: the switch decides.
    fn on_in(&self, _scope: &SessionScope) -> bool {
        false
    }

    fn check_read_only(&self, tool_name: &str) -> Result<(), ToolError> {
        if self
            .tools()
            .iter()
            .any(|tool| tool.name == tool_name && tool.read_only == Some(true))
        {
            Ok(())
        } else {
            Err(ToolError::AccessDenied(
                "Tool is not permitted by this scheduled task's read-only access".into(),
            ))
        }
    }

    /// Session-backed connectors must check again after refreshing their tool catalog.
    async fn invoke_read_only(&self, tool_name: &str, input: Value) -> Result<Value, ToolError> {
        self.check_read_only(tool_name)?;
        self.invoke(tool_name, input).await
    }

    /// The connector's own [`Switch`], when it asks one: its registry gives it the person's.
    fn switch(&self) -> Option<&Switch> {
        None
    }

    fn as_credentialed(&self) -> Option<&dyn Credentialed> {
        None
    }

    fn as_session(&self) -> Option<&dyn Session> {
        None
    }

    /// The documents the connector offers (MCP resources), each `{uri, name, mimeType,
    /// description}`, for indexing into a library. None by default.
    async fn resources(&self) -> Result<Vec<Value>, ToolError> {
        Ok(Vec::new())
    }

    /// The text of one of `resources`.
    async fn read_resource(&self, uri: &str) -> Result<String, ToolError> {
        Err(ToolError::ExecutionFailed(format!(
            "{} offers no documents ({uri})",
            self.id()
        )))
    }

    /// The HTML of an interface one of this connector's own tools names (MCP Apps' `ui://`
    /// resource). Only MCP servers have interfaces.
    async fn ui_resource(&self, uri: &str) -> Result<String, ToolError> {
        Err(ToolError::ExecutionFailed(format!(
            "{} has no interface at {uri}",
            self.id()
        )))
    }
}

/// A connector holding durable authorisation that only a person can establish.
#[async_trait]
pub trait Credentialed: Send + Sync {
    /// Leaves the connector holding credentials it believes are usable.
    ///
    /// With input, adopts what the user supplied. Without input and with credentials already
    /// stored, confirms them and never prompts. Without input and with none stored, acquires
    /// them, which requires [`Interactive::Yes`].
    ///
    /// Reports whether it wrote a credential that has not yet been proven.
    async fn authenticate(
        &self,
        input: Option<Value>,
        mode: Interactive,
    ) -> Result<Stored, AuthError>;

    /// Erases the stored credentials
    async fn forget(&self) -> Result<(), String>;
}

/// Looks at a connector's tools just before a call is sent.
pub type Admitted<'a> = &'a (dyn Fn() -> Result<(), ToolError> + Sync);

/// A connector holding a live channel that dies without warning and is rebuilt in code.
#[async_trait]
pub trait Session: Send + Sync {
    /// Establishes a session if none is live.
    ///
    /// After `Ok(())` a session exists. Idempotent and single-flight.
    async fn ensure(&self) -> Result<(), ToolError>;

    /// Calls a tool, once `admitted` finds the tools that the session lists as they were let
    /// through. The session stays the same from that look until the call was sent.
    async fn invoke_admitted(
        &self,
        tool_name: &str,
        input: Value,
        admitted: Admitted<'_>,
    ) -> Result<Value, ToolError>;

    /// Closes the transport and keeps the credentials.
    ///
    /// The next `ensure` rebuilds.
    async fn drop_session(&self);
}
