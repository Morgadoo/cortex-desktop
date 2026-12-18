//! How each recent run of a task ended, and why one failed (U2-09): kept on the task so the
//! Activity list and the run's report say "failed" with a reason the window translates, never
//! "done" for a run whose steps were refused or never ran.
//!
//! A run fails when it ends without an answer, when nobody approved its step in time, or when a
//! step failed and no later call of the same tool succeeded: a page that did not load followed by
//! one that did is the run working around it, a refused `run_code` with nothing after it is the
//! run not doing what it was asked.

use std::path::Path;

use chrono::{DateTime, Utc};
use rig_core::completion::message::{Message, UserContent};
use serde::{Deserialize, Serialize};

use super::{load, store, TaskStatus};

/// How many runs a task remembers.
const KEPT: usize = 20;

/// Why a run did not finish cleanly.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, schemars::JsonSchema)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum RunProblem {
    /// It ended without an answer: the model failed, or the turn was stopped.
    NoAnswer,
    /// It paused for approval and nobody answered within its wait.
    TimedOut,
    /// It answered, but `count` steps failed and were not done again.
    StepsFailed { count: u32 },
    /// There was no model to run it on.
    NoModel,
}

/// One run of a task, as it ended.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct TaskRun {
    /// The run's chat.
    pub conversation_id: String,
    pub at: DateTime<Utc>,
    pub status: TaskStatus,
    /// Why it failed; `None` when it finished cleanly.
    #[serde(default)]
    pub problem: Option<RunProblem>,
}

/// Why the run whose new messages are `messages` failed, or `None` when it finished cleanly.
pub(in crate::chat) fn problem_of(
    messages: &[Message],
    answered: bool,
    timed_out: bool,
) -> Option<RunProblem> {
    if timed_out {
        return Some(RunProblem::TimedOut);
    }
    if !answered {
        return Some(RunProblem::NoAnswer);
    }
    // Failed calls by tool, in order; a later success of the same tool clears them.
    let mut failed: Vec<String> = Vec::new();
    for message in messages {
        let Message::User { content } = message else {
            continue;
        };
        for part in content.iter() {
            let UserContent::ToolResult(result) = part else {
                continue;
            };
            let name = result.name.to_string();
            if result.is_error {
                failed.push(name);
            } else {
                failed.retain(|n| *n != name);
            }
        }
    }
    (!failed.is_empty()).then(|| RunProblem::StepsFailed {
        count: u32::try_from(failed.len()).unwrap_or(u32::MAX),
    })
}

/// The status a run with `problem` ends in.
fn status_of(problem: Option<&RunProblem>) -> TaskStatus {
    match problem {
        None => TaskStatus::Ok,
        Some(RunProblem::TimedOut) => TaskStatus::TimedOut,
        Some(_) => TaskStatus::Failed,
    }
}

/// Records how a run of task `id` in `conversation_id` ended: the task's latest status and chat,
/// and the run among its recent ones.
pub(crate) fn record_end(
    config_dir: &Path,
    id: &str,
    conversation_id: &str,
    problem: Option<RunProblem>,
) -> TaskStatus {
    let status = status_of(problem.as_ref());
    let mut tasks = load(config_dir);
    if let Some(task) = tasks.iter_mut().find(|t| t.id == id) {
        task.last_conversation = Some(conversation_id.to_string());
        task.last_status = Some(status);
        if !conversation_id.is_empty() {
            task.runs.retain(|r| r.conversation_id != conversation_id);
            task.runs.push(TaskRun {
                conversation_id: conversation_id.to_string(),
                at: Utc::now(),
                status,
                problem,
            });
            let extra = task.runs.len().saturating_sub(KEPT);
            task.runs.drain(..extra);
        }
        let _ = store(config_dir, &tasks);
    }
    status
}

/// The run's report's status line (R6.8), in the interface's language (`ui_text`).
pub(in crate::chat) fn report_status(
    problem: Option<&RunProblem>,
    ui_text: &impl Fn(&str) -> String,
) -> String {
    match problem {
        None => ui_text("Finished"),
        Some(RunProblem::NoAnswer) => ui_text("Failed: it ended without an answer."),
        Some(RunProblem::TimedOut) => ui_text("Failed: nobody approved its step in time."),
        Some(RunProblem::NoModel) => ui_text("Failed: there was no model to run it on."),
        // No count: the window's sentence for it is a plural, which `ui_text` does not read.
        Some(RunProblem::StepsFailed { .. }) => {
            ui_text("Failed: steps it needed could not run, and it did not do them another way.")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rig_core::completion::message::{AssistantContent, ToolResultContent};
    use rig_core::message::AssistantMessage;
    use serde_json::json;

    /// A call of `tool` and its result, failed when `error`.
    fn step(id: &str, tool: &str, error: bool) -> Vec<Message> {
        let call = AssistantContent::tool_call(id, tool.try_into().unwrap(), json!({}));
        let AssistantContent::ToolCall(c) = &call else {
            unreachable!()
        };
        let mut result = c.result(vec![ToolResultContent::text("out")]);
        result.is_error = error;
        vec![
            Message::Assistant(AssistantMessage::new(vec![call])),
            Message::tool_results(vec![result]),
        ]
    }

    /// U2-09: the audit's run, whose code was refused twice before it apologised, failed.
    #[test]
    fn refused_steps_with_nothing_after_them_fail_the_run() {
        let messages = [step("1", "bash__run", true), step("2", "run_code", true)].concat();
        assert_eq!(
            problem_of(&messages, true, false),
            Some(RunProblem::StepsFailed { count: 2 })
        );
        assert_eq!(
            status_of(problem_of(&messages, true, false).as_ref()),
            TaskStatus::Failed
        );
    }

    #[test]
    fn a_step_done_again_does_not_fail_the_run() {
        let messages = [
            step("1", "browser__fetch", true),
            step("2", "browser__fetch", false),
        ]
        .concat();
        assert_eq!(problem_of(&messages, true, false), None);
        assert_eq!(status_of(None), TaskStatus::Ok);
    }

    #[test]
    fn no_answer_and_a_timeout_are_failures_with_their_reason() {
        assert_eq!(problem_of(&[], false, false), Some(RunProblem::NoAnswer));
        assert_eq!(problem_of(&[], true, true), Some(RunProblem::TimedOut));
        assert_eq!(status_of(Some(&RunProblem::TimedOut)), TaskStatus::TimedOut);
        let english = |s: &str| s.to_string();
        assert_eq!(
            report_status(Some(&RunProblem::StepsFailed { count: 3 }), &english),
            "Failed: steps it needed could not run, and it did not do them another way."
        );
        assert_eq!(report_status(None, &english), "Finished");
    }

    #[test]
    fn a_task_keeps_its_recent_runs_each_once() {
        let dir = tempfile::tempdir().unwrap();
        let task: super::super::Task = serde_json::from_value(json!({
            "id": "t1", "title": "Brief", "prompt": "Brief me",
            "frequency": { "kind": "daily", "time": "08:00" },
            "createdAt": "2026-12-17T08:00:00Z"
        }))
        .unwrap();
        store(dir.path(), &[task]).unwrap();
        for i in 0..(KEPT + 3) {
            record_end(dir.path(), "t1", &format!("c{i}"), None);
        }
        let status = record_end(
            dir.path(),
            "t1",
            "c22",
            Some(RunProblem::StepsFailed { count: 1 }),
        );
        assert_eq!(status, TaskStatus::Failed);
        let saved = load(dir.path()).remove(0);
        assert_eq!(saved.runs.len(), KEPT);
        assert_eq!(saved.last_status, Some(TaskStatus::Failed));
        let last = saved.runs.last().unwrap();
        assert_eq!(
            (last.conversation_id.as_str(), last.status),
            ("c22", TaskStatus::Failed)
        );
        assert_eq!(
            saved
                .runs
                .iter()
                .filter(|r| r.conversation_id == "c22")
                .count(),
            1
        );
    }
}
