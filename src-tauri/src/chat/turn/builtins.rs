//! Tools the app itself provides, beside the connectors: web search, memory and skills.

use std::path::Path;

use serde_json::{json, Value};

use crate::chat::tools::{ChatTool, Outcome};
use crate::chat::{memory, search, skills};

pub use crate::chat::tool_names::*;

/// What a built-in can change, which decides how it meets the approval mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    /// Reads, searches or shows something, and changes nothing.
    Reads,
    /// Writes the assistant's own memory, which the user can switch off and edit in Settings.
    /// It never asks, so the assistant can keep notes as it goes.
    Memory,
    /// Leaves something behind that acts later or changes how the assistant works: a scheduled
    /// task, a saved skill. It follows the approval mode like a connector tool that changes
    /// something.
    Standing,
}

pub(in crate::chat::turn) fn effect(name: &str) -> Effect {
    match name {
        // A proposal decides nothing until the person accepts it: like a note, it never asks.
        REMEMBER | FORGET | KNOWLEDGE_WRITE | PROPOSE_DECISION => Effect::Memory,
        // A task added, ticked or changed shows in the chat and is undone with one click, and a
        // proposal waits for the person: none asks (R4.9). Deleting has no way back.
        ADD_TODO | COMPLETE_TODO | UPDATE_TODO | PROPOSE_TODOS => Effect::Memory,
        SCHEDULE_TASK | SAVE_SKILL | DELETE_TODO | NOTES_CREATE | NOTES_APPEND | NOTES_PATCH
        | VIDEO_EVIDENCE => Effect::Standing,
        _ => Effect::Reads,
    }
}

pub(in crate::chat::turn) async fn rules_check(
    dir: &Path,
    id: &str,
    approved: Vec<crate::tools::allowed_folder::AllowedFolder>,
    gate: &crate::chat::artifact_gate::Gate,
) -> Outcome {
    match crate::chat::grounding::project_rules::check(dir.into(), id.into(), approved).await {
        Ok(rows) => gate
            .pass(
                "Project rules",
                cortex_artifacts::Classification::Internal,
                rows,
            )
            .map_or_else(
                || err("Project rules unavailable."),
                |rows| ok(json!(rows).to_string()),
            ),
        Err(e) => err(e),
    }
}

fn ok(text: impl Into<String>) -> Outcome {
    Outcome::ok(text)
}

fn err(text: impl Into<String>) -> Outcome {
    Outcome::err(text)
}

/// A string argument, trimmed; empty when it is missing.
fn text_arg(args: &Value, key: &str) -> String {
    args.get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim()
        .to_string()
}

/// Runs the built-in `name`: one function per tool below. Outside a turn nothing says which
/// model reads the result, so the gate treats it as a cloud model (R5.10).
pub async fn run(config_dir: &Path, name: &str, args: &Value) -> Outcome {
    let gate = crate::chat::artifact_gate::Gate::new(crate::chat::artifact_gate::Reader::Cloud);
    run_gated(config_dir, name, args, &gate).await
}

/// [`run`] for a turn whose model `gate` is built for: the tools that return other chats',
/// artifacts' or libraries' text put it through the gate.
pub(crate) async fn run_gated(
    config_dir: &Path,
    name: &str,
    args: &Value,
    gate: &crate::chat::artifact_gate::Gate,
) -> Outcome {
    match name {
        SEARCH_CHATS => return search_chats(config_dir, args, gate).await,
        SEARCH_PROJECT => return search_project(config_dir, args, gate).await,
        READ_CHAT => return read_chat(config_dir, args, gate).await,
        _ => {}
    }
    let str_arg = |key: &str| text_arg(args, key);
    if matches!(name, REMEMBER | FORGET | KNOWLEDGE_WRITE) && !memory::load(config_dir).update {
        return err("The user has turned off saving to knowledge; nothing was changed.");
    }
    match name {
        WEB_SEARCH => web_search(config_dir, args).await,
        REMEMBER => remember(config_dir, args).await,
        FORGET => forget(config_dir, args).await,
        SCHEDULE_TASK => schedule(config_dir, args),
        KNOWLEDGE_WRITE => knowledge_write(config_dir, args).await,
        KNOWLEDGE_READ => knowledge_read(config_dir, args).await,
        KNOWLEDGE_SEARCH => knowledge_search(config_dir, args).await,
        READ_DOCUMENT => read_document(config_dir, args, gate).await,
        PROPOSE_DECISION => propose_decision(config_dir, args),
        LIST_TODOS | ADD_TODO | COMPLETE_TODO | UPDATE_TODO | PROPOSE_TODOS | DELETE_TODO => {
            todos::todo(config_dir, name, args)
        }
        MEMORY_SEARCH | RECALL => memory_search(config_dir, args).await,
        QUERY_TRACES => query_traces(config_dir, args).await,
        GET_RUN => get_run(config_dir, args).await,
        USAGE_STATS if !str_arg("artifact").is_empty() => {
            usage_stats_of_artifact(config_dir, args).await
        }
        USAGE_STATS | FAILURE_SUMMARY => usage_or_failures(config_dir, args, name).await,
        SAVE_SKILL => save_skill(config_dir, args).await,
        CALENDAR_EVENTS => calendar_events(config_dir, args).await,
        FIND_CONTACT => find_contact(config_dir, args).await,
        SEARCH_LIBRARY => search_library(config_dir, args, gate).await,
        UPDATE_PLAN => update_plan(config_dir, args).await,
        SHOW => show_widget(config_dir, args),
        USE_SKILL => use_skill(config_dir, args, gate).await,
        _ => err(format!("Unknown built-in tool {name}.")),
    }
}

/// `WEB_SEARCH`.
async fn web_search(config_dir: &Path, args: &Value) -> Outcome {
    let str_arg = |key: &str| text_arg(args, key);
    let query = str_arg("query");
    if query.is_empty() {
        return err("Give a search query.");
    }
    let max = args
        .get("max_results")
        .and_then(Value::as_u64)
        .unwrap_or(6)
        .clamp(1, 10) as usize;
    let recency = search::Recency::parse(&str_arg("recency"));
    let sites: Vec<String> = args
        .get("sites")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    let sites = search::clean_sites(&sites);
    match search::search_sites(config_dir, &query, max, recency, &sites).await {
        Ok(found) if found.hits.is_empty() && !sites.is_empty() => ok(format!(
            "No results on {} for that query. Try other words or search without sites.",
            sites.join(", ")
        )),
        Ok(found) => {
            let mut out = json!({ "query": query, "sites": sites, "results": found.hits });
            if let Some(why) = found.only_wikipedia {
                out["source"] = "wikipedia".into();
                out["note"] = search::wikipedia_note(&why).into();
            }
            ok(serde_json::to_string_pretty(&out).unwrap_or_default())
        }
        Err(e) if e.to_string().contains(search::FAILED) => err(format!(
            "{e} There are no results to cite: tell the user the search failed, and that a \
             search service can be chosen in Connections → Web search."
        )),
        Err(e) => err(e),
    }
}

/// `SHOW`: an answer widget, checked; the model reads one line about it.
fn show_widget(config_dir: &Path, args: &Value) -> Outcome {
    if !crate::settings::answer_widgets(config_dir) {
        return err("Widgets in answers are turned off; answer in text.");
    }
    match crate::chat::widgets::show(args) {
        Ok(summary) => ok(summary),
        Err(e) => err(e.to_string()),
    }
}

/// How much of an earlier conversation `read_chat` returns.
const READ_CHAT_LIMIT: usize = 24_000;

mod insight;
mod recall;
mod schemas;
mod todos;
mod work;
use insight::*;
use recall::*;
pub(in crate::chat::turn) use schemas::*;
pub(in crate::chat::turn) use todos::todo_tools;
pub(crate) use work::*;

#[cfg(test)]
mod tests;
