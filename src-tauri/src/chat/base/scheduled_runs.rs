//! The scheduled runs going on now, and those paused for the person's approval (R6.19). A
//! `ChatState` part: `run_task` adds a run when it starts and removes it when it ends; the
//! approval card (`approval.rs`) marks it paused while it waits, with the card's request id.
//!
//! **Answering a paused run from elsewhere** (R6.21, the messenger): take a [`PausedRun`] from
//! [`ScheduledRuns::paused`] and call `PendingApprovals::respond(request_id,
//! Some(conversation_id), decision)`. The run resumes exactly as if the card had been answered,
//! and the activity log records the decision. Every change of the paused list is announced to
//! the window as [`CHANGED`]. Nothing here survives the app closing: a paused turn ends with the
//! process.
//!
//! In the bottom layer because the approval card consults it; it holds data only, plus the
//! sleep inhibitor a run may ask for (`support::keep_awake`).

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;

use chrono::{DateTime, Utc};
use serde::Serialize;

use crate::support::keep_awake::KeepAwake;

/// The event the window hears when a run pauses, resumes or ends.
pub(crate) const CHANGED: &str = "chat://scheduled-runs";

/// A scheduled run about to start.
#[derive(Debug, Clone)]
pub(crate) struct ScheduledRun {
    pub task_id: String,
    pub title: String,
    /// How long an approval may wait: `Some` when the run pauses for approval, `None` when its
    /// calls that need approval are refused.
    pub wait: Option<Duration>,
    /// Hold a sleep inhibitor while it works.
    pub keep_awake: bool,
}

/// A run waiting for the person, as the page and other ways to answer see it.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct PausedRun {
    pub task_id: String,
    pub title: String,
    /// The chat where the run, and its approval card, are.
    pub conversation_id: String,
    /// The card's request, for `PendingApprovals::respond`.
    pub request_id: String,
    /// The tool the run asks to use.
    pub tool: String,
    pub since: DateTime<Utc>,
    /// When the run ends as timed out if nobody answers.
    pub until: DateTime<Utc>,
}

/// How a run ended, as far as pausing goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ended {
    /// It finished (or failed) on its own, answered or never paused.
    Finished,
    /// It paused and nobody answered within its wait.
    TimedOut,
}

/// A paused run's title and wait, for the card and its notification.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Pause {
    pub title: String,
    pub wait: Duration,
}

#[derive(Default)]
struct Active {
    run: Option<ScheduledRun>,
    conversation: Option<String>,
    paused: Option<PausedRun>,
    timed_out: bool,
    awake: Option<KeepAwake>,
}

/// The scheduled runs going on now, by task.
#[derive(Default)]
pub struct ScheduledRuns {
    runs: Mutex<HashMap<String, Active>>,
}

impl ScheduledRuns {
    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, Active>> {
        self.runs.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// A run of `run.task_id` starts; `false` when one is still going (the new one is not
    /// started, so a long pause never piles up runs).
    pub(crate) fn begin(&self, run: ScheduledRun) -> bool {
        let awake = run.keep_awake.then(|| awake_for(&run.title)).flatten();
        let mut runs = self.lock();
        if runs.contains_key(&run.task_id) {
            return false;
        }
        runs.insert(
            run.task_id.clone(),
            Active {
                run: Some(run),
                awake,
                ..Active::default()
            },
        );
        true
    }

    /// The chat a run works in, once it has one.
    pub(crate) fn attach(&self, task: &str, conversation: &str) {
        if let Some(active) = self.lock().get_mut(task) {
            active.conversation = Some(conversation.to_string());
        }
    }

    pub(crate) fn attached(&self, conversation: &str) -> bool {
        self.lock()
            .values()
            .any(|r| r.conversation.as_deref() == Some(conversation))
    }

    /// The run of `task` ended: whether it timed out waiting for an answer.
    pub(crate) fn end(&self, task: &str) -> Ended {
        match self.lock().remove(task) {
            Some(active) if active.timed_out => Ended::TimedOut,
            _ => Ended::Finished,
        }
    }

    /// Whether the run of `task` timed out waiting for an answer, leaving it going.
    pub(crate) fn timed_out(&self, task: &str) -> bool {
        self.lock().get(task).is_some_and(|a| a.timed_out)
    }

    /// Whether a run of `task` is going (paused or not).
    pub(crate) fn is_running(&self, task: &str) -> bool {
        self.lock().contains_key(task)
    }

    /// The run in `conversation`, when it pauses for approval: its title and wait.
    pub(crate) fn pauses(&self, conversation: &str) -> Option<Pause> {
        let runs = self.lock();
        let active = runs
            .values()
            .find(|a| a.conversation.as_deref() == Some(conversation))?;
        let run = active.run.as_ref()?;
        Some(Pause {
            title: run.title.clone(),
            wait: run.wait?,
        })
    }

    /// The runs waiting for the person now, oldest first.
    pub(crate) fn paused(&self) -> Vec<PausedRun> {
        let mut out: Vec<PausedRun> = self
            .lock()
            .values()
            .filter_map(|a| a.paused.clone())
            .collect();
        out.sort_by_key(|p| p.since);
        out
    }

    /// The run in `conversation` waits for the answer to `request_id` about `tool`, from `now`
    /// for `wait`. Its sleep inhibitor is let go meanwhile.
    pub(crate) fn pause(
        &self,
        conversation: &str,
        request_id: &str,
        tool: &str,
        now: DateTime<Utc>,
        wait: Duration,
    ) {
        let mut runs = self.lock();
        let Some((task, active)) = runs
            .iter_mut()
            .find(|(_, a)| a.conversation.as_deref() == Some(conversation))
        else {
            return;
        };
        active.awake = None;
        active.paused = Some(PausedRun {
            task_id: task.clone(),
            title: active
                .run
                .as_ref()
                .map(|r| r.title.clone())
                .unwrap_or_default(),
            conversation_id: conversation.to_string(),
            request_id: request_id.to_string(),
            tool: tool.to_string(),
            since: now,
            until: now + chrono::Duration::from_std(wait).unwrap_or(chrono::Duration::MAX),
        });
    }

    /// The run in `conversation` got its answer, or `timed_out` waiting for one.
    pub(crate) fn resume(
        &self,
        conversation: &str,
        request_id: &str,
        timed_out: bool,
        turn: Option<&tokio::sync::watch::Sender<bool>>,
    ) {
        let keep_awake = {
            let mut runs = self.lock();
            let Some(active) = runs
                .values_mut()
                .find(|a| a.conversation.as_deref() == Some(conversation))
            else {
                return;
            };
            // A later card may have replaced this one during cancellation.
            if active
                .paused
                .as_ref()
                .is_none_or(|p| p.request_id != request_id)
            {
                return;
            }
            active.paused = None;
            active.timed_out |= timed_out;
            // Signal the original turn before another card can replace this pause.
            if timed_out {
                if let Some(turn) = turn {
                    let _ = turn.send(true);
                }
            }
            active
                .run
                .as_ref()
                .filter(|r| r.keep_awake && !timed_out)
                .map(|r| r.title.clone())
        };
        // Taken outside the lock: asking the system can take a moment.
        if let Some(awake) = keep_awake.and_then(|title| awake_for(&title)) {
            if let Some(active) = self
                .lock()
                .values_mut()
                .find(|a| a.conversation.as_deref() == Some(conversation) && a.paused.is_none())
            {
                active.awake = Some(awake);
            }
        }
    }
}

fn awake_for(title: &str) -> Option<KeepAwake> {
    KeepAwake::acquire(&format!("Scheduled task “{title}” is running"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(task: &str, wait: Option<Duration>) -> ScheduledRun {
        ScheduledRun {
            task_id: task.into(),
            title: "Brief".into(),
            wait,
            keep_awake: false,
        }
    }

    #[test]
    fn one_run_per_task_and_only_pausing_runs_pause() {
        let runs = ScheduledRuns::default();
        assert!(runs.begin(run("t1", Some(Duration::from_secs(60)))));
        assert!(!runs.begin(run("t1", None)), "a second run of t1 waits");
        assert!(runs.is_running("t1"));
        assert_eq!(runs.pauses("c1"), None, "no chat yet");
        runs.attach("t1", "c1");
        assert_eq!(
            runs.pauses("c1").map(|p| p.wait),
            Some(Duration::from_secs(60))
        );
        assert!(runs.begin(run("t2", None)));
        runs.attach("t2", "c2");
        assert_eq!(runs.pauses("c2"), None, "a refusing run never pauses");
        assert_eq!(runs.end("t1"), Ended::Finished);
        assert!(!runs.is_running("t1"));
        assert_eq!(runs.end("t1"), Ended::Finished, "ending twice is harmless");
    }

    #[test]
    fn a_pause_lists_the_request_until_answered() {
        let runs = ScheduledRuns::default();
        runs.begin(run("t1", Some(Duration::from_secs(3600))));
        runs.attach("t1", "c1");
        let now = Utc::now();
        runs.pause(
            "c1",
            "approval-7",
            "filesystem__write",
            now,
            Duration::from_secs(3600),
        );
        let paused = runs.paused();
        assert_eq!(paused.len(), 1);
        assert_eq!(paused[0].request_id, "approval-7");
        assert_eq!(paused[0].conversation_id, "c1");
        assert_eq!(paused[0].until, now + chrono::Duration::hours(1));
        runs.resume("c1", "approval-6", true, None);
        assert_eq!(runs.paused()[0].request_id, "approval-7");
        runs.resume("c1", "approval-7", false, None);
        assert!(runs.paused().is_empty());
        assert_eq!(runs.end("t1"), Ended::Finished);
    }
}
