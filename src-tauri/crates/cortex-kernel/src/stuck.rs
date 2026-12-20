//! Turn-local loop detection. Only fingerprints survive a call, never file contents.

use serde_json::Value;
use std::collections::{hash_map::DefaultHasher, HashSet, VecDeque};
use std::hash::{Hash, Hasher};

pub const NUDGE_MARK: &str = "\n\n[Note from the app: ";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Signal {
    Repeat,
    Cycle,
    Idle,
    Announcement,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Verdict {
    Fine,
    Nudge(String),
    Stop(Signal),
}

#[derive(Debug, Default)]
pub struct StuckGuard {
    recent: VecDeque<(u64, u64)>,
    seen: HashSet<u64>,
    repeats: usize,
    cycle: usize,
    idle: usize,
    announcements: usize,
}

impl StuckGuard {
    pub fn answer(&mut self, announcement: bool) -> Verdict {
        self.announcements = if announcement {
            self.announcements + 1
        } else {
            0
        };
        match self.announcements {
            2 => nudge("You have twice announced work without doing it. Use a tool or explain what blocks you."),
            4.. => Verdict::Stop(Signal::Announcement),
            _ => Verdict::Fine,
        }
    }

    /// Observe the raw result before any nudge or display truncation.
    pub fn record(
        &mut self,
        tool: &str,
        args: &Value,
        output: &str,
        failed: bool,
        tree_changed: Option<bool>,
    ) -> Verdict {
        self.announcements = 0;
        let mut hasher = DefaultHasher::new();
        tool.hash(&mut hasher);
        hash_value(args, &mut hasher);
        let call = hasher.finish();
        let result = fingerprint((failed, output));
        let name = tool.rsplit("__").next().unwrap_or(tool);
        let poll = matches!(
            name,
            "terminal_output" | "terminal_read" | "output" | "wait"
        ) || name.starts_with("wait_")
            || name.ends_with("_wait");
        let same = self
            .recent
            .back()
            .is_some_and(|&(c, r)| c == call && (!poll || r == result));
        self.repeats = if same { self.repeats + 1 } else { 1 };
        let fresh = !failed && self.progress(args, poll, result);
        // Outside a tracked worktree use the file tool's own evidence.
        let changed = tree_changed.unwrap_or_else(|| {
            !failed
                && match name {
                    "fs_edit" | "edit" => {
                        args.get("old_string").is_none()
                            || args.get("old_string") != args.get("new_string")
                    }
                    "fs_write" | "write" => !serde_json::from_str::<Value>(output)
                        .is_ok_and(|v| v["diff"] == "unchanged"),
                    "apply_patch" => true,
                    _ => false,
                }
        });
        let progress = fresh || changed;
        self.idle = if progress { 0 } else { self.idle + 1 };
        self.track_cycle((call, result));

        match (self.repeats, self.cycle, self.idle) {
            (6.., _, _) => Verdict::Stop(Signal::Repeat),
            (_, 18.., _) => Verdict::Stop(Signal::Cycle),
            (_, _, 80..) => Verdict::Stop(Signal::Idle),
            (3, _, _) => nudge(&format!("You called `{tool}` with the same arguments 3 times in a row. Check the result and change approach before call 6.")),
            (_, 12, _) => nudge("The same sequence of calls and results has repeated for 12 steps. Change approach or report the blocker."),
            (_, _, 40) => nudge("No new work or information in 40 steps. Try a different approach or explain what blocks you."),
            _ => Verdict::Fine,
        }
    }

    fn progress(&mut self, args: &Value, poll: bool, result: u64) -> bool {
        if poll {
            return self.seen.insert(fingerprint(("poll", result)));
        }
        let mut fresh = false;
        for key in ["path", "root", "command", "page", "url"] {
            if let Some(value) = args.get(key).and_then(Value::as_str) {
                fresh |= self.seen.insert(fingerprint((key, value.trim())));
            }
        }
        fresh
    }

    // Consecutive overlapping periodic windows extend the same cycle by one call.
    fn track_cycle(&mut self, item: (u64, u64)) {
        if self.recent.len() == 12 {
            self.recent.pop_front();
        }
        self.recent.push_back(item);
        let periodic = self.recent.len() == 12
            && [2, 3]
                .into_iter()
                .any(|period| (period..12).all(|i| self.recent[i] == self.recent[i - period]));
        self.cycle = if periodic {
            (self.cycle + 1).max(12)
        } else {
            0
        };
    }
}

fn nudge(text: &str) -> Verdict {
    Verdict::Nudge(format!("{NUDGE_MARK}{text}]"))
}

fn fingerprint(value: impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

fn hash_value(value: &Value, hasher: &mut DefaultHasher) {
    std::mem::discriminant(value).hash(hasher);
    match value {
        Value::Object(map) => {
            map.len().hash(hasher);
            let mut keys: Vec<_> = map.keys().collect();
            keys.sort_unstable();
            for key in keys {
                key.hash(hasher);
                hash_value(&map[key], hasher);
            }
        }
        Value::Array(items) => {
            items.len().hash(hasher);
            items.iter().for_each(|item| hash_value(item, hasher));
        }
        Value::String(s) => s.trim().hash(hasher),
        other => other.hash(hasher),
    }
}

#[cfg(test)]
mod tests;
