//! A project's tasks and its next step (roadmap R4.9, UX audit U3-03 and U1-08): what there is to
//! do, whether it is done, an optional due day, an optional reminder that only notifies, and at
//! most one task the person chose as the next step. The person's own list, outside any project,
//! is the same thing with no project behind it. Cortex may add and complete tasks through its
//! tools, propose tasks that wait for the person, and suggest a next step; it never sets one.
//!
//! The operations here are pure, on a [`List`]; [`stored`] keeps each list as a `task-list`
//! artifact in the sealed store. [`overview`] is the read the "Hoje" screen and the Projects
//! page are built on.

pub mod stored;

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};

use crate::chat::decision_log::{same_text, Decision};
use crate::chat::error::ChatError;
use crate::support::text::clip;

/// Characters of a task's title, kept on one line.
const TITLE_CHARS: usize = 200;
/// Characters of a task's note.
const NOTE_CHARS: usize = 2_000;
/// Proposals that may wait for the person; more are dropped until some are handled.
const MAX_PROPOSED: usize = 30;
/// Declined proposals kept so they are not proposed again; the oldest go first.
const MAX_DECLINED: usize = 100;
/// A reminder shown this long after its time was missed (the app was closed), not just late by
/// a scheduler tick.
const LATE_AFTER_MINUTES: i64 = 5;

/// Where a task came from: a chat and, when known, the message.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct TaskSource {
    pub chat: String,
    pub title: String,
    pub message: Option<usize>,
}

/// Who wrote a task: the person, or Cortex in a chat.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum AddedBy {
    #[default]
    Person,
    Cortex {
        model: Option<String>,
    },
}

/// Where a task stands. Only `Open` and `Done` are the list.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(
    feature = "typescript",
    derive(ts_rs::TS),
    ts(export, rename = "ProjectTaskStatus")
)]
pub enum Status {
    /// Suggested by Cortex, waiting for the person.
    Proposed,
    #[default]
    Open,
    Done,
    /// A proposal the person turned down; never proposed again.
    Declined,
}

/// Whether the project is being worked on.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum ProjectState {
    #[default]
    Active,
    Paused,
    Done,
}

/// One task.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[cfg_attr(
    feature = "typescript",
    derive(ts_rs::TS),
    ts(export, rename = "ProjectTask")
)]
pub struct Task {
    /// Unique in its list.
    pub id: String,
    pub title: String,
    pub note: String,
    /// The day it is due, in the person's calendar.
    #[cfg_attr(feature = "typescript", ts(type = "string | null"))]
    pub due: Option<NaiveDate>,
    /// When to notify the person. Nothing else happens then.
    #[cfg_attr(feature = "typescript", ts(type = "string | null"))]
    pub remind_at: Option<DateTime<Utc>>,
    /// When the notification was shown; a reminder fires once.
    #[cfg_attr(feature = "typescript", ts(type = "string | null"))]
    pub reminded_at: Option<DateTime<Utc>>,
    pub status: Status,
    pub by: AddedBy,
    pub source: Option<TaskSource>,
    #[cfg_attr(feature = "typescript", ts(type = "string"))]
    pub created_at: DateTime<Utc>,
    #[cfg_attr(feature = "typescript", ts(type = "string"))]
    pub changed_at: DateTime<Utc>,
    #[cfg_attr(feature = "typescript", ts(type = "string | null"))]
    pub done_at: Option<DateTime<Utc>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub decision_id: Option<String>,
    /// The chats beside `source` that changed it, or that its decision came from.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "typescript", ts(optional, as = "Option<Vec<String>>"))]
    pub chats: Vec<String>,
}

impl Task {
    /// The chats it came from.
    pub(crate) fn from(&self) -> impl Iterator<Item = &str> + Clone {
        let source = self.source.iter().map(|s| s.chat.as_str());
        source.chain(self.chats.iter().map(String::as_str))
    }
}

/// What a new task or proposal carries besides its title.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Details {
    pub note: String,
    pub due: Option<NaiveDate>,
    pub remind_at: Option<DateTime<Utc>>,
    pub source: Option<TaskSource>,
}

/// Why a change to a task list is refused: a closed set. The message is English, for the model
/// that reads a tool's answer, and ends with the refusal's code (`[task:<code>]`), which the
/// window turns into a sentence in the person's language (`core/tasks.ts → refusalText`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Refusal {
    EmptyTitle,
    NoSuchTask,
    StillProposal,
    NotProposal,
    AlreadyListed,
    DoneNext,
    AlreadyNext,
    NoSuchProject,
    BadDay,
    BadTime,
    BadMinutes,
    NoChange,
    NoProposals,
    Unread,
    StaysHere,
}

impl Refusal {
    /// Every refusal, for the test that the window has a sentence for each.
    #[cfg(test)]
    pub(crate) const ALL: [Self; 15] = [
        Self::EmptyTitle,
        Self::NoSuchTask,
        Self::StillProposal,
        Self::NotProposal,
        Self::AlreadyListed,
        Self::DoneNext,
        Self::AlreadyNext,
        Self::NoSuchProject,
        Self::BadDay,
        Self::BadTime,
        Self::BadMinutes,
        Self::NoChange,
        Self::NoProposals,
        Self::Unread,
        Self::StaysHere,
    ];

    /// The code the window knows this refusal by.
    pub(crate) fn code(self) -> &'static str {
        match self {
            Self::EmptyTitle => "empty-title",
            Self::NoSuchTask => "no-such-task",
            Self::StillProposal => "still-proposal",
            Self::NotProposal => "not-proposal",
            Self::AlreadyListed => "already-listed",
            Self::DoneNext => "done-next",
            Self::AlreadyNext => "already-next",
            Self::NoSuchProject => "no-such-project",
            Self::BadDay => "bad-day",
            Self::BadTime => "bad-time",
            Self::BadMinutes => "bad-minutes",
            Self::NoChange => "no-change",
            Self::NoProposals => "no-proposals",
            Self::Unread => "unread",
            Self::StaysHere => "stays-here",
        }
    }

    fn text(self) -> &'static str {
        match self {
            Self::EmptyTitle => "Write what there is to do.",
            Self::NoSuchTask => "There is no such task.",
            Self::StillProposal => "This task is still a proposal: accept it first.",
            Self::NotProposal => "This task is not a proposal.",
            Self::AlreadyListed => "This task is already in the list.",
            Self::DoneNext => "A task that is done cannot be the next step.",
            Self::AlreadyNext => "This task is already the next step.",
            Self::NoSuchProject => "There is no such project.",
            Self::BadDay => "Write the day as YYYY-MM-DD.",
            Self::BadTime => "Write the time as YYYY-MM-DD HH:MM in local time.",
            Self::BadMinutes => "remind_in_minutes must be between 1 and 525600.",
            Self::NoChange => "Say what to change: title, note, due, remind_at or next_step.",
            Self::NoProposals => "Give the tasks to propose.",
            Self::Unread => "The task list cannot be read, so it was left as it is.",
            Self::StaysHere => "The task list is confidential and stays on this computer: you cannot read or change it, only add to it.",
        }
    }

    /// The refusal with what was given, for the model to correct ("not \"sexta\"").
    pub(crate) fn given(self, what: &str) -> ChatError {
        ChatError::Invalid(format!(
            "{} You gave \"{what}\". [task:{}]",
            self.text(),
            self.code()
        ))
    }
}

impl From<Refusal> for ChatError {
    fn from(refusal: Refusal) -> Self {
        ChatError::Invalid(format!("{} [task:{}]", refusal.text(), refusal.code()))
    }
}

/// A change to a task: each field is left alone when `None`; `Some(None)` clears a day or a time.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct TaskEdit {
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub title: Option<String>,
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub note: Option<String>,
    #[serde(deserialize_with = "set_or_clear")]
    #[cfg_attr(feature = "typescript", ts(optional, type = "string | null"))]
    pub due: Option<Option<NaiveDate>>,
    #[serde(deserialize_with = "set_or_clear")]
    #[cfg_attr(feature = "typescript", ts(optional, type = "string | null"))]
    pub remind_at: Option<Option<DateTime<Utc>>>,
}

/// A field that is present, even as `null`, is a change; an absent one is not.
fn set_or_clear<'de, T, D>(de: D) -> Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: serde::Deserializer<'de>,
{
    Option::<T>::deserialize(de).map(Some)
}

/// A list of tasks: a project's, or the person's own.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[cfg_attr(
    feature = "typescript",
    derive(ts_rs::TS),
    ts(export, rename = "TaskList")
)]
pub struct List {
    /// In the order they were added.
    pub tasks: Vec<Task>,
    /// The next step: an open task the person chose.
    pub next: Option<String>,
    /// A next step Cortex suggested, waiting for the person.
    pub suggested_next: Option<String>,
    pub state: ProjectState,
}

/// A reminder that is due: what the notification says.
#[derive(Debug, Clone, PartialEq)]
pub struct Reminder {
    pub title: String,
    /// When it was for.
    pub at: DateTime<Utc>,
    /// Its time passed a while ago: the app was closed or the computer asleep.
    pub late: bool,
}

/// A title on one line and cut to size; an error when empty.
fn clean(title: &str) -> Result<String, ChatError> {
    let one_line = title.split_whitespace().collect::<Vec<_>>().join(" ");
    if one_line.is_empty() {
        return Err(Refusal::EmptyTitle.into());
    }
    Ok(clip(&one_line, TITLE_CHARS))
}

impl List {
    pub(crate) fn get(&self, id: &str) -> Option<&Task> {
        self.tasks.iter().find(|t| t.id == id)
    }

    fn get_mut(&mut self, id: &str) -> Result<&mut Task, ChatError> {
        self.tasks
            .iter_mut()
            .find(|t| t.id == id)
            .ok_or_else(|| Refusal::NoSuchTask.into())
    }

    /// A task of the list proper (open or done), not a proposal.
    fn listed_mut(&mut self, id: &str) -> Result<&mut Task, ChatError> {
        let task = self.get_mut(id)?;
        if matches!(task.status, Status::Open | Status::Done) {
            Ok(task)
        } else {
            Err(Refusal::StillProposal.into())
        }
    }

    /// The open tasks, in the order they were added.
    pub(crate) fn open(&self) -> impl Iterator<Item = &Task> {
        self.tasks.iter().filter(|t| t.status == Status::Open)
    }

    /// The next step, when one is chosen and still open.
    pub(crate) fn next_step(&self) -> Option<&Task> {
        let task = self.get(self.next.as_deref()?)?;
        (task.status == Status::Open).then_some(task)
    }

    /// A new id: `t` and seven hex digits, not used in this list.
    fn new_id(&self) -> String {
        loop {
            let id = format!("t{}", &uuid::Uuid::new_v4().simple().to_string()[..7]);
            if self.get(&id).is_none() {
                return id;
            }
        }
    }

    fn push(
        &mut self,
        title: String,
        details: Details,
        by: AddedBy,
        status: Status,
        now: DateTime<Utc>,
    ) -> String {
        let id = self.new_id();
        self.tasks.push(Task {
            decision_id: None,
            chats: Vec::new(),
            id: id.clone(),
            title,
            note: clip(details.note.trim(), NOTE_CHARS),
            due: details.due,
            remind_at: details.remind_at,
            reminded_at: None,
            status,
            by,
            source: details.source,
            created_at: now,
            changed_at: now,
            done_at: None,
        });
        id
    }

    /// Adds an open task, by the person or by Cortex when the person asked for it in a chat.
    /// Returns its id.
    pub(crate) fn add(
        &mut self,
        title: &str,
        details: Details,
        by: AddedBy,
        now: DateTime<Utc>,
    ) -> Result<String, ChatError> {
        let title = clean(title)?;
        Ok(self.push(title, details, by, Status::Open, now))
    }

    /// Cortex proposes a task; it waits for the person. `None` when it adds nothing: an open or
    /// proposed task already has that title, it was declined, or too many proposals wait.
    pub(crate) fn propose(
        &mut self,
        title: &str,
        details: Details,
        model: Option<String>,
        now: DateTime<Utc>,
    ) -> Option<String> {
        let title = clean(title).ok()?;
        let taken = self
            .tasks
            .iter()
            .any(|t| t.status != Status::Done && same_text(&t.title, &title));
        let waiting = self
            .tasks
            .iter()
            .filter(|t| t.status == Status::Proposed)
            .count();
        if taken || waiting >= MAX_PROPOSED {
            return None;
        }
        // A proposal reminds nobody until it is accepted, and then only if its time is ahead.
        Some(self.push(
            title,
            details,
            AddedBy::Cortex { model },
            Status::Proposed,
            now,
        ))
    }

    /// The person accepts a proposal, with their edit of its title when they made one.
    pub(crate) fn accept(
        &mut self,
        id: &str,
        title: Option<&str>,
        now: DateTime<Utc>,
    ) -> Result<(), ChatError> {
        let title = title.map(clean).transpose()?;
        let task = self.get_mut(id)?;
        if task.status != Status::Proposed {
            return Err(Refusal::NotProposal.into());
        }
        if let Some(title) = title {
            task.title = title;
        }
        task.status = Status::Open;
        task.changed_at = now;
        Ok(())
    }

    /// The person turns a proposal down; it is not proposed again.
    pub(crate) fn decline(&mut self, id: &str, now: DateTime<Utc>) -> Result<(), ChatError> {
        let task = self.get_mut(id)?;
        if task.status != Status::Proposed {
            return Err(Refusal::NotProposal.into());
        }
        task.status = Status::Declined;
        task.changed_at = now;
        let declined = |t: &Task| t.status == Status::Declined;
        let extra = self
            .tasks
            .iter()
            .filter(|t| declined(t))
            .count()
            .saturating_sub(MAX_DECLINED);
        let mut dropped = 0;
        self.tasks.retain(|t| {
            let drop = declined(t) && dropped < extra;
            dropped += usize::from(drop);
            !drop
        });
        Ok(())
    }

    /// Ticks a task or opens it again. A done task is no longer the next step.
    pub(crate) fn set_done(
        &mut self,
        id: &str,
        done: bool,
        now: DateTime<Utc>,
    ) -> Result<(), ChatError> {
        let task = self.listed_mut(id)?;
        task.status = if done { Status::Done } else { Status::Open };
        task.done_at = done.then_some(now);
        task.changed_at = now;
        if done {
            self.forget_next(id);
        }
        Ok(())
    }

    /// Changes a task's title, note, due day or reminder. A new reminder time fires again.
    pub(crate) fn edit(
        &mut self,
        id: &str,
        edit: TaskEdit,
        now: DateTime<Utc>,
    ) -> Result<(), ChatError> {
        let title = edit.title.as_deref().map(clean).transpose()?;
        let task = self.listed_mut(id)?;
        if let Some(title) = title {
            task.title = title;
        }
        if let Some(note) = edit.note {
            task.note = clip(note.trim(), NOTE_CHARS);
        }
        if let Some(due) = edit.due {
            task.due = due;
        }
        if let Some(remind_at) = edit.remind_at {
            if remind_at != task.remind_at {
                task.reminded_at = None;
            }
            task.remind_at = remind_at;
        }
        task.changed_at = now;
        Ok(())
    }

    /// Notes `chat` among those that the task `id` came from.
    pub(crate) fn came_from(&mut self, id: &str, chat: Option<&str>) {
        let known = |t: &Task| t.from().any(|known| Some(known) == chat);
        let task = (self.tasks.iter_mut()).find(|t| t.id == id && !known(t));
        if let Some((task, chat)) = task.zip(chat) {
            task.chats.push(chat.to_string());
        }
    }

    /// The task `id` was made from `decision`, and follows the chat which that came from.
    pub(crate) fn made_from(&mut self, id: &str, decision: Option<&Decision>) {
        self.came_from(id, decision.and_then(|d| d.chat()));
        if let Some(task) = self.tasks.iter_mut().find(|t| t.id == id) {
            task.decision_id = decision.map(|d| d.id.clone());
        }
    }

    /// Takes a task out of the list and returns it, so the removal can be undone.
    pub(crate) fn remove(&mut self, id: &str) -> Result<Task, ChatError> {
        let at = self
            .tasks
            .iter()
            .position(|t| t.id == id)
            .ok_or(Refusal::NoSuchTask)?;
        self.forget_next(id);
        Ok(self.tasks.remove(at))
    }

    /// Puts back a task that was removed (Undo), where its age places it.
    pub(crate) fn restore(&mut self, task: Task) -> Result<(), ChatError> {
        if task.id.is_empty() || self.get(&task.id).is_some() {
            return Err(Refusal::AlreadyListed.into());
        }
        let at = self
            .tasks
            .iter()
            .position(|t| t.created_at > task.created_at)
            .unwrap_or(self.tasks.len());
        self.tasks.insert(at, task);
        Ok(())
    }

    fn forget_next(&mut self, id: &str) {
        if self.next.as_deref() == Some(id) {
            self.next = None;
        }
        if self.suggested_next.as_deref() == Some(id) {
            self.suggested_next = None;
        }
    }

    /// The person chooses the next step, or clears it with `None`. Either way a waiting
    /// suggestion is answered.
    pub(crate) fn set_next(&mut self, id: Option<&str>) -> Result<(), ChatError> {
        if let Some(id) = id {
            if self.listed_mut(id)?.status != Status::Open {
                return Err(Refusal::DoneNext.into());
            }
        }
        self.next = id.map(str::to_string);
        self.suggested_next = None;
        Ok(())
    }

    /// Cortex suggests a next step. It changes nothing the project shows as chosen.
    pub(crate) fn suggest_next(&mut self, id: &str) -> Result<(), ChatError> {
        if self.listed_mut(id)?.status != Status::Open {
            return Err(Refusal::DoneNext.into());
        }
        if self.next.as_deref() == Some(id) {
            return Err(Refusal::AlreadyNext.into());
        }
        self.suggested_next = Some(id.to_string());
        Ok(())
    }

    /// The reminders due at `now`, each marked as shown so it never fires again. Only open
    /// tasks remind: a proposal is not the person's yet, and a done task needs no nudge.
    pub(crate) fn take_due_reminders(&mut self, now: DateTime<Utc>) -> Vec<Reminder> {
        let mut out = Vec::new();
        for task in &mut self.tasks {
            let Some(at) = task.remind_at else { continue };
            if task.status != Status::Open || task.reminded_at.is_some() || at > now {
                continue;
            }
            task.reminded_at = Some(now);
            out.push(Reminder {
                title: task.title.clone(),
                at,
                late: now - at > chrono::Duration::minutes(LATE_AFTER_MINUTES),
            });
        }
        out
    }
}

/// A list as the overview gives it: whose it is, its state, how much is open and its next step.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct ListSummary {
    /// Empty for the person's own list.
    pub project_id: String,
    pub state: ProjectState,
    pub open: usize,
    pub next: Option<Task>,
}

/// A task with the list it is in.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct TaskRef {
    /// Empty for the person's own list.
    pub project_id: String,
    pub task: Task,
}

/// Today across every list: what the "Hoje" screen and the Projects page read.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct TasksOverview {
    pub lists: Vec<ListSummary>,
    /// Open tasks due today or earlier, soonest first.
    pub due: Vec<TaskRef>,
    /// Open tasks whose reminder is today, earliest first.
    pub reminders: Vec<TaskRef>,
    /// Open tasks due tomorrow or whose reminder is tomorrow, each once: Hoje's "Amanhã".
    pub tomorrow: Vec<TaskRef>,
    /// Open tasks with no due day and no reminder, oldest first: the rest of the work, which
    /// Hoje lists after what is due so a list without dates still shows on it.
    pub undated: Vec<TaskRef>,
}

/// The overview of `lists` (each with its project id, empty for the person's own) on `today`;
/// `local_day` says which day of the person's calendar a moment falls on.
pub(crate) fn overview(
    lists: &[(String, List)],
    today: NaiveDate,
    local_day: impl Fn(DateTime<Utc>) -> NaiveDate,
) -> TasksOverview {
    let mut out = TasksOverview::default();
    for (project_id, list) in lists {
        out.lists.push(ListSummary {
            project_id: project_id.clone(),
            state: list.state,
            open: list.open().count(),
            next: list.next_step().cloned(),
        });
        for task in list.open() {
            let entry = || TaskRef {
                project_id: project_id.clone(),
                task: task.clone(),
            };
            if task.due.is_some_and(|d| d <= today) {
                out.due.push(entry());
            }
            if task.remind_at.is_some_and(|at| local_day(at) == today) {
                out.reminders.push(entry());
            }
            let tomorrow = today.succ_opt().is_some_and(|day| {
                task.due == Some(day) || task.remind_at.is_some_and(|at| local_day(at) == day)
            });
            if tomorrow {
                out.tomorrow.push(entry());
            }
            if task.due.is_none() && task.remind_at.is_none() {
                out.undated.push(entry());
            }
        }
    }
    out.due.sort_by_key(|r| r.task.due);
    out.reminders.sort_by_key(|r| r.task.remind_at);
    // A reminder's time first, else the day's start: what reminds at 9 comes before a task due.
    out.tomorrow.sort_by_key(|r| r.task.remind_at);
    out.undated.sort_by_key(|a| a.task.created_at);
    out
}

#[cfg(test)]
mod tests;
