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
//! The turn that a message from Telegram, Slack or Discord starts is kept here too while it goes
//! ([`ScheduledRuns::begin_message`]): nobody watches it either. It is no task's run.
//!
//! In the bottom layer because the approval card consults it; it holds data only, plus the
//! sleep inhibitor a run may ask for (`support::keep_awake`).

use std::collections::{BTreeSet, HashMap};
use std::sync::Mutex;
use std::time::Duration;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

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

/// What a run did not do because it would have asked and nobody could answer: once in the run's
/// result, in the app's words. What cannot be done another way comes first.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum StepLeftOut {
    Publish,
    Pay,
    /// A payment on a website, before which a run that acts there by itself stops.
    WebsitePayment,
    /// Send or act on a website, where the person chose to be asked every time.
    Send,
    /// Send, where the person did not let the run do that by itself.
    #[serde(alias = "sendWithoutChanges")]
    SendNotAllowed,
    Service,
    /// Open a page that its instructions name, which the person did not save in the editor.
    PageNotSaved,
    /// A step that could send what the run had read from outside.
    AfterReading,
    /// A change to a file, after reading from outside; the text may be in a document instead.
    FileAfterReading,
    Delete,
    Protected,
    Website,
    Isolation,
    Changes,
    AskFirst,
    Unclear,
}

/// How the model is told of a file that was not written for [`StepLeftOut::FileAfterReading`]. The
/// end of the run knows by these words which failed step a document can stand in for.
pub(crate) const FILE_NOT_WRITTEN: &str = "The file was not written: the chat has read content \
    from outside, so a change to a file needs the user's approval, and nobody is watching this run \
    to give it.";

impl StepLeftOut {
    /// Whether the run was to reach something outside this computer, which no other step of it
    /// can have done instead.
    pub(crate) fn outward(self) -> bool {
        self <= Self::AfterReading
    }

    /// What was not done, why, and what the person can do. `activity-model.ts` says the same.
    #[rustfmt::skip]
    pub(crate) fn text(self, ui_text: &impl Fn(&str) -> String) -> String {
        match self {
            Self::Publish => ui_text("It did not publish your work: a routine may not do that by itself. Choose “Pause and notify me” in the routine to approve it while it runs."),
            Self::Pay => ui_text("It did not pay or buy anything: a routine may not do that by itself. Choose “Pause and notify me” in the routine to approve it while it runs."),
            Self::WebsitePayment => ui_text("It stopped before a payment on a website. Do that step yourself."),
            Self::Send => ui_text("It did not send something or act on a website: you chose to be asked every time. Choose “Pause and notify me” in the routine to approve it while it runs."),
            Self::SendNotAllowed => ui_text("It did not send something: this routine may not do that by itself. Turn on “Send messages and act on websites” in the routine to let it."),
            Self::Service => ui_text("It did not change a connected service: a routine may not do that by itself. Choose “Pause and notify me” in the routine to approve it while it runs."),
            Self::Delete => ui_text("It did not delete something: a routine may not do that by itself. Choose “Pause and notify me” in the routine to approve it while it runs."),
            Self::AfterReading => ui_text("It did not do a step that asks first once the run has read outside content. Choose “Pause and notify me” in the routine to approve it while it runs."),
            Self::PageNotSaved => ui_text("It did not open a page that its instructions name, because you have not saved them yourself. Open the routine, check its instructions and save it."),
            Self::FileAfterReading => ui_text("It did not change a file, because it had read pages or messages and nobody was there to approve it. If it saved the text as a document in Cortex, its answer says which. Choose “Pause and notify me” in the routine to approve it while it runs."),
            Self::Protected => ui_text("It did not do a step that always asks first. Choose “Pause and notify me” in the routine to approve it while it runs."),
            Self::Website => ui_text("It did not act on a website: this routine may not do that by itself. Turn on “Send messages and act on websites” in the routine to let it."),
            Self::Isolation => ui_text("It did not run a command on this computer without isolation: a routine may not do that by itself. Choose “Pause and notify me” in the routine to approve it while it runs."),
            Self::Changes => ui_text("It did not change files or run a command: this routine may not make changes. Turn on “Allow changes” in the routine to let it."),
            Self::AskFirst => ui_text("It did not use a tool that its agent asks about first. Choose “Pause and notify me” in the routine to approve it while it runs."),
            Self::Unclear => ui_text("It did not use a tool, because Cortex cannot tell what it does. Choose “Pause and notify me” in the routine to approve it while it runs."),
        }
    }

    /// The same, in the reply to a message from a messenger. `fresh`: what the person sends there
    /// to start a new chat.
    #[rustfmt::skip]
    pub(crate) fn reply(self, fresh: &str, ui_text: &impl Fn(&str) -> String) -> String {
        match self {
            Self::SendNotAllowed => ui_text("Cortex did not send something: you did not allow that from here. In Cortex, open Connections and turn on “Send messages and act on websites” for this messenger."),
            Self::Website => ui_text("Cortex did not act on a website: you did not allow that from here. In Cortex, open Connections and turn on “Send messages and act on websites” for this messenger."),
            Self::Changes => ui_text("Cortex did not change files or run a command: you did not allow that from here. In Cortex, open Connections and turn on “Allow changes” for this messenger."),
            Self::PageNotSaved | Self::AfterReading | Self::FileAfterReading => ui_text("Cortex did not do a step, because this chat has read content from outside, such as a web page or a message. Send {0} to start a chat that has read nothing, or ask for it in Cortex.").replace("{0}", fresh),
            Self::Send => ui_text("Cortex did not send something or act on a website: you chose to be asked every time. Ask for it in Cortex, where you can approve it."),
            Self::WebsitePayment => ui_text("Cortex stopped before a payment on a website. Do that step yourself."),
            Self::Publish | Self::Pay | Self::Service | Self::Delete | Self::Protected | Self::Isolation | Self::AskFirst | Self::Unclear => ui_text("Cortex did not do a step that asks you first. Ask for it in Cortex, where you can approve it."),
        }
    }
}

#[derive(Default)]
struct Active {
    run: Option<ScheduledRun>,
    conversation: Option<String>,
    /// The cards that wait: its workers can have one each at the same time.
    paused: Vec<PausedRun>,
    timed_out: bool,
    left_out: BTreeSet<StepLeftOut>,
    awake: Option<KeepAwake>,
    /// Set when a messenger's message started it: what the person let that messenger do.
    message: Option<Message>,
    /// How long a step that sends or acts on a website waits in a run that asks about no other.
    holds: Option<Duration>,
}

/// What the person lets a messenger's messages do, as it was when this one arrived.
#[derive(Debug, Clone, Default)]
pub(crate) struct Message {
    /// "Send messages and act on websites".
    pub act_outside: bool,
    /// The messenger's chat it came from, where a step that asks may wait for the person's answer;
    /// `None` leaves such a step out.
    pub ask_in: Option<String>,
}

/// How a messenger's turn ended.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct MessageEnd {
    /// What it left out, each once.
    pub left_out: Vec<StepLeftOut>,
    /// It asked, and nobody answered in time.
    pub timed_out: bool,
}

/// The key of a messenger's turn among the tasks.
fn message_key(conversation: &str) -> String {
    format!("messenger:{conversation}")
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

    /// The run of `task` holds a step that sends or acts on a website for `wait`: its person has
    /// not said yet whether it may do that by itself.
    pub(crate) fn hold(&self, task: &str, wait: Duration) {
        if let Some(active) = self.lock().get_mut(task) {
            active.holds = Some(wait);
        }
    }

    /// The chat a run works in, once it has one.
    pub(crate) fn attach(&self, task: &str, conversation: &str) {
        if let Some(active) = self.lock().get_mut(task) {
            active.conversation = Some(conversation.to_string());
        }
    }

    /// The turn of `conversation` answers a message from a messenger.
    pub(crate) fn begin_message(&self, conversation: &str, message: Message) {
        self.lock().insert(
            message_key(conversation),
            Active {
                conversation: Some(conversation.to_string()),
                message: Some(message),
                ..Active::default()
            },
        );
    }

    /// That turn ended.
    pub(crate) fn end_message(&self, conversation: &str) -> MessageEnd {
        let ended = self.lock().remove(&message_key(conversation));
        ended.map_or_else(MessageEnd::default, |turn| MessageEnd {
            left_out: turn.left_out.into_iter().collect(),
            timed_out: turn.timed_out,
        })
    }

    /// What the messenger whose message `conversation` answers may do, when it does.
    pub(crate) fn message(&self, conversation: &str) -> Option<Message> {
        self.lock().get(&message_key(conversation))?.message.clone()
    }

    /// The task whose run works in `conversation`.
    pub(crate) fn task_in(&self, conversation: &str) -> Option<String> {
        self.lock()
            .iter()
            .find(|(_, r)| r.message.is_none() && r.conversation.as_deref() == Some(conversation))
            .map(|(task, _)| task.clone())
    }

    /// Whether a routine or a messenger works in `conversation` now, with nobody at the chat.
    pub(crate) fn unattended(&self, conversation: &str) -> bool {
        self.attached(conversation) || self.message(conversation).is_some()
    }

    pub(crate) fn attached(&self, conversation: &str) -> bool {
        self.task_in(conversation).is_some()
    }

    /// The run in `conversation`, when it is one, did not do `step`.
    pub(crate) fn leave_out(&self, conversation: &str, step: StepLeftOut) {
        let mut runs = self.lock();
        let run = runs
            .values_mut()
            .find(|a| a.conversation.as_deref() == Some(conversation));
        if let Some(active) = run {
            active.left_out.insert(step);
        }
    }

    /// What the run of `task` has left out so far, each once.
    pub(crate) fn left_out(&self, task: &str) -> Vec<StepLeftOut> {
        let runs = self.lock();
        let steps = runs.get(task).map(|a| a.left_out.iter().copied());
        steps.into_iter().flatten().collect()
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

    /// The run in `conversation`, when it waits for the person at a step at least: its title and
    /// wait. A messenger's turn that may ask there waits as long as a card in the app.
    pub(crate) fn pauses(&self, conversation: &str) -> Option<Pause> {
        let runs = self.lock();
        let active = runs
            .values()
            .find(|a| a.conversation.as_deref() == Some(conversation))?;
        if let Some(message) = &active.message {
            message.ask_in.as_ref()?;
            return Some(Pause {
                title: String::new(),
                wait: crate::chat::approval::APPROVAL_WAIT,
            });
        }
        let run = active.run.as_ref()?;
        Some(Pause {
            title: run.title.clone(),
            wait: run.wait.or(active.holds)?,
        })
    }

    /// Whether every step that asks waits for the person in `conversation`.
    pub(crate) fn waits(&self, conversation: &str) -> bool {
        self.lock()
            .values()
            .find(|a| a.conversation.as_deref() == Some(conversation))
            .is_some_and(|a| match (&a.run, &a.message) {
                (Some(run), _) => run.wait.is_some(),
                (None, message) => message.as_ref().is_some_and(|m| m.ask_in.is_some()),
            })
    }

    /// The runs waiting for the person now, oldest first.
    pub(crate) fn paused(&self) -> Vec<PausedRun> {
        let mut out: Vec<PausedRun> = self
            .lock()
            .values()
            .flat_map(|a| a.paused.clone())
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
        active.paused.push(PausedRun {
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
            let cards = active.paused.len();
            active.paused.retain(|p| p.request_id != request_id);
            // Another of its cards still waits, also after this one's time ran out.
            if active.paused.len() == cards || !active.paused.is_empty() {
                return;
            }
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
                .find(|a| a.conversation.as_deref() == Some(conversation) && a.paused.is_empty())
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

    /// Two workers of one run can ask at the same time: both cards can be answered from the list.
    #[test]
    fn a_run_waits_until_each_of_its_cards_is_answered() {
        let runs = ScheduledRuns::default();
        runs.begin(run("t1", Some(Duration::from_secs(3600))));
        runs.attach("t1", "c1");
        let ask = |request: &str, seconds: i64| {
            let at = Utc::now() + chrono::Duration::seconds(seconds);
            runs.pause("c1", request, "bash__run", at, Duration::from_secs(3600));
        };
        let waiting = || -> Vec<String> {
            let paused = runs.paused().into_iter();
            paused.map(|p| p.request_id).collect()
        };
        ask("first", 0);
        ask("second", 1);
        assert_eq!(waiting(), ["first", "second"]);
        runs.resume("c1", "second", false, None);
        assert_eq!(waiting(), ["first"]);
        runs.resume("c1", "first", false, None);
        assert!(waiting().is_empty());
    }

    #[test]
    fn what_a_run_left_out_is_kept_once_until_it_ends() {
        let runs = ScheduledRuns::default();
        runs.begin(run("t1", None));
        runs.attach("t1", "c1");
        for step in [
            StepLeftOut::Changes,
            StepLeftOut::Publish,
            StepLeftOut::Changes,
        ] {
            runs.leave_out("c1", step);
        }
        runs.leave_out("another chat", StepLeftOut::Pay);
        assert_eq!(
            runs.left_out("t1"),
            [StepLeftOut::Publish, StepLeftOut::Changes]
        );
        runs.end("t1");
        assert!(runs.left_out("t1").is_empty());
        assert!(StepLeftOut::AfterReading.outward() && !StepLeftOut::Delete.outward());
    }

    #[test]
    fn a_messengers_turn_is_no_tasks_run() {
        let runs = ScheduledRuns::default();
        let message = Message {
            act_outside: true,
            ..Message::default()
        };
        runs.begin_message("c1", message.clone());
        assert!(runs.message("c1").is_some_and(|m| m.act_outside));
        assert!(!runs.attached("c1") && runs.pauses("c1").is_none());
        runs.leave_out("c1", StepLeftOut::Website);
        assert_eq!(runs.end_message("c1").left_out, [StepLeftOut::Website]);
        assert!(runs.message("c1").is_none());
        assert_eq!(runs.end_message("c1"), MessageEnd::default());
        // One that may ask where it came from waits there, and says when nobody answered.
        let ask_in = Some("7".into());
        runs.begin_message("c1", Message { ask_in, ..message });
        let pause = runs.pauses("c1").unwrap();
        runs.pause("c1", "r1", "send_email", Utc::now(), pause.wait);
        assert!(!runs.attached("c1") && runs.paused().len() == 1);
        runs.resume("c1", "r1", true, None);
        assert!(runs.end_message("c1").timed_out && runs.paused().is_empty());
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
