//! Rolling local navigation index. Only opaque identities and instants go on disk;
//! callers resolve permissions, titles and destinations afresh before counting.

use crate::{
    settings_file::{read_json, Storage},
    store,
};
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub enum Source {
    Chat,
    Task {
        list: String,
    },
    Code {
        repo: String,
    },
    Merge {
        repo: String,
    },
    Run {
        chat: String,
        agent: Option<String>,
        task: Option<String>,
        report: Option<(String, String)>,
    },
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Event {
    pub id: String,
    pub at: DateTime<Utc>,
    pub project: Option<String>,
    pub source: Source,
    pub target: String,
}

#[derive(Default, Deserialize, Serialize)]
pub struct History {
    pub since: Option<DateTime<Utc>>,
    pub events: Vec<Event>,
    pub incomplete: bool,
}

impl History {
    pub fn add(&mut self, event: Event) {
        if self.events.iter().any(|e| e.id == event.id) {
            return;
        }
        self.since = Some(self.since.map_or(event.at, |t| t.min(event.at)));
        self.events.push(event);
    }
}

// Serialize writers across the window and terminal processes. Never replace an
// unreadable index with an empty one or propagate an indexing error to an action.
pub fn change<T>(dir: &Path, edit: impl FnOnce(&mut History) -> (T, bool)) -> Result<T, String> {
    let root = store::chat_dir(dir);
    let path = root.join("activity-days.json");
    let gap = root.join("activity-days.incomplete");
    let _guard = crate::file_lock::hold(&path);
    let result = (|| {
        std::fs::create_dir_all(&root).ok()?;
        let lock = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(root.join("activity-days.lock"))
            .ok()?;
        lock.lock().ok()?;
        let mut history: History = read_json(&path, Storage::Sealed).ok()?.unwrap_or_default();
        history.incomplete |= gap.exists();
        let size = history.events.len();
        let cutoff = Utc::now() - Duration::days(366);
        history.events.retain(|e| e.at >= cutoff);
        history.since = history.since.map(|s| s.max(cutoff));
        let (out, dirty) = edit(&mut history);
        if dirty || size != history.events.len() {
            store::write_json(&path, &history).ok()?;
        }
        Some(out)
    })();
    result.ok_or_else(|| {
        let _ = std::fs::write(gap, []);
        log::warn!("Activity history unavailable");
        "Activity history unavailable".into()
    })
}

pub fn record(dir: &Path, event: Event) {
    let _ = change(dir, |h| (h.add(event), true));
}

pub fn forget_chat(dir: &Path, id: &str) {
    forget(dir, |e| match &e.source {
        Source::Chat => e.target == id,
        Source::Run { chat, .. } => chat == id,
        _ => false,
    });
}

pub fn forget(dir: &Path, removed: impl Fn(&Event) -> bool) {
    if !store::chat_dir(dir).join("activity-days.json").exists() {
        return;
    }
    let _ = change(dir, |h| {
        h.events.retain(|e| !removed(e));
        ((), false)
    });
}
