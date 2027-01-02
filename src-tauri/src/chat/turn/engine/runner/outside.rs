//! Content from outside that the engine's own tools put in front of the model, counted for the chat
//! as the registry counts its connectors' (change `automatic-scope`): after it, the chat's next
//! command on this computer asks once more.

use cortex_tools::exposure::{FOUND_SHARED, FOUND_WEB};
use rig_core::completion::message::{AssistantContent, Message};

use super::*;
use crate::chat::scheduled_runs::FILE_NOT_WRITTEN;
use crate::chat::webpage::{BROWSER_ACT, BROWSER_VIEW};

/// Connectors whose results are the chat's own: what its commands print, and the user's files.
const OWN: &[&str] = &["bash", "terminal", "filesystem", "echo"];

/// What the model can still do with the text of a file that it may not write with nobody there.
pub(in crate::chat::turn::engine) const IN_A_DOCUMENT: &str =
    " Do not lose the work: a document in Cortex needs no approval. Save \
    what you would have written with the `canvas` tool, with `kind` \"document\", and say in your \
    answer that the file was not written and the title of the document that has the text.";
const IN_THE_ANSWER: &str = " Do not lose the work: put what you would have written in your \
    answer, and say there that the file was not written.";

impl Runner<'_> {
    /// Adds to the refusal of a file that nobody could approve where its text can go: a document,
    /// where the run has the canvas and may use it without a yes.
    pub(super) fn say_where_else(&self, done: &mut tools::Outcome) {
        if !done.is_error || done.text != FILE_NOT_WRITTEN {
            return;
        }
        let has = self.offered.iter().any(|t| t.name == builtins::CANVAS);
        let asks = |a: &agents::Agent| agents::asks_first(a, builtins::CANVAS);
        done.text += match has && !self.agent.is_some_and(asks) {
            true => IN_A_DOCUMENT,
            false => IN_THE_ANSWER,
        };
    }

    /// Records that the model read what a background command printed, which anyone can have
    /// written, as the output of `run` is recorded.
    pub(in crate::chat::turn::engine) fn read_from_shell(&self) {
        let chat = cortex_tools::exposure::Scope::of(None, Some(self.id));
        let registry = self.host.registry();
        registry.record_exposure("bash", "run", chat, None);
    }

    /// Counts what `outcome` of the engine's tool `name` brought. The browser's pages are counted
    /// where they are recorded. `origin`: the call whose saved output `read_tool_output` reads.
    pub(super) fn count_outside(
        &self,
        name: &str,
        origin: Option<&Value>,
        outcome: &tools::Outcome,
    ) {
        let registry = self.host.registry();
        if outcome.is_error {
        } else if name == READ_TOOL_OUTPUT {
            let origin = origin.and_then(Value::as_str).unwrap_or_default();
            if self.saved_from_outside(origin) {
                registry.record_outside(self.id, None);
            }
        } else if let Some(from) = brings_outside(name, &outcome.text) {
            let found = (name == builtins::WEB_SEARCH).then(|| addresses_found(&outcome.text));
            registry.record_found(self.id, from, found.as_ref());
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
                || brings_outside(name, "").is_some();
        }
        let tool = self.offered.iter().find(|t| t.name == name);
        !tool.is_some_and(|tool| {
            let connector = tool.connector_id.as_deref().unwrap_or_default();
            OWN.contains(&connector) || (connector == "script" && tool.read_only)
        })
    }
}

/// Where others may have written what the engine's tool `name` answered with `text`, if they may.
fn brings_outside(name: &str, text: &str) -> Option<&'static str> {
    match name {
        builtins::WEB_SEARCH | builtins::VIDEO_EVIDENCE => Some(FOUND_WEB),
        builtins::CALENDAR_EVENTS | builtins::SEARCH_LIBRARY | builtins::READ_DOCUMENT => {
            Some(FOUND_SHARED)
        }
        builtins::SEARCH_PROJECT => (text.contains(r#""kind":"library""#)
            || text.contains(r#""kind": "library""#))
        .then_some(FOUND_SHARED),
        _ => None,
    }
}

/// The addresses of a search's results. A service can make one of the query itself, as the link to
/// its own page for it: one with a parameter that holds only words of the query is left out, since
/// the model wrote them. So is any address in the query, or in what is said about a result.
fn addresses_found(answer: &str) -> Value {
    let words = |text: &str| -> Vec<String> {
        let text = text.to_lowercase();
        let words = text.split(|c: char| !c.is_alphanumeric());
        words
            .filter(|w| !w.is_empty())
            .map(str::to_string)
            .collect()
    };
    let answer: Value = serde_json::from_str(answer).unwrap_or_default();
    let query = words(answer["query"].as_str().unwrap_or_default());
    let of_the_query = |address: &str| {
        url::Url::parse(address).is_ok_and(|address| {
            let mut values = address.query_pairs().map(|(_, value)| words(&value));
            values.any(|value| !value.is_empty() && value.iter().all(|w| query.contains(w)))
        })
    };
    let results = answer["results"].as_array().into_iter().flatten();
    let found = results.filter_map(|result| result["url"].as_str());
    found.filter(|address| !of_the_query(address)).collect()
}
