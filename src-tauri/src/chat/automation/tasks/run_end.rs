//! How each recent run of a task ended, and why one failed (U2-09): kept on the task so the
//! Activity list and the run's report say "failed" with a reason the window translates, never
//! "done" for a run whose steps were refused or never ran.
//!
//! A run fails when it ends without an answer, when nobody approved its step in time, or when a
//! step failed and no later call of the same tool succeeded: a page that did not load followed by
//! one that did is the run working around it, a refused `run_code` with nothing after it is the
//! run not doing what it was asked.
//!
//! A run that stops before its turn (its chat could not be saved, or the chat it continues was
//! busy) fails as not started, and a run the app closed under fails as interrupted: the app
//! closes the runs still marked running when it starts ([`close_interrupted`]), since only one
//! instance runs tasks and none of the last one's runs can still be going (R6.23).

use std::path::Path;

use chrono::{DateTime, Utc};
use rig_core::completion::message::{AssistantContent, Message, ToolResultContent, UserContent};
use serde::{Deserialize, Serialize};

use super::{load, store, Task, TaskStatus};
use crate::chat::scheduled_runs::{StepLeftOut, FILE_NOT_WRITTEN};

/// How many runs a task remembers.
const KEPT: usize = 20;

/// Why a run did not finish cleanly.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, schemars::JsonSchema)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum RunProblem {
    MissingConnection {
        connection: crate::chat::agents::Connection,
    },
    Unverified {
        reason: crate::chat::code::Unverified,
    },
    /// It ended without an answer: the model failed, or the turn was stopped.
    NoAnswer,
    /// It paused for approval and nobody answered within its wait.
    TimedOut,
    /// It answered, but `count` steps failed and were not done again.
    StepsFailed { count: u32 },
    /// It did not do a step that would have asked, as nobody could answer (change
    /// `automatic-scope`). `failed`: nothing else in the run did it instead.
    LeftOut { step: StepLeftOut, failed: bool },
    /// There was no model to run it on.
    NoModel,
    /// It stopped before its turn: its chat could not be saved (a full disk), or the chat it
    /// continues was answering something else.
    NotStarted,
    /// The app closed while it ran; found when the app started again.
    Interrupted,
}

/// One run of a task, as it ended.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct TaskRun {
    /// The run's chat; empty for a run that failed before it had one.
    pub conversation_id: String,
    pub at: DateTime<Utc>,
    pub status: TaskStatus,
    /// Why it failed; `None` when it finished cleanly.
    #[serde(default)]
    pub problem: Option<RunProblem>,
    // The routine's durable invocation, not the live turn recorder's ID.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub run_id: Option<String>,
    /// Why it failed before the person continued it and it finished.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub first_problem: Option<RunProblem>,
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
    let failed = failed_steps(messages, false);
    (failed > 0).then(|| RunProblem::StepsFailed {
        count: u32::try_from(failed).unwrap_or(u32::MAX),
    })
}

/// How many calls failed and were not done again: a later success of the same tool clears them.
/// With `documents`, one of the canvas also clears a file that was not written for want of a yes,
/// and no other failure of a file's.
fn failed_steps(messages: &[Message], documents: bool) -> usize {
    let mut failed: Vec<(String, bool)> = Vec::new();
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
                let not_written = result.content.iter().any(
                    |c| matches!(c, ToolResultContent::Text(t) if t.text.starts_with(FILE_NOT_WRITTEN)),
                );
                failed.push((name, documents && not_written));
            } else {
                let document = name == crate::chat::tool_names::CANVAS;
                failed.retain(|(n, not_written)| *n != name && !(document && *not_written));
            }
        }
    }
    failed.len()
}

/// `problem`, or what the run `left_out` when that explains more: a step that failed because
/// nobody could approve it, or a run that finished without it.
pub(in crate::chat) fn with_left_out(
    problem: Option<RunProblem>,
    left_out: &[StepLeftOut],
    messages: &[Message],
) -> Option<RunProblem> {
    let Some(&step) = left_out.first() else {
        return problem;
    };
    let failed = match problem {
        None => step.outward(),
        // The text it could not write to a file is in a document.
        Some(RunProblem::StepsFailed { .. }) if step == StepLeftOut::FileAfterReading => {
            failed_steps(messages, true) > 0
        }
        Some(RunProblem::StepsFailed { .. }) => true,
        other => return other,
    };
    Some(RunProblem::LeftOut { step, failed })
}

/// The status a run with `problem` ends in.
fn status_of(problem: Option<&RunProblem>) -> TaskStatus {
    match problem {
        None => TaskStatus::Ok,
        // A missing test run is said in the report; the run did its work.
        Some(RunProblem::Unverified { reason }) if !reason.blocks() => TaskStatus::Ok,
        // So is a step it did without.
        Some(RunProblem::LeftOut { failed: false, .. }) => TaskStatus::Ok,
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
    record_invocation_end(config_dir, id, conversation_id, None, problem)
}

pub(crate) fn record_invocation_end(
    config_dir: &Path,
    id: &str,
    conversation_id: &str,
    run_id: Option<&str>,
    problem: Option<RunProblem>,
) -> TaskStatus {
    let status = status_of(problem.as_ref());
    let mut tasks = load(config_dir);
    if let Some(task) = tasks.iter_mut().find(|t| t.id == id) {
        task.last_conversation = Some(conversation_id.to_string());
        task.last_status = Some(status);
        // A run with no chat is kept too, as the one entry with an empty chat, so the window can
        // say why the latest such run failed.
        keep_run(task, conversation_id, run_id, status, problem);
        let _ = store(config_dir, &tasks);
    }
    status
}

/// Adds the run in `conversation_id` to `task`'s recent ones, replacing an entry of that chat.
fn keep_run(
    task: &mut Task,
    conversation_id: &str,
    run_id: Option<&str>,
    status: TaskStatus,
    problem: Option<RunProblem>,
) {
    task.runs.retain(|r| r.conversation_id != conversation_id);
    task.runs.push(TaskRun {
        run_id: run_id.map(str::to_owned),
        conversation_id: conversation_id.to_string(),
        at: Utc::now(),
        status,
        problem,
        first_problem: None,
    });
    let extra = task.runs.len().saturating_sub(KEPT);
    task.runs.drain(..extra);
}

/// The person continued the run in `conversation_id`, and `added` is what that put in its chat.
/// A failed run that now has an answer, with no failed step, is finished; it keeps why it failed
/// first.
pub(in crate::chat) fn finish_later(config_dir: &Path, conversation_id: &str, added: &[Message]) {
    let answered = matches!(added.last(), Some(Message::Assistant(last)) if last.content.iter().any(
        |part| matches!(part, AssistantContent::Text(t) if !t.text.trim().is_empty())
    ));
    let problem = problem_of(added, answered, false);
    if status_of(problem.as_ref()) != TaskStatus::Ok {
        return;
    }
    let mut tasks = load(config_dir);
    let mut changed = false;
    for task in &mut tasks {
        let Some(run) = task.runs.iter_mut().find(|r| {
            r.conversation_id == conversation_id
                && matches!(r.status, TaskStatus::Failed | TaskStatus::TimedOut)
        }) else {
            continue;
        };
        run.status = TaskStatus::Ok;
        run.first_problem = run.problem.take().or(run.first_problem.take());
        if task.last_conversation.as_deref() == Some(conversation_id) {
            task.last_status = Some(TaskStatus::Ok);
        }
        changed = true;
    }
    if changed {
        if let Err(e) = store(config_dir, &tasks) {
            log::warn!("could not mark the continued run finished: {e}");
        }
    }
}

/// At start, closes the runs the last session left marked running: the app closed (or stopped)
/// under them, so each is failed as [`RunProblem::Interrupted`], in its task and in the activity
/// log. Returns how many were closed.
pub(in crate::chat) fn close_interrupted(config_dir: &Path) -> usize {
    let mut tasks = load(config_dir);
    let mut closed = 0;
    for task in tasks
        .iter_mut()
        .filter(|t| t.last_status == Some(TaskStatus::Running))
    {
        let chat = task.last_conversation.clone().unwrap_or_default();
        task.last_status = Some(TaskStatus::Failed);
        keep_run(
            task,
            &chat,
            None,
            TaskStatus::Failed,
            Some(RunProblem::Interrupted),
        );
        crate::chat::audit::record(
            config_dir,
            crate::chat::audit::Entry {
                // By name, as a run's own entries are.
                agent: task.agent_id.as_deref().map(|id| {
                    crate::chat::agents::find(config_dir, id)
                        .map_or_else(|| id.to_string(), |a| a.name)
                }),
                run: Some(task.id.clone()),
                ..crate::chat::audit::Entry::new(
                    crate::chat::audit::Kind::AgentRun,
                    crate::chat::audit::Outcome::Failed,
                    &chat,
                    &task.title,
                )
            },
        );
        closed += 1;
    }
    if closed > 0 {
        if let Err(e) = store(config_dir, &tasks) {
            log::warn!("could not close the interrupted runs: {e}");
        }
    }
    closed
}

/// The run's report's status line (R6.8), in the interface's language (`ui_text`).
pub(in crate::chat) fn report_status(
    problem: Option<&RunProblem>,
    ui_text: &impl Fn(&str) -> String,
) -> String {
    match problem {
        None | Some(RunProblem::LeftOut { failed: false, .. }) => ui_text("Finished"),
        Some(RunProblem::LeftOut { step, .. }) => step.text(ui_text),
        Some(RunProblem::MissingConnection { connection }) => {
            use crate::chat::agents::Connection;
            ui_text(match connection {
                Connection::Email => "Email needs connecting",
                Connection::Calendar => "Calendar needs connecting",
                Connection::Files => "Files need connecting",
                Connection::Web => "Web needs connecting",
            })
        }
        Some(RunProblem::NoAnswer) => ui_text("Failed: it ended without an answer."),
        Some(RunProblem::Unverified { reason }) => reason.text(ui_text),
        Some(RunProblem::TimedOut) => ui_text("Failed: nobody approved its step in time."),
        Some(RunProblem::NoModel) => ui_text("Failed: there was no model to run it on."),
        Some(RunProblem::NotStarted) => {
            ui_text("Failed: it could not start. Try running it again.")
        }
        Some(RunProblem::Interrupted) => ui_text("Failed: the app closed while it ran."),
        // No count: the window's sentence for it is a plural, which `ui_text` does not read.
        Some(RunProblem::StepsFailed { .. }) => {
            ui_text("Failed: steps it needed could not run, and it did not do them another way.")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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

    /// A document has the text of a file that was not written for want of a yes. It stands in for
    /// no move, and for no file that failed for another reason.
    #[test]
    fn a_document_stands_in_only_for_a_file_that_nobody_could_approve() {
        let failed = |tool: &str, told: &str| {
            let mut step = step("1", tool, true);
            let Some(Message::User { content }) = step.last_mut() else {
                unreachable!()
            };
            let Some(UserContent::ToolResult(result)) = content.iter_mut().next() else {
                unreachable!()
            };
            result.content = vec![ToolResultContent::text(told)];
            step
        };
        let refused = format!("{FILE_NOT_WRITTEN} Save it in a document.");
        let not_written = || failed("filesystem__fs_write", &refused);
        let document = || step("2", "canvas", false);
        let moved = failed("filesystem__fs_move", "This call was not made.");
        let disk = failed("filesystem__fs_write", "No space left on device");
        let file = StepLeftOut::FileAfterReading;
        let after = StepLeftOut::AfterReading;
        for (messages, left_out, expected) in [
            (vec![not_written(), document()], vec![file], false),
            (vec![not_written()], vec![file], true),
            (vec![document(), not_written()], vec![file], true),
            (vec![moved.clone(), document()], vec![after], true),
            (
                vec![moved, not_written(), document()],
                vec![after, file],
                true,
            ),
            (vec![disk, not_written(), document()], vec![file], true),
        ] {
            let messages = messages.concat();
            let steps = problem_of(&messages, true, false);
            let Some(RunProblem::LeftOut { failed, .. }) =
                with_left_out(steps, &left_out, &messages)
            else {
                panic!("{left_out:?}")
            };
            assert_eq!(failed, expected, "{messages:?}");
        }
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
    fn routine_history_and_report_explain_unverified_answers() {
        let problem = RunProblem::Unverified {
            reason: crate::chat::code::Unverified::PseudoCall,
        };
        assert_ne!(status_of(Some(&problem)), TaskStatus::Ok);
        // A missing or unfinished test run is a note in the report, not a failed run.
        use crate::chat::code::Unverified::{CheckIncomplete, NoTest, TestsChanged, TestsFailed};
        for reason in [NoTest, TestsChanged, CheckIncomplete] {
            let noted = RunProblem::Unverified { reason };
            assert_eq!(status_of(Some(&noted)), TaskStatus::Ok);
        }
        let failing = RunProblem::Unverified {
            reason: TestsFailed,
        };
        assert_eq!(status_of(Some(&failing)), TaskStatus::Failed);
        assert_eq!(
            report_status(Some(&problem), &str::to_owned),
            "The assistant wrote a tool call as text."
        );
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
        assert!(last.run_id.is_none());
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
        for id in ["first", "second"] {
            record_invocation_end(dir.path(), "t1", "c22", Some(id), None);
            let recent = load(dir.path()).remove(0).runs;
            assert_eq!(recent.len(), KEPT);
            assert_eq!(recent.last().unwrap().run_id.as_deref(), Some(id));
        }
    }

    /// V1.4: "Continuar" that answers finishes the failed run; one that does not leaves it.
    #[test]
    fn a_continued_run_that_answers_is_finished_and_keeps_why_it_failed() {
        let dir = tempfile::tempdir().unwrap();
        let task: super::super::Task = serde_json::from_value(json!({
            "id": "t1", "title": "Brief", "prompt": "Brief me",
            "frequency": { "kind": "daily", "time": "08:00" },
            "createdAt": "2026-12-17T08:00:00Z"
        }))
        .unwrap();
        store(dir.path(), &[task]).unwrap();
        record_end(dir.path(), "t1", "c1", Some(RunProblem::NoAnswer));

        finish_later(dir.path(), "c1", &[]);
        finish_later(dir.path(), "c1", &step("1", "run_code", true));
        assert_eq!(load(dir.path())[0].last_status, Some(TaskStatus::Failed));

        let answer = Message::Assistant(AssistantMessage::new(vec![AssistantContent::text(
            "Here it is.",
        )]));
        finish_later(dir.path(), "c1", &[answer]);
        let saved = load(dir.path()).remove(0);
        assert_eq!(saved.last_status, Some(TaskStatus::Ok));
        assert_eq!(saved.runs[0].status, TaskStatus::Ok);
        assert_eq!(saved.runs[0].problem, None);
        assert_eq!(saved.runs[0].first_problem, Some(RunProblem::NoAnswer));
    }

    /// R6.23: at start, a run the last session left running ends failed as interrupted, with
    /// its chat when the run had one; a task not running is left alone.
    #[test]
    fn a_start_closes_the_runs_left_running() {
        let dir = tempfile::tempdir().unwrap();
        let task = |id: &str| -> super::super::Task {
            serde_json::from_value(json!({
                "id": id, "title": "Brief", "prompt": "Brief me",
                "frequency": { "kind": "daily", "time": "08:00" },
                "createdAt": "2026-12-17T08:00:00Z"
            }))
            .unwrap()
        };
        store(dir.path(), &[task("t1"), task("t2"), task("t3")]).unwrap();
        super::super::record(dir.path(), "t1", "run-1", TaskStatus::Running);
        super::super::record(dir.path(), "t2", "", TaskStatus::Running);
        record_end(dir.path(), "t3", "run-3", None);

        assert_eq!(close_interrupted(dir.path()), 2);
        let saved = load(dir.path());
        for (task, chat) in [(&saved[0], "run-1"), (&saved[1], "")] {
            assert_eq!(task.last_status, Some(TaskStatus::Failed));
            let run = task.runs.last().unwrap();
            assert_eq!(run.conversation_id, chat);
            assert_eq!(run.problem, Some(RunProblem::Interrupted));
        }
        assert_eq!(saved[2].last_status, Some(TaskStatus::Ok));
        let ends = crate::chat::audit::entries(dir.path(), None);
        assert_eq!(ends.len(), 2);
        assert!(ends
            .iter()
            .all(|e| e.outcome == crate::chat::audit::Outcome::Failed));
        // Nothing is left running: a second start closes nothing.
        assert_eq!(close_interrupted(dir.path()), 0);
        let english = |s: &str| s.to_string();
        assert_eq!(
            report_status(Some(&RunProblem::Interrupted), &english),
            "Failed: the app closed while it ran."
        );
    }
}
