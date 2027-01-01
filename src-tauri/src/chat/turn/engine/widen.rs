//! A yes to change a folder counts in the same reply: the turn's scope, which otherwise only
//! narrows, takes in what the person just allowed, and the tools for it are offered. So is a tool
//! the assistant wrote, once the person approves it.

use super::steps::TurnSteps;
use super::*;

impl TurnSteps<'_> {
    /// After a step that asked for a folder: goes on with what the grants say now.
    pub(super) fn take_in_grants(&mut self) {
        let grants = granted(&self.config_dir, self.id);
        let before = self.scope.clone();
        crate::chat::scope::allow_changes(&mut self.scope, &grants);
        if self.scope == before {
            return;
        }
        let scope = std::mem::take(&mut self.scope);
        let (host, request) = (self.host, self.request);
        self.scope = saving::saved(host, request, &self.conversation, &self.cancel, scope);
        let mut now = tools::available(host.registry(), request.connectors.as_deref(), &self.scope);
        now.retain(|t| matches!(t.connector_id.as_deref(), Some("filesystem" | "bash")));
        if crate::chat::scope::shell_folder(&self.scope).is_some() {
            now.extend(terminal::definitions(!tools::in_task(&self.scope)));
        }
        self.offer(now);
    }

    /// After a step that had a tool approved: offers what the next message would. Each call of it
    /// is decided as it would be there.
    pub(super) fn take_in_tools(&mut self) {
        let cache = self.host.chat_state().part::<TurnStateCache>();
        let now = cache.at(&self.config_dir).script_tools();
        self.offer(now.to_vec());
    }

    fn offer(&mut self, mut now: Vec<ChatTool>) {
        now.retain(|t| offers(t, self.request, self.agent.as_ref()));
        for tool in now {
            match self.offered.iter_mut().find(|t| t.name == tool.name) {
                Some(offered) => *offered = tool,
                None => self.offered.push(tool),
            }
        }
    }
}

/// Whether the agent, the chat's Tools menu and the run leave `tool` in.
fn offers(tool: &ChatTool, request: &TurnRequest, agent: Option<&agents::Agent>) -> bool {
    let off = |off: &String| agents::covers(off, &tool.name);
    agent.is_none_or(|a| agents::allows(a, &tool.name))
        && !request.tools_off.iter().any(off)
        && (request.only_tools.as_ref()).is_none_or(|only| only.contains(&tool.name))
}
