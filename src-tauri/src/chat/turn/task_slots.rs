//! Code tasks' turns under the user's limit: starting one when a slot is free, queueing it when
//! not, starting the next when one ends, and telling the window each task's status as it changes
//! (`chat://code-task`). Chats that are not code tasks start as before.
//!
//! The queue ([`crate::chat::code::Runs`]) is kept in `ChatState` as [`TaskSlots`], so it belongs
//! to the app's state and not to the process. A queued turn already holds its conversation in
//! `ChatState` (`begin`), so a second message to it is refused and the task cannot be archived
//! under it; it does not outlive the app, as a running turn does not.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};

use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::watch;

use crate::chat::code::{self, CodeTask, CodeTaskStatus, Runs, Signal, TaskState, Waiting};
use crate::chat::engine::{self, ChatEvent, TurnRequest};
use crate::chat::terminal::Terminals;
use crate::chat::{store, ChatState};

/// The event a task's new status goes out on.
pub const TASK_EVENT: &str = "chat://code-task";

/// What a queued turn needs to start.
type Pending = (TurnRequest, watch::Receiver<bool>);

/// The task turns running and queued, for this app.
#[derive(Default)]
pub(crate) struct TaskSlots(Mutex<Runs<Pending>>);

impl TaskSlots {
    fn runs(&self) -> MutexGuard<'_, Runs<Pending>> {
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

fn slots(app: &AppHandle) -> Arc<TaskSlots> {
    app.state::<ChatState>().part::<TaskSlots>()
}

fn config_dir(app: &AppHandle) -> Option<PathBuf> {
    crate::settings::get_config_dir(app).ok()
}

fn limit(app: &AppHandle) -> u32 {
    config_dir(app).map_or_else(
        || code::TaskSettings::default().max_running,
        |dir| code::load_settings(&dir).max_running,
    )
}

fn emit_status(app: &AppHandle, status: &CodeTaskStatus) {
    if let Err(e) = app.emit(TASK_EVENT, status) {
        log::warn!("could not emit a task status: {e}");
    }
}

/// Tells the window the status of the task with this id.
fn announce_id(app: &AppHandle, task_id: &str) {
    let Some(dir) = config_dir(app) else { return };
    if let Ok(task) = code::load_task(&dir, task_id) {
        announce(app, &task);
    }
}

/// Tells the window `task`'s current status (after it was created, archived or restored).
pub(in crate::chat) fn announce(app: &AppHandle, task: &CodeTask) {
    let status = code::status_of(&slots(app).runs(), task);
    emit_status(app, &status);
}

/// Tells the window the place of every task that waits in the queue.
fn announce_queue(app: &AppHandle) {
    let statuses: Vec<CodeTaskStatus> = {
        let slots = slots(app);
        let runs = slots.runs();
        runs.queued()
            .into_iter()
            .filter_map(|task| {
                runs.live(&task).map(|activity| CodeTaskStatus {
                    task_id: task,
                    activity,
                    last_run: None,
                })
            })
            .collect()
    };
    for status in &statuses {
        emit_status(app, status);
    }
}

/// Every task's status, for a window that opens or reloads.
pub(in crate::chat) fn statuses(app: &AppHandle) -> Vec<CodeTaskStatus> {
    let Some(dir) = config_dir(app) else {
        return Vec::new();
    };
    let tasks = code::list_tasks(&dir, None);
    let slots = slots(app);
    let runs = slots.runs();
    tasks.iter().map(|t| code::status_of(&runs, t)).collect()
}

/// Runs a turn `chat_send` accepted (and registered with `ChatState::begin`). A turn of an active
/// code task's chat takes a slot, or waits in the queue when all are taken; any other starts now.
pub(in crate::chat) fn send(app: &AppHandle, request: TurnRequest, cancel: watch::Receiver<bool>) {
    let task = config_dir(app).and_then(|dir| {
        let chat = store::load_conversation(&dir, &request.conversation_id).ok()?;
        code::task_of(&dir, &chat).filter(|t| t.state == TaskState::Active)
    });
    let Some(task) = task else {
        tauri::async_runtime::spawn(engine::run_turn(app.clone(), request, cancel));
        return;
    };
    // A task run by an external agent answers with it, whatever the composer had chosen.
    let mut request = request;
    if request.project_agent.is_none() {
        request.model = code::model_for(&task, &request.model);
    }
    let conversation = request.conversation_id.clone();
    let admitted = slots(app)
        .runs()
        .admit(&conversation, &task.id, limit(app), (request, cancel));
    match admitted {
        Some((request, cancel)) => {
            announce(app, &task);
            start(app, request, cancel);
        }
        None => announce_queue(app),
    }
}

/// Starts a task turn that holds a slot; when it ends, however it ends, the slot frees.
fn start(app: &AppHandle, request: TurnRequest, cancel: watch::Receiver<bool>) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let conversation = request.conversation_id.clone();
        let (finish, run_id) = engine::run_turn(app.clone(), request, cancel).await;
        finished(&app, conversation, finish, run_id).await;
    });
}

/// Starts the queued turns that a freed or added slot lets run.
fn start_next(app: &AppHandle, next: Vec<code::Started<Pending>>) {
    for started in next {
        announce_id(app, &started.task);
        let (request, cancel) = started.item;
        start(app, request, cancel);
    }
    announce_queue(app);
}

/// A task turn ended: its slot goes to the next in the queue, and how the run ended is kept in
/// the task (its status between runs).
async fn finished(
    app: &AppHandle,
    conversation: String,
    finish: engine::Finish,
    run_id: Option<String>,
) {
    let ended = slots(app).runs().ending(&conversation);
    let (Some(ended), Some(dir)) = (ended, config_dir(app)) else {
        let (_, next) = slots(app).runs().end(&conversation, limit(app));
        start_next(app, next);
        return;
    };
    // Keep the slot (not the mutex) until persisted. Use this turn's result, not a reload.
    let chat = conversation.clone();
    let saved = tauri::async_runtime::spawn_blocking(move || {
        let (limit, unverified) = match finish {
            engine::Finish::Limited(reason) => (Some(reason), None),
            engine::Finish::Unverified(reason) => (None, Some(reason)),
            _ => (None, None),
        };
        let failed = ended.failed || finish == engine::Finish::Stopped;
        code::record_run(&dir, &ended.task, failed, limit, unverified, chat, run_id)
    })
    .await;
    let (_, next) = slots(app).runs().end(&conversation, limit(app));
    match saved {
        Ok(Ok(task)) => announce(app, &task),
        Ok(Err(e)) => log::warn!("could not keep how a task's run ended: {e}"),
        Err(e) => log::warn!("could not keep how a task's run ended: {e}"),
    }
    start_next(app, next);
}

/// Applies settings just saved: queued turns start when the limit was raised, and what was left
/// running without isolation stops where the person is asked about it again.
pub(in crate::chat) fn settings_saved(app: &AppHandle, saved: &code::TaskSettings) {
    if let (code::WithoutIsolation::Chat, Some(dir)) = (saved.without_isolation, config_dir(app)) {
        app.state::<ChatState>()
            .part::<Terminals>()
            .stop_without_grant(&dir);
    }
    let next = slots(app).runs().pump(limit(app));
    start_next(app, next);
}

/// Cancels a queued turn: it leaves the queue without starting. False when the conversation has
/// no queued turn (a running one is cancelled through `ChatState`).
pub(in crate::chat) fn cancel(app: &AppHandle, conversation: &str) -> bool {
    let Some((task, _)) = slots(app).runs().withdraw(conversation) else {
        return false;
    };
    app.state::<ChatState>().finish(conversation);
    // The page clears the reply it was waiting for, as for a cancelled turn.
    engine::emit(
        app,
        ChatEvent::Done {
            conversation_id: conversation.to_string(),
            cancelled: true,
        },
    );
    announce_id(app, &task);
    announce_queue(app);
    true
}

/// Folds an event of a running turn into its task's status, telling the window when it changed.
pub(in crate::chat) fn observe(app: &AppHandle, event: &ChatEvent) {
    let Some((conversation, signal)) = code::signal(event) else {
        return;
    };
    let changed = slots(app).runs().observe(conversation, signal);
    if let Some(task) = changed {
        announce_id(app, &task);
    }
}

/// One approval card open in `conversation`'s turn, for as long as it lives: its code task
/// needs the user ("Precisa de ti") until the card is answered, times out or the call is
/// dropped. For cards asked outside the turn's host (the connectors' gate).
pub(crate) struct UserWait {
    app: AppHandle,
    conversation: String,
}

impl UserWait {
    pub(crate) fn begin(app: &AppHandle, conversation: &str) -> Self {
        waiting(app, conversation, Some(Waiting::Approval));
        Self {
            app: app.clone(),
            conversation: conversation.to_string(),
        }
    }
}

impl Drop for UserWait {
    fn drop(&mut self) {
        waiting(&self.app, &self.conversation, None);
    }
}

/// The turn in `conversation` starts (`Some`) or stops (`None`) waiting for the user, as the
/// turn's host reports approvals, which have no chat event. Each `Some(Approval)` counts one
/// open card and each `None` one answered.
pub(in crate::chat) fn waiting(app: &AppHandle, conversation: &str, why: Option<Waiting>) {
    let signal = why.map_or(Signal::Resumed, Signal::Waiting);
    let changed = slots(app).runs().observe(conversation, signal);
    if let Some(task) = changed {
        announce_id(app, &task);
    }
}
