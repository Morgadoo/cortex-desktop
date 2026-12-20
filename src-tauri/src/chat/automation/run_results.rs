//! What a run of an agent leaves in the artifact store (R6.8; report 09 §5.3, §9.1, §14 R6): one
//! report per run, a `run-report` document saying what the run was asked, the tools it used, and
//! its answer, with `origin.agentRun` naming the agent, the run, the task, the trigger and the
//! times. A later run of the same task by the same agent adds a version to that report instead of
//! a new artifact.
//!
//! The report is all a run keeps unless the agent's "Keep the files its runs write" is on (the
//! owner's rule: report only by default); then the text files its file tools wrote are kept too,
//! each versioned by its name. Tool inputs and outputs are never kept: the run's chat has them.
//! The classification is the agent's own, else the person's default for new artifacts, and at
//! least `confidential` after a chat that read confidential content; the R5.10 gate does the rest.
//! A store that cannot be written is logged and never fails the run.

use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use cortex_artifacts::{
    Actor, AgentRun, AiGenerated, AuthorId, Classification, Envelope, LocalId, Origin, RunTrigger,
    Slug, Timestamp, UserId,
};
use rig_core::completion::message::{Message, UserContent};

use crate::chat::agents::Agent;
use crate::chat::artifacts::{ArtifactStore, Create, Save};
use crate::chat::error::ChatError;
use crate::chat::tasks::Task;

/// The subtype of a run's report (report 09 §5.3).
const REPORT: &str = "run-report";
/// Characters of the task's prompt the report keeps.
const PROMPT_CHARS: usize = 2_000;
/// Characters of the answer the report keeps.
const ANSWER_CHARS: usize = 20_000;
/// Files a run keeps at most, when the agent keeps them.
const MAX_FILES: usize = 10;
/// The largest file a run keeps.
const MAX_FILE_BYTES: u64 = 1024 * 1024;
/// The file tools whose files a run may keep.
const WRITE_TOOLS: [&str; 2] = ["filesystem__fs_write", "filesystem__fs_edit"];

/// One finished run of an agent, as the engine saw it.
pub(crate) struct Run<'a> {
    pub id: String,
    pub agent: &'a Agent,
    pub task: &'a Task,
    pub trigger: RunTrigger,
    /// The run's chat.
    pub chat_id: &'a str,
    pub started: DateTime<Utc>,
    pub ended: DateTime<Utc>,
    /// The messages the run added to its chat.
    pub messages: &'a [Message],
    /// Whether it ended with an answer.
    pub finished: bool,
    /// Why it failed, when it did (U2-09): an answer after refused steps is still a failure.
    pub problem: Option<&'a crate::chat::tasks::RunProblem>,
    /// Whether its chat read confidential content (R5.10).
    pub confidential: bool,
    /// The sites its machine skipped because nobody could approve them (change
    /// `agent-computer-ux`).
    pub skipped_sites: &'a [String],
}

/// Records `run`'s report, and its files when its agent keeps them, and gives the run's id. Never
/// fails the run.
pub(crate) fn record(config_dir: &Path, run: &Run) -> Option<String> {
    let run_id = run.id.clone();
    match write(config_dir, run, &run_id) {
        // The activity log's agent-run entry points at it (R6.11).
        Ok(()) => Some(run_id),
        Err(e) => {
            log::warn!(
                "run of agent {} not recorded in the artifact store: {e}",
                run.agent.id
            );
            None
        }
    }
}

/// Which output of a task's runs an artifact is.
#[derive(Clone, Copy)]
enum Output<'a> {
    Report,
    /// A kept file, by its name.
    File(&'a str),
}

fn local_id(text: &str) -> Option<LocalId> {
    LocalId::try_from(text).ok()
}

/// The artifact of `output` among `envelopes`, made by a run of `agent` on `task`: the oldest,
/// should two first runs have raced.
fn existing(
    envelopes: &[Envelope],
    agent: &str,
    task: Option<&LocalId>,
    output: Output,
) -> Option<Envelope> {
    envelopes
        .iter()
        .filter(|e| {
            let Some(run) = e
                .provenance
                .origin
                .as_ref()
                .and_then(|o| o.agent_run.as_ref())
            else {
                return false;
            };
            let report = e.subtype.as_ref().is_some_and(|s| s.as_str() == REPORT);
            run.agent_id.as_str() == agent
                && run.task_id.as_ref() == task
                && match output {
                    Output::Report => report,
                    Output::File(name) => !report && e.title == name,
                }
        })
        .min_by_key(|e| e.created_at.at())
        .cloned()
}

/// The class a run's new artifacts get (design D4).
pub(crate) fn classification(
    config_dir: &Path,
    agent: &Agent,
    confidential: bool,
) -> Classification {
    let class = agent
        .results_classification
        .unwrap_or_else(|| crate::chat::privacy::new_artifacts(config_dir));
    if confidential && !class.stays_here() {
        Classification::Confidential
    } else {
        class
    }
}

fn trigger_name(trigger: RunTrigger) -> String {
    serde_json::to_value(trigger)
        .ok()
        .and_then(|v| v.as_str().map(String::from))
        .unwrap_or_default()
}

fn write(config_dir: &Path, run: &Run, run_id: &str) -> Result<(), ChatError> {
    let store = ArtifactStore::local(config_dir);
    let task_id = local_id(&run.task.id);
    let origin = Origin {
        chat_id: local_id(run.chat_id),
        agent_run: Some(AgentRun {
            agent_id: LocalId::try_from(run.agent.id.as_str()).map_err(ChatError::internal)?,
            agent_name: crate::support::text::clip(run.agent.name.trim(), 200),
            run_id: LocalId::try_from(run_id).map_err(ChatError::internal)?,
            task_id: task_id.clone(),
            trigger: run.trigger,
            started_at: Timestamp::from(run.started),
            ended_at: Timestamp::from(run.ended),
        }),
        ..Origin::default()
    };
    let author = Actor {
        id: AuthorId::try_from(format!("agent:{}", run.agent.id).as_str())
            .map_err(ChatError::internal)?,
        model: None,
        on_behalf_of: Some(UserId::try_from("user:local").map_err(ChatError::internal)?),
    };
    let message = format!(
        "Run {run_id} ({}), {} – {}",
        trigger_name(run.trigger),
        stamp(run.started),
        stamp(run.ended)
    );
    let class = classification(config_dir, run.agent, run.confidential);
    let envelopes = store.list();
    let put = |output: Output, title: &str, kind: &str, text: &str, language: Option<&str>| {
        let (source, files) = crate::chat::canvas::content_files(kind, text, language)?;
        let saved = match existing(&envelopes, &run.agent.id, task_id.as_ref(), output) {
            Some(found) => {
                store
                    .save(
                        &found.id,
                        Save {
                            source,
                            files,
                            author: author.clone(),
                            message: Some(message.clone()),
                            title: None,
                        },
                    )?
                    .0
            }
            None => {
                let created = store.create(Create {
                    artifact_type: crate::chat::canvas::type_of(kind),
                    title: title.to_string(),
                    source,
                    files,
                    author: author.clone(),
                    ai_generated: AiGenerated::Generated,
                    origin: Some(origin.clone()),
                    classification: class,
                })?;
                if matches!(output, Output::Report) {
                    let subtype = Slug::try_from(REPORT).map_err(ChatError::internal)?;
                    store.set_subtype(&created.id, Some(subtype))?;
                }
                created
            }
        };
        if matches!(output, Output::Report) {
            crate::chat::automation::activity_days::report(
                config_dir,
                run_id,
                &saved,
                class.stays_here(),
            );
        }
        Ok::<(), ChatError>(())
    };
    let ui_text = crate::chat::ui_language::shown_text(config_dir);
    put(
        Output::Report,
        title(run),
        "document",
        &report(run, &ui_text),
        None,
    )?;
    if run.agent.keep_run_files {
        for path in written_files(run.messages) {
            let Some((name, kind, language, text)) = readable(&path) else {
                continue;
            };
            if let Err(e) = put(Output::File(&name), &name, kind, &text, language.as_deref()) {
                log::warn!("a file of agent {}'s run not kept: {e}", run.agent.id);
            }
        }
    }
    Ok(())
}

/// The report's title: the task's, else the agent's name.
fn title<'a>(run: &Run<'a>) -> &'a str {
    if run.task.title.trim().is_empty() {
        run.agent.name.trim()
    } else {
        run.task.title.trim()
    }
}

fn stamp(at: DateTime<Utc>) -> String {
    at.format("%Y-%m-%d %H:%M UTC").to_string()
}

fn trigger_label(trigger: RunTrigger, ui_text: &impl Fn(&str) -> String) -> String {
    match trigger {
        RunTrigger::Schedule => ui_text("its schedule"),
        RunTrigger::Manual => ui_text("Run now"),
        RunTrigger::Folder => ui_text("new files in a watched folder"),
        RunTrigger::Feed => ui_text("new feed items"),
        RunTrigger::Api => ui_text("the local API"),
    }
}

/// Each tool the run called, by name, with its count, in order of first use.
fn tools_used(messages: &[Message]) -> Vec<(String, usize)> {
    let mut out: Vec<(String, usize)> = Vec::new();
    for message in messages {
        let Message::Assistant(turn) = message else {
            continue;
        };
        for call in turn.tool_calls() {
            let name = call.function.name.to_string();
            match out.iter_mut().find(|(n, _)| *n == name) {
                Some((_, count)) => *count += 1,
                None => out.push((name, 1)),
            }
        }
    }
    out
}

/// The run's answer: its last assistant message's text.
fn answer(messages: &[Message]) -> String {
    messages
        .iter()
        .rev()
        .find_map(|m| match m {
            Message::Assistant(turn) if !turn.text().trim().is_empty() => Some(turn.text()),
            _ => None,
        })
        .unwrap_or_default()
}

/// The report's Markdown (design D2), its labels in the interface's language (`ui_text`).
fn report(run: &Run, ui_text: &impl Fn(&str) -> String) -> String {
    let status = match (run.problem, run.finished) {
        (None, false) => ui_text("Did not finish"),
        (problem, _) => crate::chat::tasks::report_status(problem, ui_text),
    };
    let mut out = format!("# {}\n\n", title(run));
    for (label, value) in [
        (ui_text("Agent"), run.agent.name.trim().to_string()),
        (ui_text("Started by"), trigger_label(run.trigger, ui_text)),
        (ui_text("Started"), stamp(run.started)),
        (ui_text("Ended"), stamp(run.ended)),
        (ui_text("Status"), status),
    ] {
        out.push_str(&format!("- **{label}:** {value}\n"));
    }
    out.push_str(&format!("\n## {}\n\n", ui_text("What it was asked")));
    out.push_str(&crate::support::text::clip(
        run.task.prompt.trim(),
        PROMPT_CHARS,
    ));
    out.push_str(&format!("\n\n## {}\n\n", ui_text("Tools it used")));
    let tools = tools_used(run.messages);
    if tools.is_empty() {
        out.push_str(&format!("{}\n", ui_text("None.")));
    }
    for (name, count) in tools {
        out.push_str(&format!("- `{name}` × {count}\n"));
    }
    if !run.skipped_sites.is_empty() {
        out.push_str(&format!("\n## {}\n\n", ui_text("Sites it did not open")));
        for site in run.skipped_sites {
            out.push_str(&format!("- `{site}`\n"));
        }
        out.push_str(&format!(
            "\n{}\n",
            ui_text("They are not on the agent's approved sites and nobody was there to allow them. Allow them on the agent's page for its next run.")
        ));
    }
    out.push_str(&format!("\n## {}\n\n", ui_text("Result")));
    let answer = answer(run.messages);
    if answer.trim().is_empty() {
        out.push_str(&format!("{}\n", ui_text("No answer.")));
    } else {
        out.push_str(&crate::support::text::clip(answer.trim(), ANSWER_CHARS));
        out.push('\n');
    }
    out
}

/// The files the run's file tools wrote, in order, each once: the path the tool's result
/// reports (resolved inside the session's folders), else the call's own path when absolute.
fn written_files(messages: &[Message]) -> Vec<PathBuf> {
    let mut calls = Vec::new();
    for message in messages {
        if let Message::Assistant(turn) = message {
            for call in turn.tool_calls() {
                if WRITE_TOOLS.contains(&call.function.name.as_str()) {
                    let asked = call
                        .function
                        .arguments
                        .get("path")
                        .and_then(|p| p.as_str())
                        .map(PathBuf::from)
                        .filter(|p| p.is_absolute());
                    calls.push((call.id.clone(), asked));
                }
            }
        }
    }
    let mut out: Vec<PathBuf> = Vec::new();
    for (id, asked) in calls {
        let reported = messages.iter().find_map(|m| match m {
            Message::User { content } => content.iter().find_map(|c| match c {
                UserContent::ToolResult(r) if r.call == id && !r.is_error => {
                    r.content.iter().find_map(reported_path)
                }
                _ => None,
            }),
            _ => None,
        });
        if let Some(path) = reported.or(asked) {
            if !out.contains(&path) {
                out.push(path);
            }
        }
    }
    out.truncate(MAX_FILES);
    out
}

/// The `path` a file tool's result reports, from its JSON.
fn reported_path(content: &rig_core::completion::message::ToolResultContent) -> Option<PathBuf> {
    use rig_core::completion::message::ToolResultContent;
    let value = match content {
        ToolResultContent::Json { value } => value.clone(),
        other => serde_json::from_str(other.as_text()?).ok()?,
    };
    value.get("path")?.as_str().map(PathBuf::from)
}

/// A written file as an artifact's content: its name, canvas kind, code language and text;
/// `None` when it is gone, too large or not UTF-8 text.
fn readable(path: &Path) -> Option<(String, &'static str, Option<String>, String)> {
    let name = path.file_name()?.to_string_lossy().into_owned();
    let size = std::fs::symlink_metadata(path)
        .ok()
        .filter(|m| m.is_file())?
        .len();
    if size > MAX_FILE_BYTES {
        log::info!("{name} is over the size a run keeps");
        return None;
    }
    let text = String::from_utf8(std::fs::read(path).ok()?).ok()?;
    let extension = path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    let (kind, language) = match extension.as_str() {
        "md" | "markdown" | "txt" | "" => ("document", None),
        "csv" => ("sheet", None),
        "mmd" => ("diagram", None),
        other => ("code", Some(other.to_string())),
    };
    Some((name, kind, language, text))
}

#[cfg(test)]
mod tests;
