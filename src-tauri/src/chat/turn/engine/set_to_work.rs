//! The host of a turn that another agent's message started (`message_agent`).

use std::path::Path;
use std::sync::{Arc, Mutex};

use rig_core::operation::Completion;
use rig_core::DynModel;
use serde_json::Value;

use crate::chat::approval::Why;
use crate::chat::engine::{ChatEvent, WebhookTurn};
use crate::chat::error::ChatError;
use crate::chat::host::Host;
use crate::chat::scheduled_runs::StepLeftOut;
use crate::chat::tools::ChatTool;
use crate::tools::registry::ApprovalDecision;

/// The sending turn's host, for the turn of the agent it set to work. Cards stay in the chat where
/// the person is and name the agent that acts, and in a routine this turn waits, refuses and
/// reports as part of the run.
pub(super) struct SetToWork {
    parent: Arc<dyn Host>,
    /// The chat whose agent wrote.
    from: String,
    agent: Mutex<Option<String>>,
}

impl SetToWork {
    pub(super) fn by(parent: Arc<dyn Host>, from: &str) -> Arc<dyn Host> {
        Arc::new(Self {
            parent,
            from: from.into(),
            agent: Mutex::default(),
        })
    }
}

#[async_trait::async_trait]
impl Host for SetToWork {
    fn act_as(&self, agent: Option<&str>) {
        *self.agent.lock().unwrap_or_else(|p| p.into_inner()) = agent.map(str::to_string);
    }

    async fn approve(&self, tool: &ChatTool, input: &Value, why: &Why) -> ApprovalDecision {
        let agent = self.agent.lock().unwrap_or_else(|p| p.into_inner()).clone();
        self.parent.approve(tool, input, &why.asked_by(agent)).await
    }

    fn run_chat(&self, _chat: &str) -> String {
        self.parent.run_chat(&self.from)
    }

    fn waits_for_approval(&self, _chat: &str) -> bool {
        self.parent.waits_for_approval(&self.from)
    }

    fn leaves_out(&self, _chat: &str, step: StepLeftOut) {
        self.parent.leaves_out(&self.from, step);
    }

    fn config_dir(&self) -> Result<std::path::PathBuf, ChatError> {
        self.parent.config_dir()
    }

    fn emit(&self, event: ChatEvent) {
        self.parent.emit(event);
    }

    fn chat_state(&self) -> &crate::chat::ChatState {
        self.parent.chat_state()
    }

    fn registry(&self) -> &crate::tools::registry::ToolRegistry {
        self.parent.registry()
    }

    async fn connect_model(&self, reference: &str) -> Result<DynModel<Completion>, ChatError> {
        self.parent.connect_model(reference).await
    }

    fn can_answer(&self) -> bool {
        self.parent.can_answer()
    }

    fn waiting(&self, why: Option<crate::chat::code::Waiting>) {
        self.parent.waiting(why);
    }

    fn notify(&self, title: &str, body: &str) {
        self.parent.notify(title, body);
    }

    fn app(&self) -> Option<&tauri::AppHandle> {
        self.parent.app()
    }

    fn tries_apps(&self) -> bool {
        self.parent.tries_apps()
    }

    async fn try_app(
        &self,
        call: (&str, &str),
        config_dir: &Path,
        id: &str,
        steps: &[Value],
    ) -> Option<crate::chat::canvas::trial::Look> {
        self.parent.try_app(call, config_dir, id, steps).await
    }

    fn webhook_turn(&self) -> Option<&Arc<WebhookTurn>> {
        self.parent.webhook_turn()
    }

    fn terminals(&self) -> Arc<crate::chat::terminal::Terminals> {
        self.parent.terminals()
    }

    fn waits(&self, conversation: &str) -> (Arc<crate::chat::engine::Waits>, String) {
        self.parent.waits(conversation)
    }

    fn code_folders(&self) -> Vec<crate::tools::allowed_folder::AllowedFolder> {
        self.parent.code_folders()
    }
}
