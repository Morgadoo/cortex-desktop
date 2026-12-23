//! What a code task is doing, as its badge shows it, and the queue that keeps the number of task
//! turns running at once under the user's limit (report 08 §5.3 point 3, §5.4).
//!
//! A task's status is *live* while one of its turns is queued or running, worked out from the
//! events the turn already emits ([`signal`]) and from its host's approvals; otherwise it is the
//! *resting* status kept in the task ([`resting`]): how its last run ended. The queue ([`Runs`])
//! is generic over what a queued turn needs to start, so it is tested without a window; the
//! turn layer (`turn/task_slots.rs`) keeps the real one in `ChatState` and starts the turns.

use std::collections::{HashMap, VecDeque};
use std::path::Path;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::{git, CiState, CodeTask, PrState, TaskState};
use crate::chat::error::ChatError;
use crate::chat::events::ChatEvent;
use crate::support::settings_file::SettingsFile;

/// Evidence missing from a turn that ended normally.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum Unverified {
    Empty,
    Announcement,
    PseudoCall,
    TestsFailed,
    NoTest,
    /// They passed, and tests or their settings are among the changes.
    TestsChanged,
    /// The app's own run of them gave no answer (change `attempt-check`).
    CheckIncomplete,
}

impl Unverified {
    /// Whether the task needs the user. A missing or unfinished test run is a note on work to
    /// review, not a stop: a repository may have no tests, and tests run by an agent program, a
    /// worker or in the background leave no exit the app can read. So is a changed test, which
    /// good work often needs. `core/work-state.ts` has the same rule.
    pub(crate) fn blocks(self) -> bool {
        !matches!(
            self,
            Self::NoTest | Self::TestsChanged | Self::CheckIncomplete
        )
    }

    pub(crate) fn text(self, ui_text: &impl Fn(&str) -> String) -> String {
        match self {
            Self::Empty => ui_text("The answer was empty."),
            Self::Announcement => ui_text("The assistant only announced what it would do."),
            Self::PseudoCall => ui_text("The assistant wrote a tool call as text."),
            Self::TestsFailed => ui_text("The tests failed."),
            Self::NoTest => ui_text("No test was run."),
            Self::TestsChanged => {
                ui_text("The tests passed, but the tests or their settings changed too.")
            }
            Self::CheckIncomplete => ui_text("The check of the project's tests did not finish."),
        }
    }
}

/// Why a task needs the user.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum Waiting {
    /// Its turn asks to approve a call.
    Approval,
    /// Its turn asked a question (`ask_user`).
    Question,
    Unverified,
    Limit,
    /// Its last run ended with an error.
    Failed,
}

/// What a task is doing, as its badge shows it.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum TaskActivity {
    /// A turn waits for a free slot; 1 is the next to start.
    Queued { position: u32 },
    /// A turn of its chat is running ("A trabalhar").
    Running,
    /// "Precisa de ti".
    NeedsYou { reason: Waiting },
    /// The last run finished with changes or commits in the worktree ("Para rever").
    ToReview,
    /// "Inativa".
    Idle,
    /// "Arquivada".
    Archived,
    /// Its pull request is open: "PR aberto", or by its CI "CI a correr", "CI a falhar",
    /// "CI passou".
    PrOpen { ci: CiState },
    /// Its branch is merged and the task waits to be cleaned up: "Integrada".
    Merged,
    /// Closed without integration.
    Closed,
    /// Its worktree vanished outside the app: "Órfã".
    Orphan,
}

/// A task's status, as `chat_task_states` lists it and the `chat://code-task` event carries it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct CodeTaskStatus {
    pub task_id: String,
    pub activity: TaskActivity,
    /// The task's last run, so a board shows what it changed without another call. `None` also
    /// when the status says nothing new about it (a queue position): the page keeps what it had.
    pub last_run: Option<LastRun>,
}

/// How a task's run ended.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum RunEnd {
    /// The worktree has uncommitted changes or commits since the task's base.
    Changes,
    NoChanges,
    Failed,
}

/// What a task's worktree changed since its base, as a board card shows it: files, and lines
/// added and removed, committed or not, new files included.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct ChangeCount {
    pub files: u32,
    pub additions: u32,
    pub deletions: u32,
}

/// The end of a task's last run, kept in the task so its badge survives a restart.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct LastRun {
    pub end: RunEnd,
    pub at: DateTime<Utc>,
    /// What the worktree changed since the base when the run ended; `None` when git could not
    /// tell (the worktree or the base is gone).
    #[serde(default)]
    pub changes: Option<ChangeCount>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub limit: Option<crate::chat::store::TurnLimit>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub unverified: Option<Unverified>,
    // Window registry ID of this attempt, absent when recording was off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub run_id: Option<String>,
    // The chat that ran this attempt, not necessarily the task's first chat.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub conversation_id: Option<String>,
}

/// The status of a task none of whose turns is queued or running: where it is in its life
/// first, then a failed run (it needs the user), then its open pull request, then how its last
/// run ended.
pub(crate) fn resting(task: &CodeTask) -> TaskActivity {
    if task.state == TaskState::Archived {
        return TaskActivity::Archived;
    }
    if task.merged.is_some() {
        return TaskActivity::Merged;
    }
    if task.closed {
        return TaskActivity::Closed;
    }
    if task.state == TaskState::Orphan {
        return TaskActivity::Orphan;
    }
    let last = task.last_run.as_ref();
    let end = last.map(|r| r.end);
    if end == Some(RunEnd::Failed) {
        return TaskActivity::NeedsYou {
            reason: Waiting::Failed,
        };
    }
    if last.is_some_and(|r| r.limit.is_some()) {
        return TaskActivity::NeedsYou {
            reason: Waiting::Limit,
        };
    }
    if last.is_some_and(|r| r.unverified.is_some_and(Unverified::blocks)) {
        return TaskActivity::NeedsYou {
            reason: Waiting::Unverified,
        };
    }
    if let Some(pr) = task
        .pr
        .as_ref()
        .filter(|pr| matches!(pr.state, PrState::Open | PrState::Draft))
    {
        return TaskActivity::PrOpen { ci: pr.ci };
    }
    match end {
        Some(RunEnd::Changes) => TaskActivity::ToReview,
        _ => TaskActivity::Idle,
    }
}

/// Whether the worktree at `dir` has anything to review: uncommitted changes (untracked files
/// included) or commits since `base`.
pub(crate) fn has_work(dir: &Path, base: &str) -> bool {
    dirty_worktree(dir).unwrap_or(false)
        || git(dir, &["rev-list", "--count", &format!("{base}..HEAD")])
            .and_then(|n| n.trim().parse::<u64>().ok())
            .is_some_and(|n| n > 0)
}

pub(super) fn dirty_worktree(dir: &Path) -> Option<bool> {
    git(dir, &["status", "--porcelain", "-z", "-uall"]).map(|status| {
        status.split_terminator('\0').any(|entry| {
            entry
                .strip_prefix("?? ")
                .is_none_or(|path| !super::generated::untracked_output(dir, path))
        })
    })
}

/// Keep this attempt's outcome on the latest task, preserving any intervening archive.
pub(in crate::chat) fn record_run(
    config_dir: &Path,
    task_id: &str,
    failed: bool,
    limit: Option<crate::chat::store::TurnLimit>,
    unverified: Option<Unverified>,
    conversation: String,
    run_id: Option<String>,
) -> Result<CodeTask, ChatError> {
    let mut task = super::load_task(config_dir, task_id)?;
    super::task_status::observe_tip(config_dir, &mut task);
    task.last_run = Some(LastRun {
        end: run_end(failed, &task),
        conversation_id: Some(conversation),
        run_id,
        unverified,
        limit,
        at: Utc::now(),
        changes: change_count(Path::new(&task.worktree), &task.base_commit),
    });
    super::tasks::save_task(config_dir, &mut task)?;
    Ok(task)
}

/// How a run ended, from whether it failed and what is in its worktree.
pub(crate) fn run_end(failed: bool, task: &CodeTask) -> RunEnd {
    if failed {
        RunEnd::Failed
    } else if has_work(Path::new(&task.worktree), &task.base_commit) {
        RunEnd::Changes
    } else {
        RunEnd::NoChanges
    }
}

/// What the worktree at `dir` changed since `base`: `git diff --numstat <base>` (the base
/// against the working tree, so a change that was then committed counts once) and the untracked
/// files, each one file with its lines as additions. Binary files count with no lines.
pub(crate) fn change_count(dir: &Path, base: &str) -> Option<ChangeCount> {
    let numstat = git(dir, &["diff", "--numstat", "-M", base, "--"])?;
    let mut count = ChangeCount::default();
    for line in numstat.lines().filter(|l| !l.is_empty()) {
        let mut fields = line.splitn(3, '\t');
        let number = |f: Option<&str>| f.and_then(|n| n.parse::<u32>().ok()).unwrap_or(0);
        count.files += 1;
        count.additions += number(fields.next());
        count.deletions += number(fields.next());
    }
    let untracked = git(dir, &["ls-files", "-z", "--others", "--exclude-standard"])?;
    for name in untracked.split('\0').filter(|n| !n.is_empty()) {
        if super::generated::untracked_output(dir, name) {
            continue;
        }
        count.files += 1;
        count.additions += text_lines(&dir.join(name));
    }
    Some(count)
}

/// The lines of a new file, as `git diff` would count them; 0 for a binary or large one.
fn text_lines(path: &Path) -> u32 {
    let small =
        std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.len() <= super::MAX_FILE_BYTES);
    let Some(bytes) = small.then(|| std::fs::read(path).ok()).flatten() else {
        return 0;
    };
    if bytes.contains(&0) {
        return 0;
    }
    let newlines = bytes.iter().filter(|&&b| b == b'\n').count();
    let unterminated = usize::from(bytes.last().is_some_and(|&b| b != b'\n'));
    u32::try_from(newlines + unterminated).unwrap_or(u32::MAX)
}

/// The code tasks' settings, in `chat/code-tasks.json`: the limit on task turns running at once,
/// and where a task's shell commands run (R6.9; the connector reads them on each command).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct TaskSettings {
    #[serde(default)]
    pub ask_more_often: bool,
    pub max_running: u32,
    #[serde(default)]
    pub shell_network: ShellNetwork,
    /// The image a task's commands run in; empty for the automatic choice: the agent
    /// workbench's image when it is built, else a plain Fedora pinned by digest
    /// ([`cortex_machines::task_shell::choose_image`]).
    #[serde(default)]
    pub shell_image: String,
    /// What runs a command when no image with build tools is there (change
    /// `code-run-in-worktree`, D2).
    #[serde(default)]
    pub shell_programs: ShellPrograms,
    /// Where the model's background commands run (change `sandboxed-background`, D3).
    #[serde(default)]
    pub background: TaskBackground,
    /// How far one turn of a task may go (change `dogfood-fixes-1`).
    #[serde(default)]
    pub turn_limits: TurnLimits,
    #[serde(default)]
    pub without_isolation: WithoutIsolation,
}

/// How interactive turns handle their limits. Unattended runs always stop.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum OnLimit {
    #[default]
    Warn,
    Stop,
}

/// Thresholds for model calls, money and time.
/// Zero disables a threshold; the safety ceiling of 1,000 steps still applies.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct TurnLimits {
    pub max_steps: u32,
    /// In US cents, including estimated spend for unpriced cloud models.
    pub max_cost_cents: u32,
    pub max_minutes: u32,
    pub on_limit: OnLimit,
    // How long a turn with work done waits for a model's service that went away, in minutes;
    // zero does not wait. For every chat, not only a task's.
    pub outage_minutes: u32,
}

impl Default for TurnLimits {
    fn default() -> Self {
        Self {
            max_steps: 200,
            max_cost_cents: 200,
            max_minutes: 0,
            on_limit: OnLimit::Warn,
            outage_minutes: 60,
        }
    }
}

/// The fewest and most steps a task's turn may be given.
pub const TURN_STEPS_RANGE: (u32, u32) = (10, 1_000);

impl TurnLimits {
    /// An enabled step limit ranges from ten to a thousand, and a wait lasts a day at most.
    fn checked(mut self) -> Self {
        self.outage_minutes = self.outage_minutes.min(24 * 60);
        if self.max_steps == 0 {
            return self;
        }
        Self {
            max_steps: self.max_steps.clamp(TURN_STEPS_RANGE.0, TURN_STEPS_RANGE.1),
            ..self
        }
    }
}

/// Where a code task's background commands (a dev server, a watcher) run. By default in the
/// task's sandbox, like its other commands; the other answer, for someone who wants to open the
/// dev server in the browser (the sandbox has no network), runs them on this computer and asks
/// each time.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum TaskBackground {
    #[default]
    Sandbox,
    Computer,
}

/// Whether a code task's commands may reach the network. The report leaves it open ("rede
/// configurável"); the default keeps the session's rule, and the owner's rule makes the other
/// answer an advanced setting.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum ShellNetwork {
    /// Online only when the chat's agent allows its code the network. Stored as "agent": a
    /// single lowercase word, which the interface's string catalogue takes for a key, not text.
    #[default]
    #[serde(rename = "agent")]
    FollowAgent,
    Always,
}

/// How often Automatic asks when nothing isolates its work (change `automatic-scope`). The owner's
/// default is one question for each chat; the other answer is an advanced setting, and leaves
/// every other question as it is.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum WithoutIsolation {
    #[default]
    Chat,
    /// Never, in the folders approved for Code.
    Never,
}

/// Whose programs a code task's offline commands use when the only image there is the plain
/// Fedora, which has no Python, Node.js or compilers. The default runs them with this computer's
/// own programs under bubblewrap, with the same rules (only the worktree writable, no home, no
/// network), so the project's tests run; the other answer keeps them in the plain container.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum ShellPrograms {
    #[default]
    Computer,
    Image,
}

/// The fewest and most task turns the limit allows.
pub const MAX_RUNNING_RANGE: (u32, u32) = (1, 10);

impl Default for TaskSettings {
    fn default() -> Self {
        Self {
            ask_more_often: false,
            without_isolation: WithoutIsolation::default(),
            max_running: 3,
            shell_network: ShellNetwork::default(),
            shell_image: String::new(),
            shell_programs: ShellPrograms::default(),
            background: TaskBackground::default(),
            turn_limits: TurnLimits::default(),
        }
    }
}

impl TaskSettings {
    /// The image the user named for a task's commands, if any.
    pub(crate) fn configured_image(&self) -> Option<&str> {
        Some(self.shell_image.trim()).filter(|image| !image.is_empty())
    }
}

const SETTINGS: SettingsFile<TaskSettings> = SettingsFile::sealed("chat/code-tasks.json");

/// The saved settings, the limit kept in its range.
pub(crate) fn load_settings(config_dir: &Path) -> TaskSettings {
    let saved = SETTINGS.load(config_dir);
    TaskSettings {
        max_running: saved
            .max_running
            .clamp(MAX_RUNNING_RANGE.0, MAX_RUNNING_RANGE.1),
        turn_limits: saved.turn_limits.checked(),
        ..saved
    }
}

/// Saves the settings, the limit brought into its range and the image name checked; returns what
/// was saved.
pub(crate) fn save_settings(
    config_dir: &Path,
    settings: TaskSettings,
) -> Result<TaskSettings, crate::chat::error::ChatError> {
    let image = settings.shell_image.trim().to_string();
    if !image.is_empty() {
        cortex_machines::task_shell::check_image(&image)
            .map_err(crate::chat::error::ChatError::Invalid)?;
    }
    let settings = TaskSettings {
        max_running: settings
            .max_running
            .clamp(MAX_RUNNING_RANGE.0, MAX_RUNNING_RANGE.1),
        ask_more_often: settings.ask_more_often,
        without_isolation: settings.without_isolation,
        shell_network: settings.shell_network,
        shell_image: image,
        shell_programs: settings.shell_programs,
        background: settings.background,
        turn_limits: settings.turn_limits.checked(),
    };
    SETTINGS.save(config_dir, &settings)?;
    Ok(settings)
}

/// A change in a running turn's state, read from what it emits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Signal {
    /// The turn started (or went on after a wait).
    Running,
    /// The turn waits for the user: one more approval card, or a question.
    Waiting(Waiting),
    /// A wait its host reported ended: one approval card was answered (or went away).
    Resumed,
    /// A tool call ended: the question it asked, if any, was answered. Approval cards are
    /// counted apart, so another call ending beside a card leaves the task waiting.
    ToolEnded,
    /// The turn hit an error; it ends next.
    Failed,
}

/// The status change an event of a turn makes, with the conversation it is about, if any. Text
/// and the like make none, so most events cost nothing more.
pub(crate) fn signal(event: &ChatEvent) -> Option<(&str, Signal)> {
    match event {
        ChatEvent::Started { conversation_id } => Some((conversation_id, Signal::Running)),
        ChatEvent::Question {
            conversation_id, ..
        } => Some((conversation_id, Signal::Waiting(Waiting::Question))),
        ChatEvent::ToolEnd {
            conversation_id, ..
        } => Some((conversation_id, Signal::ToolEnded)),
        ChatEvent::Error {
            conversation_id, ..
        } => Some((conversation_id, Signal::Failed)),
        _ => None,
    }
}

/// A task turn holding a slot.
#[derive(Debug, Clone)]
struct Running {
    task: String,
    /// Approval cards open now. Parallel calls can each show one; the task needs the user until
    /// the last is answered, whatever path asked (the turn's host or the connectors' gate).
    approvals: u32,
    /// A question (`ask_user`) waits for an answer.
    question: bool,
    failed: bool,
}

impl Running {
    /// Why the turn waits for the user, if it does: an approval first, then a question.
    fn waiting(&self) -> Option<Waiting> {
        if self.approvals > 0 {
            Some(Waiting::Approval)
        } else if self.question {
            Some(Waiting::Question)
        } else {
            None
        }
    }
}

/// What [`Runs::end`] tells about the turn that ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Ended {
    pub task: String,
    /// The turn emitted an error.
    pub failed: bool,
}

/// A queued turn that now holds a slot, to be started by the caller.
#[derive(Debug)]
pub(crate) struct Started<T> {
    pub task: String,
    pub item: T,
}

struct Queued<T> {
    conversation: String,
    task: String,
    item: T,
}

/// The task turns running and those waiting for a slot, first in first out. One slot is one turn
/// from its start to its end, waits for the user included.
pub(crate) struct Runs<T> {
    running: HashMap<String, Running>,
    queue: VecDeque<Queued<T>>,
}

impl<T> Default for Runs<T> {
    fn default() -> Self {
        Self {
            running: HashMap::new(),
            queue: VecDeque::new(),
        }
    }
}

impl<T> Runs<T> {
    /// A turn of `task` in `conversation` asks to run. With a slot free and nobody ahead it takes
    /// the slot and `item` comes back to be started; otherwise it joins the back of the queue.
    pub(crate) fn admit(
        &mut self,
        conversation: &str,
        task: &str,
        limit: u32,
        item: T,
    ) -> Option<T> {
        // The stream can finish before its recorder and task result have been saved.
        if self.queue.is_empty() && self.has_room(limit) && !self.running.contains_key(conversation)
        {
            self.hold(conversation, task);
            return Some(item);
        }
        self.queue.push_back(Queued {
            conversation: conversation.to_string(),
            task: task.to_string(),
            item,
        });
        None
    }

    /// Snapshot the result without letting a new attempt replace this slot during the save.
    pub(crate) fn ending(&self, conversation: &str) -> Option<Ended> {
        self.running.get(conversation).map(|r| Ended {
            task: r.task.clone(),
            failed: r.failed,
        })
    }

    /// The turn in `conversation` ended (finished, failed or cancelled): its slot frees, and the
    /// queued turns that now fit take slots, in order.
    pub(crate) fn end(
        &mut self,
        conversation: &str,
        limit: u32,
    ) -> (Option<Ended>, Vec<Started<T>>) {
        let ended = self.ending(conversation);
        self.running.remove(conversation);
        (ended, self.pump(limit))
    }

    /// Starts queued turns, in order, while there is room under `limit`.
    pub(crate) fn pump(&mut self, limit: u32) -> Vec<Started<T>> {
        let mut started = Vec::new();
        while self.has_room(limit) {
            if self
                .queue
                .front()
                .is_some_and(|q| self.running.contains_key(&q.conversation))
            {
                break;
            }
            let Some(next) = self.queue.pop_front() else {
                break;
            };
            self.hold(&next.conversation, &next.task);
            started.push(Started {
                task: next.task,
                item: next.item,
            });
        }
        started
    }

    /// Takes a queued turn out of the queue, with its task and item; `None` when it is not queued.
    pub(crate) fn withdraw(&mut self, conversation: &str) -> Option<(String, T)> {
        let at = self
            .queue
            .iter()
            .position(|q| q.conversation == conversation)?;
        self.queue.remove(at).map(|q| (q.task, q.item))
    }

    /// Applies `signal` to the running turn in `conversation`; returns its task when that changed
    /// the turn's state. A conversation that is not a running task turn is ignored.
    pub(crate) fn observe(&mut self, conversation: &str, signal: Signal) -> Option<String> {
        let run = self.running.get_mut(conversation)?;
        let before = run.waiting();
        match signal {
            Signal::Running => {
                run.approvals = 0;
                run.question = false;
            }
            Signal::Waiting(Waiting::Approval) => run.approvals += 1,
            Signal::Waiting(Waiting::Question) => run.question = true,
            // A failed run is not a live wait; it shows once the turn ends.
            Signal::Waiting(Waiting::Failed | Waiting::Limit | Waiting::Unverified) => {}
            Signal::Resumed => run.approvals = run.approvals.saturating_sub(1),
            Signal::ToolEnded => run.question = false,
            Signal::Failed => run.failed = true,
        }
        // A failure shows once the turn ends, as the task's resting status.
        (before != run.waiting()).then(|| run.task.clone())
    }

    /// The live status of `task`: the most urgent of its turns' (waiting, then running, then
    /// queued), or `None` when none of them is queued or running.
    pub(crate) fn live(&self, task: &str) -> Option<TaskActivity> {
        let mine = || self.running.values().filter(|r| r.task == task);
        if let Some(reason) = mine().find_map(Running::waiting) {
            return Some(TaskActivity::NeedsYou { reason });
        }
        if mine().next().is_some() {
            return Some(TaskActivity::Running);
        }
        self.queue
            .iter()
            .position(|q| q.task == task)
            .map(|i| TaskActivity::Queued {
                position: u32::try_from(i + 1).unwrap_or(u32::MAX),
            })
    }

    /// The tasks with a queued turn, in queue order, each once.
    pub(crate) fn queued(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for q in &self.queue {
            if !out.contains(&q.task) {
                out.push(q.task.clone());
            }
        }
        out
    }

    fn has_room(&self, limit: u32) -> bool {
        self.running.len() < limit.max(1) as usize
    }

    fn hold(&mut self, conversation: &str, task: &str) {
        self.running.insert(
            conversation.to_string(),
            Running {
                task: task.to_string(),
                approvals: 0,
                question: false,
                failed: false,
            },
        );
    }
}

/// The status of `task`: live when a turn of it is queued or running, resting otherwise.
pub(crate) fn status_of<T>(runs: &Runs<T>, task: &CodeTask) -> CodeTaskStatus {
    CodeTaskStatus {
        task_id: task.id.clone(),
        activity: runs.live(&task.id).unwrap_or_else(|| resting(task)),
        last_run: task.last_run.clone(),
    }
}

#[cfg(test)]
mod tests;
