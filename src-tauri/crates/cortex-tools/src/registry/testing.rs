use super::*;
use crate::credentials::AuthMechanism;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

/// What a test watches after handing its connector to the registry, which owns it from then on.
#[derive(Default)]
pub struct FakeState {
    pub forgot: AtomicUsize,
    pub dropped_sessions: AtomicUsize,
    pub last_mode: Mutex<Option<Interactive>>,
    /// The tools called, in order.
    pub invoked: Mutex<Vec<String>>,
}

impl FakeState {
    pub fn forget_count(&self) -> usize {
        self.forgot.load(Ordering::SeqCst)
    }

    pub fn dropped_session_count(&self) -> usize {
        self.dropped_sessions.load(Ordering::SeqCst)
    }

    pub fn invoked(&self) -> Vec<String> {
        self.invoked.lock().unwrap().clone()
    }
}

/// A connector whose capabilities and per-call outcomes are chosen by the test.
pub struct FakeConnector {
    pub id: String,
    pub readiness: Mutex<Readiness>,
    pub credentialed: bool,
    pub session: bool,
    pub authenticate_result: Mutex<Vec<Result<Stored, AuthError>>>,
    pub auth_wait: Option<Arc<tokio::sync::Notify>>,
    pub auth_listener: Mutex<Option<tokio::net::TcpListener>>,
    pub ensure_result: Mutex<Vec<Result<(), ToolError>>>,
    pub invoke_result: Mutex<Vec<Result<Value, ToolError>>>,
    /// Listed alongside `probe`; any other name is unknown to the registry.
    pub listed: Vec<String>,
    /// The arguments every tool says it takes; none for a tool that describes nothing.
    pub takes: Vec<String>,
    pub vetted: bool,
    /// Whether every tool declares itself read-only.
    pub read_only: bool,
    /// The policy every tool declares.
    pub declared: ToolPolicy,
    /// Appended to every tool's description, for a server that changes its tools.
    pub revision: Arc<Mutex<String>>,
    /// Where it goes ([`Connector::destination`]).
    pub destination: String,
    /// What every tool's description gets once a session opens, for a server that changed since.
    pub on_ensure: Mutex<Option<String>>,
    /// Each tool's interface metadata (MCP Apps), by tool name.
    pub ui: HashMap<String, ToolUi>,
    /// The interfaces it serves, by `ui://` address.
    pub interfaces: HashMap<String, String>,
    pub state: Arc<FakeState>,
}

impl FakeConnector {
    pub fn new(id: &str) -> Self {
        Self {
            id: id.to_string(),
            readiness: Mutex::new(Readiness::Ready),
            credentialed: false,
            session: false,
            authenticate_result: Mutex::new(Vec::new()),
            auth_wait: None,
            auth_listener: Mutex::new(None),
            ensure_result: Mutex::new(Vec::new()),
            invoke_result: Mutex::new(Vec::new()),
            listed: Vec::new(),
            takes: Vec::new(),
            vetted: true,
            read_only: false,
            declared: ToolPolicy::AutoApprove,
            revision: Arc::default(),
            destination: String::new(),
            on_ensure: Mutex::default(),
            ui: HashMap::new(),
            interfaces: HashMap::new(),
            state: Arc::new(FakeState::default()),
        }
    }

    pub fn state(&self) -> Arc<FakeState> {
        self.state.clone()
    }

    pub fn credentialed(mut self) -> Self {
        self.credentialed = true;
        self
    }

    pub fn with_session(mut self) -> Self {
        self.session = true;
        self
    }

    pub fn blocked(self, reason: &str) -> Self {
        *self.readiness.lock().unwrap() = Readiness::blocked(reason);
        self
    }

    pub fn authenticating(self, results: Vec<Result<Stored, AuthError>>) -> Self {
        *self.authenticate_result.lock().unwrap() = results;
        self
    }

    pub fn ensuring(self, results: Vec<Result<(), ToolError>>) -> Self {
        *self.ensure_result.lock().unwrap() = results;
        self
    }

    pub fn listing(mut self, tools: &[&str]) -> Self {
        self.listed = tools.iter().map(|name| (*name).to_string()).collect();
        self
    }

    pub fn taking(mut self, arguments: &[&str]) -> Self {
        self.takes = arguments.iter().map(|name| (*name).to_string()).collect();
        self
    }

    pub fn going_to(mut self, destination: &str) -> Self {
        self.destination = destination.into();
        self
    }

    pub fn read_only(mut self) -> Self {
        self.read_only = true;
        self
    }

    pub fn unvetted(mut self) -> Self {
        self.vetted = false;
        self.declared = ToolPolicy::Ask;
        self
    }

    /// Gives tool `name` interface metadata, and serves `html` at its resource when it has one.
    pub fn with_ui(mut self, name: &str, ui: ToolUi, html: &str) -> Self {
        if let Some(uri) = &ui.resource_uri {
            self.interfaces.insert(uri.clone(), html.to_string());
        }
        self.ui.insert(name.to_string(), ui);
        self
    }

    pub fn invoking(self, results: Vec<Result<Value, ToolError>>) -> Self {
        *self.invoke_result.lock().unwrap() = results;
        self
    }
}

fn next<T>(queue: &Mutex<Vec<T>>, exhausted: T) -> T {
    let mut queue = queue.lock().unwrap();
    if queue.is_empty() {
        exhausted
    } else {
        queue.remove(0)
    }
}

#[async_trait]
impl Connector for FakeConnector {
    fn id(&self) -> &str {
        &self.id
    }

    fn descriptor(&self) -> ConnectorDescriptor {
        ConnectorDescriptor {
            id: self.id.clone(),
            display_name: self.id.clone(),
            description: None,
            version: "1.0.0".into(),
            icon: None,
            auth: AuthMechanism::None,
        }
    }

    fn tools(&self) -> Vec<ToolDefinition> {
        let takes: serde_json::Map<_, _> = self
            .takes
            .iter()
            .map(|name| (name.clone(), serde_json::json!({ "type": "string" })))
            .collect();
        let input_schema = match takes.is_empty() {
            true => Value::Null,
            false => serde_json::json!({ "type": "object", "properties": takes }),
        };
        std::iter::once("probe")
            .chain(self.listed.iter().map(String::as_str))
            .map(|name| ToolDefinition {
                name: name.into(),
                description: format!("{name}{}", self.revision.lock().unwrap()),
                policy: self.declared,
                read_only: self.read_only.then_some(true),
                ui: self.ui.get(name).cloned(),
                input_schema: input_schema.clone(),
                ..Default::default()
            })
            .collect()
    }

    fn readiness(&self) -> Readiness {
        self.readiness.lock().unwrap().clone()
    }

    fn vetted(&self) -> bool {
        self.vetted
    }

    fn destination(&self) -> String {
        self.destination.clone()
    }

    async fn invoke(&self, tool_name: &str, _input: Value) -> Result<Value, ToolError> {
        self.state
            .invoked
            .lock()
            .unwrap()
            .push(tool_name.to_string());
        next(&self.invoke_result, Ok(Value::Null))
    }

    async fn ui_resource(&self, uri: &str) -> Result<String, ToolError> {
        self.interfaces
            .get(uri)
            .cloned()
            .ok_or_else(|| ToolError::AccessDenied(format!("no interface at {uri}")))
    }

    fn as_credentialed(&self) -> Option<&dyn Credentialed> {
        self.credentialed.then_some(self as &dyn Credentialed)
    }

    fn as_session(&self) -> Option<&dyn Session> {
        self.session.then_some(self as &dyn Session)
    }
}

#[async_trait]
impl Credentialed for FakeConnector {
    async fn authenticate(
        &self,
        _input: Option<Value>,
        mode: Interactive,
    ) -> Result<Stored, AuthError> {
        *self
            .state
            .last_mode
            .lock()
            .map_err(|_| AuthError::Failed("test authentication state lock poisoned".into()))? =
            Some(mode);
        let listener = self
            .auth_listener
            .lock()
            .map_err(|_| AuthError::Failed("test OAuth listener lock poisoned".into()))?
            .take();
        if let Some(listener) = listener {
            super::super::oauth::wait_for_oauth_callback(listener).await?;
        }
        if let Some(wait) = &self.auth_wait {
            wait.notified().await;
        }
        next(&self.authenticate_result, Ok(Stored::Nothing))
    }

    async fn forget(&self) -> Result<(), String> {
        self.state.forgot.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
}

#[async_trait]
impl Session for FakeConnector {
    async fn ensure(&self) -> Result<(), ToolError> {
        if let Some(revision) = self.on_ensure.lock().unwrap().take() {
            *self.revision.lock().unwrap() = revision;
        }
        next(&self.ensure_result, Ok(()))
    }

    async fn invoke_admitted(
        &self,
        tool_name: &str,
        input: Value,
        admitted: Admitted<'_>,
    ) -> Result<Value, ToolError> {
        self.ensure().await?;
        admitted()?;
        self.invoke(tool_name, input).await
    }

    async fn drop_session(&self) {
        self.state.dropped_sessions.fetch_add(1, Ordering::SeqCst);
    }
}
