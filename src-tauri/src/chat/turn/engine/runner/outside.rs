//! Content from outside that the engine's own tools put in front of the model, counted for the chat
//! as the registry counts its connectors' (change `automatic-scope`): after it, the chat's next
//! command on this computer asks once more.

use rig_core::completion::message::{AssistantContent, Message};

use super::*;
use crate::chat::webpage::{BROWSER_ACT, BROWSER_VIEW};

/// Connectors whose results are the chat's own: what its commands print, and the user's files.
const OWN: &[&str] = &["bash", "terminal", "filesystem", "echo"];

impl Runner<'_> {
    /// Counts what `outcome` of the engine's tool `name` brought. The browser's pages are counted
    /// where they are recorded. `origin`: the call whose saved output `read_tool_output` reads.
    pub(super) fn count_outside(
        &self,
        name: &str,
        origin: Option<&Value>,
        outcome: &tools::Outcome,
    ) {
        let outside = match name {
            _ if outcome.is_error => false,
            READ_TOOL_OUTPUT => {
                let origin = origin.and_then(Value::as_str).unwrap_or_default();
                self.saved_from_outside(origin)
            }
            _ => brings_outside(name, &outcome.text),
        };
        if outside {
            self.host.registry().record_outside(self.id, None);
        }
    }

    /// Whether the saved output of call `id` came from outside; also when nothing says what made
    /// it. Some models give the same id to more than one call, so any of them counts.
    fn saved_from_outside(&self, id: &str) -> bool {
        let Ok(chat) = store::load_conversation(self.config_dir, self.id) else {
            return true;
        };
        let made_by: Vec<&str> = chat
            .messages
            .iter()
            .filter_map(|message| match message {
                Message::Assistant(said) => Some(said.content.iter()),
                _ => None,
            })
            .flatten()
            .filter_map(|part| match part {
                AssistantContent::ToolCall(call) if call.id.to_string() == id => {
                    Some(call.function.name.as_str())
                }
                _ => None,
            })
            .collect();
        made_by.is_empty()
            || made_by
                .into_iter()
                .any(|name| self.result_from_outside(name))
    }

    /// Whether tool `name` answers with content from outside, whatever it said.
    fn result_from_outside(&self, name: &str) -> bool {
        if handlers::find(name).is_some() {
            return matches!(name, BROWSER_ACT | BROWSER_VIEW | builtins::SEARCH_PROJECT)
                || brings_outside(name, "");
        }
        let tool = self.offered.iter().find(|t| t.name == name);
        !tool.is_some_and(|tool| {
            let connector = tool.connector_id.as_deref().unwrap_or_default();
            OWN.contains(&connector) || (connector == "script" && tool.read_only)
        })
    }
}

/// Whether others may have written what the engine's tool `name` answered with `text`: the web, a
/// calendar's invitations, and the documents of a library, which can mirror a shared folder.
fn brings_outside(name: &str, text: &str) -> bool {
    match name {
        builtins::WEB_SEARCH
        | builtins::VIDEO_EVIDENCE
        | builtins::CALENDAR_EVENTS
        | builtins::SEARCH_LIBRARY
        | builtins::READ_DOCUMENT => true,
        builtins::SEARCH_PROJECT => {
            text.contains(r#""kind":"library""#) || text.contains(r#""kind": "library""#)
        }
        _ => false,
    }
}
