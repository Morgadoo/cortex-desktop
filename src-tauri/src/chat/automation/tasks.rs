//! Scheduled tasks: a prompt the app runs on its own at set times.
//!
//! Each run starts a new conversation (marked unread, under the task's agent when it has one)
//! with the prompt as its first message, and posts a notification when it finishes. Runs are
//! unattended: questions get "use your best judgement", and a call that would ask for approval
//! pauses the run until the person answers (or is refused, as the task's policy says; R6.19).
//! Times are the user's local time. The scheduler wakes every 30 seconds while the app runs; a
//! run missed while the app was closed or the computer asleep happens at most once at the next
//! start, as the task's missed-run policy says (`tasks/policy.rs`).
//!
//! A task can also start on an event: new files in a folder (`NewFiles`). The folder's contents
//! are noted when the task is saved; each scheduler tick, files that appeared since and have not
//! changed for a few seconds start a run, with their names added to the prompt.

use crate::chat::error::ChatError;
use crate::support::settings_file::SettingsFile;
use std::path::Path;
use std::time::Duration;

use chrono::{DateTime, Datelike, NaiveDate, NaiveTime, TimeZone, Utc, Weekday};
use log::{info, warn};
use serde::{Deserialize, Serialize};
use tauri::AppHandle;

use crate::chat::store::valid_id;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, schemars::JsonSchema)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum Frequency {
    /// One run at a local date and time.
    #[serde(rename_all = "camelCase")]
    Once { date: String, time: String },
    #[serde(rename_all = "camelCase")]
    Daily { time: String },
    /// At `minute` past every hour that is a multiple of `every` (one of [`HOUR_STEPS`]), so
    /// "every 3 hours" is 0:00, 3:00, … 21:00 each day.
    #[serde(rename_all = "camelCase")]
    Hourly {
        every: u8,
        #[serde(default)]
        minute: u8,
    },
    /// `days`: 0 = Monday … 6 = Sunday.
    #[serde(rename_all = "camelCase")]
    Weekly { days: Vec<u8>, time: String },
    /// `day` of the month, clamped to the month's length.
    #[serde(rename_all = "camelCase")]
    Monthly { day: u8, time: String },
    /// Every year on `month` (1–12) and `day`, clamped to the month's length.
    #[serde(rename_all = "camelCase")]
    Yearly { month: u8, day: u8, time: String },
    /// Whenever new files appear in `folder`.
    #[serde(rename_all = "camelCase")]
    NewFiles { folder: String },
    /// Whenever an RSS or Atom feed at `url` has new items (checked every 10 minutes).
    #[serde(rename_all = "camelCase")]
    NewFeedItems { url: String },
    /// A five-field cron expression (minute hour day-of-month month day-of-week), in local time:
    /// `0 9 * * 1-5` is 9:00 on weekdays.
    #[serde(rename_all = "camelCase")]
    Cron { expression: String },
}

/// The next time a cron expression fires after `after`, in `zone`.
fn next_cron(
    expression: &str,
    after: DateTime<Utc>,
    zone: chrono_tz::Tz,
) -> Result<Option<DateTime<Utc>>, ChatError> {
    let fields = expression.split_whitespace().count();
    if fields != 5 {
        return Err(ChatError::Invalid(format!(
            "`{expression}` is not a five-field cron expression like `0 9 * * 1-5`."
        )));
    }
    let cron: croner::Cron = expression
        .parse()
        .map_err(|e| ChatError::Invalid(format!("`{expression}` is not a cron expression: {e}")))?;
    Ok(cron
        .find_next_occurrence(&after.with_timezone(&zone), false)
        .ok()
        .map(|at| at.with_timezone(&Utc)))
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub struct Task {
    pub id: String,
    pub title: String,
    pub prompt: String,
    pub frequency: Frequency,
    #[serde(default)]
    pub agent_id: Option<String>,
    /// `vendor/model`; the agent's, then the default model, when empty.
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default = "yes")]
    pub enabled: bool,
    /// Let the run make changes (write files, run commands) without asking.
    #[serde(default)]
    pub allow_changes: bool,
    /// Let the run send messages and act on websites without asking, whatever `allow_changes` says.
    /// `None`: its person has not answered, which counts as no. Only the routine's editor sets it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub act_outside: Option<bool>,
    /// Whether it did that by itself before `act_outside` existed, so its person is asked
    /// ([`Task::needs_choice`]). `None`: the app did not look yet. Only the app sets it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub act_outside_asked: Option<bool>,
    /// The person saved these instructions in the routine's editor, so an address in them is the
    /// person's. Only [`save_from_editor`] sets it: what a task given to [`save`] says is not read.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "typescript", ts(as = "Option<bool>", optional))]
    pub saved_by_person: bool,
    /// What a run cannot do anything without: it does not start while one of these is not
    /// connected. Chosen by the person or the assistant, never read from the routine's words.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(
        feature = "typescript",
        ts(as = "Option<Vec<crate::chat::agents::Connection>>", optional)
    )]
    pub connections: Vec<crate::chat::agents::Connection>,
    pub created_at: DateTime<Utc>,
    #[serde(default)]
    pub last_run: Option<DateTime<Utc>>,
    #[serde(default)]
    pub last_conversation: Option<String>,
    /// `ok`, `failed` or `running`.
    #[serde(default)]
    pub last_status: Option<TaskStatus>,
    #[serde(default)]
    pub next_run: Option<DateTime<Utc>>,
    /// `NewFiles` tasks: the files already in the folder, so only newer ones start a run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub seen: Option<Vec<String>>,
    /// Runs continue this conversation instead of starting a new one (a follow-up the user asked
    /// for in a chat: "check again tomorrow").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub reply_in: Option<String>,
    /// An address told when a run finishes (Open WebUI's webhooks): a JSON POST with the task
    /// and its status, and the answer of a verified run, for a script, a chat app or an automation
    /// service. Nothing about a private chat is posted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub webhook: Option<String>,
    /// The user's comments on the task (LobeHub's task comments): shown on it, and given to every
    /// run as standing notes, so a comment steers the next run without rewriting the prompt.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "typescript", ts(as = "Option<Vec<Comment>>", optional))]
    pub comments: Vec<Comment>,
    /// Missed runs, approvals, the wait and keeping awake (R6.19); defaults when absent.
    #[serde(default)]
    #[cfg_attr(feature = "typescript", ts(as = "Option<RunPolicy>", optional))]
    pub policy: RunPolicy,
    /// Its recent runs, newest last, with why each failed (U2-09).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "typescript", ts(as = "Option<Vec<TaskRun>>", optional))]
    pub runs: Vec<TaskRun>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub struct Comment {
    pub at: DateTime<Utc>,
    pub text: String,
}

/// The prompt a run gets: the task's, with the user's comments as notes.
pub(in crate::chat) fn run_prompt(task: &Task) -> String {
    // Older wizard tasks may still contain the sentence asking for the routine.
    let prompt = regex::Regex::new(r"(?i)^\s*(?:(?:cria(?:-me)?|criar|create|make|set up|crea|crée|erstelle|أنشئ)\s+)(?:(?:uma?|an?|un[ae]?|eine[n]?)\s+)?(?:rotina|agente|routine|agent|rutina|agenten|روتين|وكيلا)\s*(?:que|para|to|that|qui|pour|der|um|ل|:|—)\s+")
        .expect("routine creation prefix").replace(&task.prompt, "");
    if task.comments.is_empty() {
        return prompt.into_owned();
    }
    let notes: Vec<String> = task
        .comments
        .iter()
        .map(|c| format!("- ({}) {}", c.at.format("%Y-%m-%d"), c.text))
        .collect();
    format!(
        "{}\n\nThe user's notes on this task, to follow (newest last):\n{}",
        prompt,
        notes.join("\n")
    )
}

/// Adds a comment to a task; `None` text removes the comment at `remove`.
pub(crate) fn comment(
    config_dir: &Path,
    id: &str,
    text: Option<&str>,
    remove: Option<usize>,
) -> Result<Vec<Task>, ChatError> {
    let mut tasks = load(config_dir);
    let task = tasks
        .iter_mut()
        .find(|t| t.id == id)
        .ok_or_else(|| ChatError::Invalid("No such task.".into()))?;
    match (text.map(str::trim).filter(|t| !t.is_empty()), remove) {
        (Some(t), _) => task.comments.push(Comment {
            at: Utc::now(),
            text: crate::support::text::clip(t, 2_000),
        }),
        (None, Some(i)) if i < task.comments.len() => {
            task.comments.remove(i);
        }
        _ => return Err(ChatError::Invalid("Write a comment.".into())),
    }
    store(config_dir, &tasks)?;
    Ok(tasks)
}

/// How a task's latest run went, as saved in `tasks.json` and shown on the Tasks page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub enum TaskStatus {
    Running,
    Ok,
    Failed,
    /// Its time passed while the computer was off or asleep, and its policy did not recover it.
    Skipped,
    /// It paused for approval and nobody answered within its wait.
    #[serde(rename = "timed_out")]
    TimedOut,
    /// A value this version does not know, from an older or newer one: shown as no status.
    #[serde(other)]
    Unknown,
}

/// What stands between a task's own prompt and the input that a program gave its run.
const GIVEN: &str = "\n\nThis run was started from outside the app with this input:\n";

impl Task {
    /// Adds the `input` with which a program starts this run through the local API.
    pub(in crate::chat) fn add_input(&mut self, input: &str) {
        self.prompt.push_str(GIVEN);
        self.prompt
            .push_str(&crate::chat::storage::uploads::quoted(input));
    }

    /// Whether [`add_input`](Self::add_input) gave this run anything.
    pub(in crate::chat) fn has_input(&self) -> bool {
        self.prompt.contains(GIVEN)
    }
}

impl TaskStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Ok => "ok",
            Self::Failed => "failed",
            Self::Skipped => "skipped",
            Self::TimedOut => "timed_out",
            Self::Unknown => "unknown",
        }
    }
}

fn yes() -> bool {
    true
}

pub(in crate::chat) fn weekday_index(name: &str) -> Option<u8> {
    let w: Weekday = name.trim().parse().ok()?;
    Some(w.num_days_from_monday() as u8)
}

const TASKS_FILE: SettingsFile<Vec<Task>> = SettingsFile::sealed("chat/tasks.json");

pub(crate) fn load(config_dir: &Path) -> Vec<Task> {
    TASKS_FILE.load(config_dir)
}

/// Task `id` as the file has it now; `None` once it was deleted.
pub(crate) fn saved(config_dir: &Path, id: &str) -> Option<Task> {
    use crate::support::settings_file::{read_json, Storage};
    let file = TASKS_FILE.path(config_dir);
    once_read(id, || read_json(&file, Storage::Sealed).ok().flatten())
}

/// A file that is not there or cannot be read may be being replaced, so it is read again before its
/// tasks count as gone.
fn once_read(id: &str, mut read: impl FnMut() -> Option<Vec<Task>>) -> Option<Task> {
    for wait in [0, 20, 100] {
        std::thread::sleep(std::time::Duration::from_millis(wait));
        if let Some(tasks) = read() {
            return tasks.into_iter().find(|t| t.id == id);
        }
    }
    None
}

fn store(config_dir: &Path, tasks: &[Task]) -> Result<(), ChatError> {
    TASKS_FILE
        .save(config_dir, tasks)
        .map_err(String::from)
        .map_err(ChatError::Invalid)
}

/// A planned run, for the calendar.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Occurrence {
    pub task_id: String,
    pub at: DateTime<Utc>,
}

/// The planned runs of enabled tasks between `from` and `to`, in time order. Tasks started by
/// files have none.
pub(crate) fn occurrences(
    tasks: &[Task],
    from: DateTime<Utc>,
    to: DateTime<Utc>,
) -> Vec<Occurrence> {
    let mut out = Vec::new();
    for task in tasks.iter().filter(|t| t.enabled) {
        // Runs still to come: from now on, never before.
        let mut after = from.max(Utc::now()) - chrono::Duration::seconds(1);
        for _ in 0..400 {
            match next_run(&task.frequency, after) {
                Ok(Some(at)) if at <= to => {
                    out.push(Occurrence {
                        task_id: task.id.clone(),
                        at,
                    });
                    after = at;
                }
                _ => break,
            }
        }
    }
    out.sort_by_key(|o| o.at);
    out
}

/// Refuses a watched folder the user did not choose in the folder picker: the task's runs may read
/// it, so the page cannot name one of its own. The task keeps the folder's real place. One saved
/// again with the folder it had passes.
pub(crate) fn check_watched_folder(
    config_dir: &Path,
    task: &mut Task,
    chosen: &crate::chat::code::PickedFolders,
) -> Result<(), ChatError> {
    let unchanged = load(config_dir)
        .iter()
        .any(|saved| saved.id == task.id && saved.frequency == task.frequency);
    if let Frequency::NewFiles { folder } = &mut task.frequency {
        if !unchanged {
            *folder = crate::chat::code::picked(chosen, folder)?;
        }
    }
    Ok(())
}

/// Saves a task, validating it and computing its next run. Instructions that changed are no longer
/// the person's.
pub(crate) fn save(config_dir: &Path, task: Task) -> Result<Vec<Task>, ChatError> {
    save_as(config_dir, task, false)
}

/// Saves a task as the person left it in the routine's editor.
pub(crate) fn save_from_editor(config_dir: &Path, task: Task) -> Result<Vec<Task>, ChatError> {
    save_as(config_dir, task, true)
}

fn save_as(config_dir: &Path, mut task: Task, by_person: bool) -> Result<Vec<Task>, ChatError> {
    if !valid_id(&task.id) {
        return Err(ChatError::Invalid("invalid task id".into()));
    }
    if task.title.trim().is_empty() || task.prompt.trim().is_empty() {
        return Err(ChatError::Invalid(
            "A task needs a title and a prompt.".into(),
        ));
    }
    task.next_run = if task.enabled {
        next_run(&task.frequency, Utc::now())?
    } else {
        None
    };
    if let Frequency::NewFeedItems { url } = &task.frequency {
        if !url::Url::parse(url).is_ok_and(|u| matches!(u.scheme(), "http" | "https")) {
            return Err(ChatError::Invalid(
                "Give the feed's web address (https://…).".into(),
            ));
        }
        let previous = load(config_dir).into_iter().find(|t| t.id == task.id);
        task.seen = previous
            .filter(|p| p.frequency == task.frequency)
            .and_then(|p| p.seen);
    } else if let Frequency::NewFiles { folder } = &task.frequency {
        if !Path::new(folder).is_dir() {
            return Err(ChatError::Invalid("Choose a folder that exists.".into()));
        }
        // The same folder keeps what was already seen; a changed one starts a fresh baseline.
        let previous = load(config_dir).into_iter().find(|t| t.id == task.id);
        task.seen = previous
            .filter(|p| p.frequency == task.frequency)
            .and_then(|p| p.seen);
    } else if task.enabled && task.next_run.is_none() && task.last_run.is_none() {
        return Err(ChatError::Invalid("That time has already passed.".into()));
    }
    let mut tasks = load(config_dir);
    let same = |t: &Task| t.id == task.id && t.saved_by_person && t.prompt == task.prompt;
    task.saved_by_person = by_person || tasks.iter().any(same);
    match tasks.iter_mut().find(|t| t.id == task.id) {
        Some(existing) => {
            // The task as it was stays restorable, like the rest of what can act on its own.
            crate::chat::versions::keep(config_dir, "tasks", &task.id, &*existing, &task)?;
            // Its runs are the app's record, whatever the editor sent back.
            task.runs = std::mem::take(&mut existing.runs);
            // An answer stays: pausing a routine, or an older version of it, says nothing new.
            task.act_outside = task.act_outside.or(existing.act_outside);
            task.act_outside_asked = existing.act_outside_asked;
            *existing = task;
        }
        None => {
            // It has never run, so it did nothing by itself.
            task.act_outside_asked = Some(false);
            tasks.push(task);
        }
    }
    store(config_dir, &tasks)?;
    Ok(tasks)
}

pub(crate) fn delete(config_dir: &Path, id: &str) -> Result<Vec<Task>, ChatError> {
    let mut tasks = load(config_dir);
    tasks.retain(|t| t.id != id);
    store(config_dir, &tasks)?;
    cortex_store::activity_days::forget(
        config_dir,
        |e| matches!(&e.source, cortex_store::activity_days::Source::Run {task: Some(task), ..} if task == id),
    );
    Ok(tasks)
}

/// Marks the due tasks as started and returns them; their next runs are computed from now, so
/// a task whose times passed while the computer was off runs at most once. A run found later
/// than [`MISSED_AFTER`] runs only if the task's missed-run policy recovers it.
pub(in crate::chat) fn take_due(config_dir: &Path, now: DateTime<Utc>) -> Vec<Task> {
    let mut tasks = load(config_dir);
    let mut due = Vec::new();
    let mut changed = false;
    for task in tasks.iter_mut() {
        let Some(at) = task.next_run.filter(|n| task.enabled && *n <= now) else {
            continue;
        };
        changed = true;
        task.next_run = next_run(&task.frequency, now).ok().flatten();
        if task.next_run.is_none() {
            // A one-off task is done once its time came.
            task.enabled = false;
        }
        if !task.policy.missed.recovers(now - at) {
            info!("missed run of task {} not recovered", task.title);
            task.last_status = Some(TaskStatus::Skipped);
            continue;
        }
        task.last_run = Some(now);
        task.last_status = Some(TaskStatus::Running);
        due.push(task.clone());
    }
    if changed {
        if let Err(e) = store(config_dir, &tasks) {
            warn!("could not save task state: {e}");
        }
    }
    due
}

/// "Run now": the task to start, marked running, its schedule untouched. Refused when no task
/// has `id`, or when `running` says a run of it is still going.
pub(in crate::chat::automation) fn start_now(
    config_dir: &Path,
    id: &str,
    running: impl Fn(&str) -> bool,
) -> Result<Task, ChatError> {
    let task = load(config_dir)
        .into_iter()
        .find(|t| t.id == id)
        .ok_or_else(|| ChatError::Invalid("No such task.".into()))?;
    if running(&task.id) {
        // Shown as is on the page, so in its language.
        let ui_text = crate::chat::ui_language::shown_text(config_dir);
        return Err(ChatError::Invalid(ui_text("This task is already running.")));
    }
    record(
        config_dir,
        id,
        task.last_conversation.as_deref().unwrap_or_default(),
        TaskStatus::Running,
    );
    Ok(task)
}

pub(crate) fn record(config_dir: &Path, id: &str, conversation_id: &str, status: TaskStatus) {
    let mut tasks = load(config_dir);
    if let Some(task) = tasks.iter_mut().find(|t| t.id == id) {
        task.last_conversation = Some(conversation_id.to_string());
        task.last_status = Some(status);
        let _ = store(config_dir, &tasks);
    }
}

pub(crate) mod feeds;
mod folders;
mod policy;
#[cfg(test)]
mod policy_tests;
mod run_end;
mod scheduler;
mod sent_before;
mod timing;
mod webhooks;
pub use feeds::*;
pub(in crate::chat) use folders::folder_refused;
pub(in crate::chat::automation) use folders::*;
pub use policy::*;
pub(in crate::chat) use run_end::{
    close_interrupted, finish_later, problem_of, record_end, record_invocation_end, report_status,
    with_left_out,
};
pub use run_end::{RunProblem, TaskRun};
pub use scheduler::*;
pub(in crate::chat) use timing::*;
pub(in crate::chat) use webhooks::*;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod timing_tests {
    use super::*;

    /// Time-based tasks are timed by the schedules engine (schedules.rs).
    #[test]
    fn tasks_and_schedules_share_one_timing_engine() {
        if iana_time_zone::get_timezone().is_err() {
            // In CI the runner has a time zone, so a skip there would hide a failure.
            assert!(
                std::env::var_os("CI").is_none(),
                "CI needs a time zone for this test"
            );
            return;
        }
        let after = Utc::now();
        for frequency in [
            Frequency::Daily {
                time: "09:30".into(),
            },
            Frequency::Weekly {
                days: vec![0, 4],
                time: "18:00".into(),
            },
            Frequency::Monthly {
                day: 15,
                time: "07:05".into(),
            },
        ] {
            assert!(calendar(&frequency, user_zone()).is_some(), "{frequency:?}");
            let next = next_run(&frequency, after).unwrap().unwrap();
            assert!(next > after);
            let local = next.with_timezone(&user_zone());
            match &frequency {
                Frequency::Daily { .. } => {
                    assert_eq!(local.format("%H:%M").to_string(), "09:30")
                }
                Frequency::Weekly { .. } => {
                    assert!(matches!(local.weekday(), Weekday::Mon | Weekday::Fri));
                    assert_eq!(local.format("%H:%M").to_string(), "18:00");
                }
                _ => assert_eq!(local.day(), 15),
            }
        }
        // The 31st runs on a short month's last day, so it keeps its own rule.
        assert!(calendar(
            &Frequency::Monthly {
                day: 31,
                time: "09:00".into()
            },
            user_zone()
        )
        .is_none());
    }
}
