//! What a run of an agent leaves in the artifact store (R6.8; report 09 §5.3, §9.1, §14 R6): one
//! report per run, a `run-report` document saying what the run was asked, the tools it used, and
//! its answer, with `origin.agentRun` naming the agent, the run, the task, the trigger and the
//! times of creation. Each invocation binds to its own result via `provenance.runOutputs`,
//! reusing the head when the bytes match.
//!
//! The report is all a run keeps unless the agent's "Keep the files its runs write" is on (the
//! owner's rule: report only by default); then the text files its file tools wrote are kept too,
//! each versioned by its name. Tool inputs and outputs are never kept: the run's chat has them.
//! The classification is the agent's own, else the person's default for new artifacts, and at
//! least `confidential` after a chat that read confidential content; the R5.10 gate does the rest.
//! A store that cannot be written is logged and never fails the run.

use std::path::{Path, PathBuf};

pub mod history;

use chrono::{DateTime, Utc};
use cortex_artifacts::{
    Actor, AgentRun, AiGenerated, AuthorId, Classification, Envelope, Invocation, LocalId,
    RunTrigger, Timestamp, UserId,
};
use rig_core::completion::message::{Message, UserContent};

use crate::chat::agents::Agent;
use crate::chat::artifacts::{ArtifactStore, Create, REPORT};
use crate::chat::error::ChatError;
use crate::chat::tasks::{RunProblem, Task, TaskStatus};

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
    pub start: crate::chat::store::RunStart,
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
    /// What it did not do because nobody could approve it (change `automatic-scope`).
    pub left_out: &'a [crate::chat::scheduled_runs::StepLeftOut],
}

/// What a run published. Its report stays available here even when one of its files could not be
/// kept; a webhook gets the answer only with every result published and read back.
pub(crate) struct Publication {
    invocation: Invocation,
    outputs: Vec<(cortex_artifacts::Uuid7, cortex_artifacts::Uuid7)>,
    /// First published by this run, under classes that may leave this computer.
    shareable: bool,
    /// Every file the run was to keep was published.
    complete: bool,
}

impl Publication {
    pub(crate) fn run_id(&self) -> &str {
        self.invocation.agent_run.run_id.as_str()
    }

    /// Reads the results back for the run's webhook: whether it may carry the answer, or `None`
    /// when a result is private or cannot be confirmed as this run's.
    pub(crate) fn webhook_answer(
        &self,
        dir: &Path,
        agent: &str,
        task: &str,
        chat: &str,
        run: &str,
    ) -> Option<bool> {
        if !self.shareable || self.run_id() != run || self.invocation.chat_id.as_str() != chat {
            return None;
        }
        let store = ArtifactStore::local(dir);
        // The gallery's list silently skips unreadable manifests. That is unsafe here.
        let all = store
            .manifests()
            .iter()
            .map(|p| store.envelope_at(p))
            .collect::<Result<Vec<_>, _>>()
            .ok()?;
        let history::RoutineResults::Recorded {
            invocation,
            outputs,
        } = history::resolve(&all, agent, task, run, None)
        else {
            return None;
        };
        // A second report of this routine may have caused publication to create a fresh,
        // less restrictive artifact instead of inheriting the existing classification.
        let confirmed = existing(
            &all,
            agent,
            invocation.agent_run.task_id.as_ref(),
            Output::Report,
        )
        .is_some()
            && *invocation == self.invocation
            && outputs.len() == self.outputs.len()
            && outputs.iter().all(|o| {
                self.outputs.contains(&(o.artifact_id, o.version_id))
                    && all
                        .iter()
                        .filter(|e| e.id == o.artifact_id)
                        .all(|e| !e.classification.stays_here())
            });
        confirmed.then_some(self.complete)
    }
}

#[cfg(test)]
pub(crate) fn record(config_dir: &Path, run: &Run) -> Option<String> {
    publish(config_dir, run).map(|p| p.run_id().to_owned())
}

pub(crate) fn publish(config_dir: &Path, run: &Run) -> Option<Publication> {
    let run_id = run.id.clone();
    match write(config_dir, run, &run_id) {
        // The activity log's agent-run entry points at it (R6.11).
        Ok(publication) => Some(publication),
        Err(e) => {
            crate::chat::automation::activity_days::forget_pending(config_dir, &run_id);
            log::warn!(
                "run of agent {} not recorded in the artifact store: {e}",
                run.agent.id
            );
            None
        }
    }
}

/// Ends run `run_id` of task `task_id`: publishes what `run` left, when it is an agent's, and only
/// then records the end in its task. Whoever sees the end asks for the results, and may not ask
/// again. Should the app close in between, the next start says the run was interrupted.
pub(crate) fn publish_and_end(
    config_dir: &Path,
    task_id: &str,
    chat_id: &str,
    run_id: &str,
    problem: Option<&RunProblem>,
    run: Option<&Run>,
) -> (TaskStatus, Option<Publication>) {
    let report = run.and_then(|run| publish(config_dir, run));
    let status = crate::chat::tasks::record_invocation_end(
        config_dir,
        task_id,
        chat_id,
        Some(run_id),
        problem.cloned(),
    );
    (status, report)
}

/// Which output of a task's runs an artifact is.
#[derive(Clone, Copy)]
enum Output<'a> {
    Report,
    /// A kept file, by its name.
    File(&'a str),
}

/// Do not guess between two same-name files. A report has a dedicated subtype.
fn existing<'a>(
    envelopes: &'a [Envelope],
    agent: &str,
    task: Option<&LocalId>,
    output: Output,
) -> Option<&'a Envelope> {
    let mut matching = envelopes.iter().filter(|e| {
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
    });
    let first = matching.next()?;
    matching.next().is_none().then_some(first)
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

fn write(config_dir: &Path, run: &Run, run_id: &str) -> Result<Publication, ChatError> {
    let store = ArtifactStore::local(config_dir);
    let task_id = LocalId::try_from(run.task.id.as_str()).map_err(ChatError::internal)?;
    let invocation = Invocation {
        chat_id: LocalId::try_from(run.chat_id).map_err(ChatError::internal)?,
        model: run.start.model.clone(),
        effort: run.start.effort,
        place: run.start.place,
        agent_run: AgentRun {
            agent_id: LocalId::try_from(run.agent.id.as_str()).map_err(ChatError::internal)?,
            agent_name: crate::support::text::clip(run.agent.name.trim(), 200),
            run_id: LocalId::try_from(run_id).map_err(ChatError::internal)?,
            task_id: Some(task_id.clone()),
            trigger: run.trigger,
            started_at: Timestamp::from(run.started),
            ended_at: Timestamp::from(run.ended),
        },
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
    let mut used = std::collections::HashSet::new();
    // Retrying a published report must not create another set of same-name files.
    let replay = envelopes.iter().any(|e| {
        e.provenance.run_outputs.iter().flatten().any(|o| {
            let identity = &o.invocation.agent_run;
            identity.agent_id.as_str() == run.agent.id.as_str()
                && identity.task_id.as_ref() == Some(&task_id)
                && identity.run_id.as_str() == run_id
        })
    });
    if replay
        && !matches!(history::resolve(&envelopes, &run.agent.id, &run.task.id, run_id, None),
        history::RoutineResults::Recorded { invocation: recorded, .. } if *recorded == invocation)
    {
        return Err(ChatError::Invalid("Conflicting routine evidence".into()));
    }
    let mut outputs = Vec::new();
    let mut shareable = !replay;
    let mut put = |output: Output, title: &str, kind: &str, text: &str, language: Option<&str>| {
        let (source, files) = crate::chat::canvas::content_files(kind, text, language)?;
        let target = existing(&envelopes, &run.agent.id, Some(&task_id), output)
            .filter(|found| !used.contains(&found.id));
        if replay && target.is_none() {
            return Err(ChatError::Invalid("Ambiguous routine report".into()));
        }
        let saved = store.put_run_output(
            target.map(|e| &e.id),
            Create {
                artifact_type: crate::chat::canvas::type_of(kind),
                title: title.to_string(),
                source,
                files,
                author: author.clone(),
                ai_generated: AiGenerated::Generated,
                origin: None,
                classification: class,
            },
            &invocation,
            matches!(output, Output::Report),
            message.clone(),
        )?;
        used.insert(saved.id);
        shareable &= !saved.classification.stays_here();
        outputs.push((saved.id, saved.head));
        if matches!(output, Output::Report) {
            crate::chat::automation::activity_days::report(config_dir, run_id, &saved);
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
    let mut complete = true;
    if run.agent.keep_run_files && !replay {
        for path in written_files(run.messages) {
            let Some((name, kind, language, text)) = readable(&path) else {
                complete = false;
                continue;
            };
            if let Err(e) = put(Output::File(&name), &name, kind, &text, language.as_deref()) {
                complete = false;
                log::warn!("a file of agent {}'s run not kept: {e}", run.agent.id);
            }
        }
    }
    Ok(Publication {
        invocation,
        outputs,
        shareable,
        complete,
    })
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
    if !run.left_out.is_empty() {
        out.push_str(&format!("\n## {}\n\n", ui_text("What it did not do")));
        for step in run.left_out {
            out.push_str(&format!("- {}\n", step.text(ui_text)));
        }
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
    let mut out: Vec<PathBuf> = Vec::new();
    for (index, message) in messages.iter().enumerate() {
        let Message::Assistant(turn) = message else {
            continue;
        };
        // A provider can reuse a call ID on a later step. Never borrow that step's result.
        let replies = &messages[index + 1..];
        let calls: Vec<_> = turn.tool_calls().collect();
        for call in &calls {
            if !WRITE_TOOLS.contains(&call.function.name.as_str())
                || calls.iter().filter(|c| c.id == call.id).count() != 1
            {
                continue;
            }
            let mut matching = replies
                .iter()
                .take_while(|m| matches!(m, Message::User { .. }))
                .filter_map(|m| match m {
                    Message::User { content } => Some(content.iter()),
                    _ => None,
                })
                .flatten()
                .filter_map(|c| match c {
                    UserContent::ToolResult(r) if r.call == call.id => Some(r),
                    _ => None,
                });
            let Some(result) = matching.next() else {
                continue;
            };
            if result.is_error || result.name != call.function.name || matching.next().is_some() {
                continue;
            }
            let path = result.content.iter().find_map(reported_path).or_else(|| {
                call.function
                    .arguments
                    .get("path")?
                    .as_str()
                    .map(PathBuf::from)
            });
            if let Some(path) = path.filter(|p| p.is_absolute() && !out.contains(p)) {
                out.push(path);
                if out.len() == MAX_FILES {
                    return out;
                }
            }
        }
    }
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
