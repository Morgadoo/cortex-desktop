//! Polling a code task's pull request while its CI runs (R3.8): one loop per task, paced by
//! [`crate::chat::code::next_poll`] (backoff, stop when the PR or its checks are done), each
//! read kept in the task and its new status sent to the window on `chat://code-task`.
//!
//! Which tasks are being watched is a [`ChatState`] part, so it belongs to the app's state and a
//! second request for the same task does not start a second loop. Started when a PR is opened or
//! pushed to, on a refresh the user asks for, and at start for PRs still open.

use std::collections::HashSet;
use std::sync::{Arc, Mutex};

use tauri::{AppHandle, Manager};

use crate::chat::code::{self, Forges, TaskState};
use crate::chat::ChatState;

/// The tasks whose PR is being polled.
#[derive(Default)]
pub(crate) struct PrWatches(Mutex<HashSet<String>>);

impl PrWatches {
    /// Marks `task` watched; false when it already was.
    fn claim(&self, task: &str) -> bool {
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .insert(task.to_string())
    }

    fn release(&self, task: &str) {
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .remove(task);
    }
}

fn watches(app: &AppHandle) -> Arc<PrWatches> {
    app.state::<ChatState>().part::<PrWatches>()
}

/// Whether a task still has a PR worth reading: not archived, with a PR not merged or closed.
fn worth_watching(task: &code::CodeTask) -> bool {
    task.state != TaskState::Archived && task.pr.as_ref().is_some_and(code::is_open)
}

/// Polls the PR of `task_id` until it is done, unless that is already happening.
pub(in crate::chat) fn watch(app: &AppHandle, task_id: &str) {
    let Ok(config) = crate::settings::get_config_dir(app) else {
        return;
    };
    let watching = watches(app);
    if !watching.claim(task_id) {
        return;
    }
    let app = app.clone();
    let task_id = task_id.to_string();
    tauri::async_runtime::spawn(async move {
        let mut before = code::load_task(&config, &task_id).ok().and_then(|t| t.pr);
        // Read at once (the forge may have moved since the last read), then as `next_poll` says.
        let (mut previous, mut delay) = (None, Some(std::time::Duration::ZERO));
        while let Some(wait) = delay {
            tokio::time::sleep(wait).await;
            let (dir, id) = (config.clone(), task_id.clone());
            let still = tauri::async_runtime::spawn_blocking(move || {
                let task = code::load_task(&dir, &id).ok().filter(worth_watching)?;
                let at = task.pr.as_ref().map_or("", |pr| pr.url.as_str());
                let forges = Forges::by_itself(&dir, at);
                let read = code::refresh_pr(&dir, &task.id, &forges);
                Some((read, forges.paused(wait)))
            })
            .await
            .ok()
            .flatten();
            let Some((read, paused)) = still else {
                break;
            };
            if read.is_err() && paused.is_some() {
                delay = paused;
                continue;
            }
            let now = match read {
                Ok(task) => {
                    crate::chat::task_slots::announce(&app, &task);
                    task.pr
                }
                Err(e) => {
                    log::info!("a task's pull request could not be read: {e}");
                    None
                }
            };
            delay = code::next_poll(previous, before.as_ref(), now.as_ref());
            previous = delay;
            if now.is_some() {
                before = now;
            }
        }
        watches(&app).release(&task_id);
    });
}
