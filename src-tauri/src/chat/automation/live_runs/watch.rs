//! The app following runs started outside its window (R6.25, design §2.4): it polls
//! `chat/live-runs/` every second while such a run is live and every 5 s otherwise, and replays
//! what each one streams on `chat://event` as the conversation `run:<id>`, so the page draws it
//! with the code it already has. The list of outside runs goes on `chat://live-runs`.
//!
//! Polling one small folder costs a `read_dir` a second, and needs no dependency and no
//! per-platform watcher (the `notify` crate was weighed and left out, §2.4).

use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use chrono::{DateTime, Utc};
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager};

use super::{close_interrupted, health, list, read_events, Health, LiveRun, State, EVENTS_FILE};

/// The list of outside runs, for the page.
pub(crate) const LIST_EVENT: &str = "chat://live-runs";
/// How often the folder is read while an outside run is live, and otherwise.
const BUSY_POLL: Duration = Duration::from_secs(1);
const IDLE_POLL: Duration = Duration::from_secs(5);
/// How often ended runs' folders are cleaned while the app runs.
const CLEAN_EVERY: Duration = Duration::from_secs(3600);

/// What the app has read of each outside run.
#[derive(Default)]
pub(crate) struct Watched {
    runs: Mutex<HashMap<String, Seen>>,
    last_list: Mutex<Vec<LiveRun>>,
}

#[derive(Default)]
struct Seen {
    /// Where the next read of `events.jsonl` starts.
    offset: u64,
    /// The run's end was sent to the page (its own closing event, or one made here).
    closed: bool,
}

/// One poll's result: the events to send, in order, and the list when it changed.
#[derive(Default)]
pub(crate) struct Scan {
    pub events: Vec<Value>,
    pub list: Option<Vec<LiveRun>>,
    /// An outside run is live: poll again soon.
    pub busy: bool,
}

/// `event` as the page sees an outside run's: in the conversation `run:<id>`.
fn as_run(mut event: Value, id: &str) -> Value {
    if let Some(obj) = event.as_object_mut() {
        if obj.contains_key("conversationId") {
            obj.insert("conversationId".into(), Value::String(format!("run:{id}")));
        }
    }
    event
}

// Approval state travels with the run list. Registry receipts are not ChatEvents.
fn chat_event(event: &Value) -> bool {
    !matches!(
        event["type"].as_str(),
        Some("approval_requested" | "approval_settled" | "control_applied" | "control_refused")
    )
}

fn is_end(event: &Value) -> bool {
    matches!(
        event.get("type").and_then(Value::as_str),
        Some("done" | "error")
    )
}

/// The end the page is told of when the run's own events did not say it: a `-p` drops its
/// events when it ends, and an interrupted run never wrote one.
fn closing(run: &LiveRun) -> Value {
    let conversation = format!("run:{}", run.id);
    match run.state {
        _ if run.interrupted => {
            serde_json::json!({"type": "error", "conversationId": conversation, "message": "The run was interrupted: its process ended before it finished."})
        }
        State::Failed => {
            serde_json::json!({"type": "error", "conversationId": conversation, "message": "The run failed."})
        }
        state => {
            serde_json::json!({"type": "done", "conversationId": conversation, "cancelled": state == State::Stopped})
        }
    }
}

/// The runs of other processes, with an interrupted one shown as such (not written).
pub(crate) fn outside_runs(config_dir: &Path) -> Vec<LiveRun> {
    let now = Utc::now();
    let me = std::process::id();
    let runs = list(config_dir);
    let finished = finished_here(&runs, me);
    runs.into_iter()
        .filter(|(_, r)| r.pid != me)
        .map(|(_, mut r)| {
            if health(&r, now) == Health::Interrupted {
                r.state = State::Failed;
                r.interrupted = true;
            }
            r
        })
        .filter(|r| !taken_up_again(r, &finished))
        .collect()
}

/// The chats this window has finished a reply in, with when the latest such reply started.
fn finished_here(
    runs: &[(std::path::PathBuf, LiveRun)],
    me: u32,
) -> HashMap<String, DateTime<Utc>> {
    let mut latest = HashMap::new();
    for (_, run) in runs {
        if run.pid != me || run.state != State::Done {
            continue;
        }
        if let Some(chat) = &run.conversation_id {
            let at = latest.entry(chat.clone()).or_insert(run.started_at);
            *at = (*at).max(run.started_at);
        }
    }
    latest
}

/// An interrupted run whose chat went on to a finished reply is no unfinished work.
fn taken_up_again(run: &LiveRun, finished: &HashMap<String, DateTime<Utc>>) -> bool {
    run.interrupted
        && run
            .conversation_id
            .as_ref()
            .and_then(|chat| finished.get(chat))
            .is_some_and(|at| *at > run.started_at)
}

/// Everything run `id` streamed so far, for a window that opens it mid-run, ending with its end
/// when it ended.
pub(crate) fn events_so_far(config_dir: &Path, id: &str) -> Vec<Value> {
    // A run's id is a UUID: anything else names no folder of the registry.
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_hexdigit() || c == '-') {
        return Vec::new();
    }
    let Some(run) = outside_runs(config_dir).into_iter().find(|r| r.id == id) else {
        return Vec::new();
    };
    let path = super::root(config_dir).join(id).join(EVENTS_FILE);
    let mut events: Vec<Value> = read_events(&path, 0)
        .0
        .into_iter()
        .filter(|l| chat_event(&l.event))
        .map(|l| as_run(l.event, id))
        .collect();
    if run.state.ended() && !events.iter().any(is_end) {
        events.push(closing(&run));
    }
    events
}

impl Watched {
    /// Reads the registry once: new events of each outside run, ends written for runs whose
    /// process went away, and the list when it changed. Runs of process `me` (this app's own
    /// turns, already on screen) are left out.
    pub(crate) fn scan(&self, config_dir: &Path, me: u32, now: DateTime<Utc>) -> Scan {
        let mut scan = Scan::default();
        let mut runs = self.runs.lock().unwrap_or_else(|p| p.into_inner());
        let mut outside = Vec::new();
        let all = list(config_dir);
        let finished = finished_here(&all, me);
        for (dir, mut run) in all.into_iter().filter(|(_, r)| r.pid != me) {
            let health = health(&run, now);
            if health == Health::Interrupted {
                close_interrupted(&dir, &mut run, now);
            }
            let first = !runs.contains_key(&run.id);
            let seen = runs.entry(run.id.clone()).or_default();
            // A run that had ended before the app first saw it is listed, not replayed.
            if first && health == Health::Ended {
                seen.closed = true;
            }
            if !seen.closed {
                let (lines, offset) = read_events(&dir.join(EVENTS_FILE), seen.offset);
                seen.offset = offset;
                for line in lines.into_iter().filter(|l| chat_event(&l.event)) {
                    let event = as_run(line.event, &run.id);
                    seen.closed |= is_end(&event);
                    scan.events.push(event);
                }
                if run.state.ended() && !seen.closed {
                    scan.events.push(closing(&run));
                    seen.closed = true;
                }
            }
            scan.busy |= !run.state.ended();
            if !taken_up_again(&run, &finished) {
                outside.push(run);
            }
        }
        runs.retain(|id, _| outside.iter().any(|r| &r.id == id));
        let mut last = self.last_list.lock().unwrap_or_else(|p| p.into_inner());
        if *last != outside {
            *last = outside.clone();
            scan.list = Some(outside);
        }
        scan
    }
}

/// Starts following the registry for the app's lifetime.
pub(crate) fn start(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut cleaned = Instant::now();
        loop {
            let handle = app.clone();
            let busy = tokio::task::spawn_blocking(move || tick(&handle))
                .await
                .unwrap_or(false);
            if cleaned.elapsed() >= CLEAN_EVERY {
                cleaned = Instant::now();
                if let Ok(dir) = crate::settings::get_config_dir(&app) {
                    tokio::task::spawn_blocking(move || super::clean(&dir, Utc::now()));
                }
            }
            tokio::time::sleep(if busy { BUSY_POLL } else { IDLE_POLL }).await;
        }
    });
}

/// One poll, sent to the page.
fn tick(app: &AppHandle) -> bool {
    let Ok(dir) = crate::settings::get_config_dir(app) else {
        return false;
    };
    let watched = app.state::<crate::chat::ChatState>().part::<Watched>();
    let scan = watched.scan(&dir, std::process::id(), Utc::now());
    if let Some(list) = &scan.list {
        if let Err(e) = app.emit(LIST_EVENT, list) {
            log::warn!("could not send the live runs: {e}");
        }
    }
    for event in scan.events {
        if let Err(e) = app.emit(crate::chat::EVENT, event) {
            log::warn!("could not send a live run's event: {e}");
        }
    }
    scan.busy
}
