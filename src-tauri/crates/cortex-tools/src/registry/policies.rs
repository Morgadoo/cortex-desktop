//! Which connectors are on, and each tool's policy: ask, allow or always allow.

use super::*;

/// Whether the tools are an MCP server's, which can change them, or be another server, under the
/// person's feet.
fn is_mcp(connector_id: &str) -> bool {
    connector_id.starts_with("mcp-")
}

impl ToolRegistry {
    pub fn set_connector_enabled(&self, connector_id: &str, enabled: bool) {
        let mut state = self.state.write().expect("state lock poisoned");
        if enabled {
            state.disabled_connectors.remove(connector_id);
        } else {
            state.disabled_connectors.insert(connector_id.to_string());
        }
    }

    pub fn is_connector_enabled(&self, connector_id: &str) -> bool {
        !self
            .state
            .read()
            .expect("state lock poisoned")
            .disabled_connectors
            .contains(connector_id)
    }

    /// Stores every choice explicitly, AutoApprove included: an absent entry means the tool's
    /// declared default, which may be Ask.
    pub fn set_tool_policy(&self, connector_id: &str, tool_name: &str, policy: ToolPolicy) {
        self.keep_policy(
            connector_id,
            tool_name,
            policy,
            self.pin(connector_id, tool_name),
        );
    }

    /// [`set_tool_policy`](Self::set_tool_policy) for the tool that `pin` is of.
    pub(super) fn keep_policy(
        &self,
        connector_id: &str,
        tool_name: &str,
        policy: ToolPolicy,
        pin: Option<String>,
    ) {
        let pin = pin.filter(|_| policy == ToolPolicy::AutoApprove);
        let unlisted = is_mcp(connector_id) && pin.is_none();
        let policy = match policy {
            ToolPolicy::AutoApprove if unlisted => ToolPolicy::Ask,
            chosen => chosen,
        };
        let mut state = self.state.write().expect("state lock poisoned");
        state
            .tool_policies
            .entry(connector_id.to_string())
            .or_default()
            .insert(tool_name.to_string(), policy);
        let pins = state
            .approved_tools
            .entry(connector_id.to_string())
            .or_default();
        match pin {
            Some(fingerprint) => pins.insert(tool_name.to_string(), fingerprint),
            None => pins.remove(tool_name),
        };
        if let Some(tools) = state.always_allowed.get_mut(connector_id) {
            tools.remove(tool_name);
        }
    }

    /// Auto-approves the tool and lets it run even after the conversation has read untrusted
    /// content. Choosing any policy afterwards withdraws this.
    pub fn always_allow(&self, connector_id: &str, tool_name: &str) {
        self.set_tool_policy(connector_id, tool_name, ToolPolicy::AutoApprove);
        let pin = self.pin(connector_id, tool_name).unwrap_or_default();
        self.state
            .write()
            .expect("state lock poisoned")
            .always_allowed
            .entry(connector_id.to_string())
            .or_default()
            .insert(tool_name.to_string(), pin);
    }

    /// Whether [`always_allow`](Self::always_allow) holds: chosen, and the tool unchanged since.
    pub fn is_always_allowed(&self, connector_id: &str, tool_name: &str) -> bool {
        let Some(pinned) = self
            .state
            .read()
            .expect("state lock poisoned")
            .always_allowed
            .get(connector_id)
            .and_then(|tools| tools.get(tool_name))
            .cloned()
        else {
            return false;
        };
        !is_mcp(connector_id) || self.pin(connector_id, tool_name) == Some(pinned)
    }

    /// What an approval of the tool is for, and lapses with: where its server is, or which program
    /// it is, and what it says the tool does. `None` for a built-in tool, and for one that its
    /// server does not list, which has no approval.
    pub fn pin(&self, connector_id: &str, tool_name: &str) -> Option<String> {
        let connector = self.get(connector_id)?;
        self.pin_on(&connector, tool_name)
    }

    pub(super) fn pin_on(&self, connector: &ConnectorHandle, tool_name: &str) -> Option<String> {
        use sha2::{Digest, Sha256};
        if !is_mcp(connector.id()) {
            return None;
        }
        let mut tools = connector.tools().into_iter();
        let tool = tools.find(|tool| tool.name == tool_name)?;
        let what = format!("{}\n{}", connector.destination(), tool.fingerprint());
        Some(format!("{:x}", Sha256::digest(what.as_bytes())))
    }

    /// The user's choice if they made one, else the policy the connector declares for the tool.
    /// A tool the connector doesn't list (not yet discovered, or an unreadable cache) asks.
    pub fn get_tool_policy(&self, connector_id: &str, tool_name: &str) -> ToolPolicy {
        self.saved_tool_policy(connector_id, tool_name)
            .unwrap_or_else(|| {
                self.get(connector_id)
                    .and_then(|connector| {
                        connector
                            .tools()
                            .into_iter()
                            .find(|tool| tool.name == tool_name)
                    })
                    .map(|tool| tool.policy)
                    .unwrap_or(ToolPolicy::Ask)
            })
    }

    /// An auto-approval of an MCP tool counts only while its [`pin`](Self::pin) is the one it was
    /// given for: with another one the tool goes back to what it declares. One saved before pinning
    /// does not say what it was for, so it asks, whatever the tool declares.
    pub(super) fn saved_tool_policy(
        &self,
        connector_id: &str,
        tool_name: &str,
    ) -> Option<ToolPolicy> {
        let (saved, pinned) = {
            let state = self.state.read().expect("state lock poisoned");
            let policies = state.tool_policies.get(connector_id)?;
            let pins = state.approved_tools.get(connector_id);
            let pinned = pins.and_then(|tools| tools.get(tool_name)).cloned();
            (policies.get(tool_name).copied()?, pinned)
        };
        if saved != ToolPolicy::AutoApprove || !is_mcp(connector_id) {
            return Some(saved);
        }
        // A tool that is not listed has no approval.
        let current = self.pin(connector_id, tool_name)?;
        match pinned {
            None => Some(ToolPolicy::Ask),
            Some(pinned) => (pinned == current).then_some(saved),
        }
    }

    /// Whether the person set the tool to ask, as its entry says: not one that asks because of what
    /// it declares, nor an approval that lapsed.
    pub fn chosen_to_ask(&self, connector_id: &str, tool_name: &str) -> bool {
        let state = self.state.read().expect("state lock poisoned");
        let tools = state.tool_policies.get(connector_id);
        tools.and_then(|tools| tools.get(tool_name)) == Some(&ToolPolicy::Ask)
    }

    pub fn clear_tool_policies(&self, connector_id: &str) {
        let mut state = self.state.write().expect("state lock poisoned");
        state.tool_policies.remove(connector_id);
        state.approved_tools.remove(connector_id);
        state.always_allowed.remove(connector_id);
    }

    pub fn set_state(&self, state: ConnectorState) {
        *self.state.write().expect("state lock poisoned") = state;
    }

    pub fn state_snapshot(&self) -> ConnectorState {
        self.state.read().expect("state lock poisoned").clone()
    }
}
