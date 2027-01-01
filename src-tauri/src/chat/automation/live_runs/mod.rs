//! The live-run registry (R6.24, `docs/execucoes-partilhadas.md` §2): every run, wherever it
//! runs (the window, a routine, `cortex-desktop -p`, the terminal chat), keeps a folder
//! `chat/live-runs/<id>/` while it runs, so another process (the app opened later, the purge at
//! start) knows it runs and can follow it.
//!
//! The format is a promise (`liveRuns` version 1 in `data-format.json`): `run.json` carries
//! `formatVersion`, each log line a `v`. The executor owns the summary and event log. The
//! window appends to `control.jsonl` and closes interrupted runs after the executor is gone.
//!
//! This module reads the registry: a run's record, whether its process still lives, the
//! conversations of live runs, and the clean-up of runs that ended a day ago.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub(crate) mod control;
mod questions;
pub(crate) mod recorder;
pub(crate) mod watch;
mod writers;

pub(crate) use recorder::{recording_wanted, Recorder, RecordingHost, Start};
pub(crate) use writers::{run_app_turn, run_window_turn, terminal_recorder, title_of};

#[cfg(test)]
mod tests;

/// The version of `run.json` and of each event line this code writes and reads.
pub(crate) const FORMAT_VERSION: u32 = 1;
/// How often a running run renews `heartbeatAt`.
pub(crate) const HEARTBEAT: Duration = Duration::from_secs(5);
/// A run silent for longer is interrupted, whatever its process says (Windows has no process
/// check here, and a frozen process heartbeats no more than a dead one).
pub(crate) const STALE: Duration = Duration::from_secs(60);
/// How long the folder of a run that ended is kept, for the Activity list's "Ended".
pub(crate) const KEEP_ENDED: Duration = Duration::from_secs(24 * 3600);
pub(crate) const RUN_FILE: &str = "run.json";
pub(crate) const EVENTS_FILE: &str = "events.jsonl";

/// What a run is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(rename = "LiveRunKind"))]
pub enum Kind {
    Chat,
    Code,
    Headless,
    Eval,
    Routine,
    External,
}

/// Where it was started.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(
    feature = "typescript",
    derive(ts_rs::TS),
    ts(rename = "LiveRunOrigin")
)]
pub enum Origin {
    /// The window.
    App,
    /// `cortex-desktop -p`, the terminal chat.
    Terminal,
    /// A scheduled task.
    Routine,
    /// Another tool (R13.15 and later).
    External,
}

/// Where the run stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(rename = "LiveRunState"))]
pub enum State {
    Starting,
    Running,
    /// Waiting for an approval.
    Waiting,
    Done,
    Failed,
    Stopped,
}

impl State {
    pub(crate) fn ended(self) -> bool {
        matches!(self, State::Done | State::Failed | State::Stopped)
    }
}

/// The repository a code run works in.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[cfg_attr(
    feature = "typescript",
    derive(ts_rs::TS),
    ts(rename = "LiveRunWorkspace")
)]
pub struct Workspace {
    pub folder: Option<String>,
    pub repo: Option<String>,
    pub branch: Option<String>,
    pub worktree: Option<String>,
}

/// The step the run is on.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(rename = "LiveRunStep"))]
pub struct Step {
    pub n: u32,
    pub label: String,
}

/// What the run cost; `known: false` is "Cost unknown", never $0 (R6.23).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(rename = "LiveRunCost"))]
pub struct Cost {
    pub usd: f64,
    pub known: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[cfg_attr(
    feature = "typescript",
    derive(ts_rs::TS),
    ts(rename = "LiveRunTokens")
)]
pub struct Tokens {
    #[cfg_attr(feature = "typescript", ts(type = "number"))]
    pub input: u64,
    #[cfg_attr(feature = "typescript", ts(type = "number"))]
    pub output: u64,
    #[cfg_attr(feature = "typescript", ts(type = "number"))]
    pub cached: u64,
}

/// Where the run's conversation is.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[cfg_attr(
    feature = "typescript",
    derive(ts_rs::TS),
    ts(rename = "LiveRunTranscript")
)]
pub struct Transcript {
    /// `events.jsonl`, when the run writes it.
    pub events: Option<String>,
    pub conversation: Option<String>,
    /// Another tool's own transcript file (R13.16).
    pub external: Option<String>,
}

/// `run.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct LiveRun {
    pub format_version: u32,
    pub id: String,
    pub kind: Kind,
    pub origin: Origin,
    /// `cortex`, or the external tool (`claude-code`, `codex`, `acp:<name>`).
    pub tool: String,
    /// Empty for a confidential chat (R5.10).
    pub title: String,
    pub model: String,
    #[serde(default)]
    pub workspace: Option<Workspace>,
    #[serde(default)]
    pub conversation_id: Option<String>,
    pub state: State,
    #[serde(default)]
    pub step: Option<Step>,
    /// The approval it waits for (R13.13 fills it).
    #[serde(default)]
    #[cfg_attr(feature = "typescript", ts(type = "unknown"))]
    pub waiting: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub decided_by: Option<DecisionSource>,
    #[serde(default)]
    pub cost: Cost,
    #[serde(default)]
    pub tokens: Tokens,
    pub started_at: DateTime<Utc>,
    pub heartbeat_at: DateTime<Utc>,
    #[serde(default)]
    pub ended_at: Option<DateTime<Utc>>,
    pub pid: u32,
    /// When the process started, so a reused process id is told apart.
    #[serde(default)]
    pub pid_started_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub transcript: Transcript,
    /// Whether the run reads `control.jsonl` (R13.13).
    #[serde(default)]
    pub control: bool,
    /// Its process went away before it ended; the app wrote the end for it.
    #[serde(default)]
    pub interrupted: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub unverified: Option<crate::chat::code::Unverified>,
}

/// Kept in the summary so a quick exit cannot hide the terminal decision.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(
    feature = "typescript",
    derive(ts_rs::TS),
    ts(rename = "RunDecisionSource")
)]
pub enum DecisionSource {
    App,
    Terminal,
    Clock,
}

/// One line of `events.jsonl`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct EventLine {
    pub v: u32,
    pub seq: u64,
    pub at: DateTime<Utc>,
    pub event: Value,
}

/// `chat/live-runs`.
pub(crate) fn root(config_dir: &Path) -> PathBuf {
    crate::chat::store::chat_dir(config_dir).join("live-runs")
}

/// The run's record, when its folder holds one this code can read.
pub(crate) fn read_run(dir: &Path) -> Option<LiveRun> {
    let text = crate::chat::at_rest::read_to_string(dir.join(RUN_FILE)).ok()?;
    serde_json::from_str::<LiveRun>(&text)
        .ok()
        .filter(|r| r.format_version == FORMAT_VERSION)
}

/// Writes `run.json` whole: a temporary file renamed over it, so a reader never sees half.
pub(crate) fn write_run(dir: &Path, run: &LiveRun) -> std::io::Result<()> {
    let text = serde_json::to_string_pretty(run).map_err(std::io::Error::other)?;
    let path = dir.join(RUN_FILE);
    let tmp = dir.join("run.json.tmp");
    crate::chat::at_rest::with_stored_bytes(&path, text.as_bytes(), |bytes| {
        std::fs::write(&tmp, bytes)?;
        private_file(&tmp);
        std::fs::rename(&tmp, &path)
    })
}

/// Only this user reads a run's files (Unix; elsewhere the data folder is the profile's).
pub(crate) fn private_file(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
    }
    #[cfg(not(unix))]
    let _ = path;
}

/// Every run folder with its record; folders without a readable record are left out.
pub(crate) fn list(config_dir: &Path) -> Vec<(PathBuf, LiveRun)> {
    let Ok(entries) = std::fs::read_dir(root(config_dir)) else {
        return Vec::new();
    };
    let mut runs: Vec<(PathBuf, LiveRun)> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .filter_map(|p| read_run(&p).map(|r| (p, r)))
        .collect();
    runs.sort_by_key(|(_, r)| r.started_at);
    runs
}

/// How a run that says it runs is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Health {
    /// It ended (its own record says so).
    Ended,
    Alive,
    /// Its process is gone, or it has been silent longer than [`STALE`].
    Interrupted,
}

pub(crate) fn health(run: &LiveRun, now: DateTime<Utc>) -> Health {
    if run.state.ended() {
        return Health::Ended;
    }
    let silent = (now - run.heartbeat_at).to_std().unwrap_or_default();
    if silent > STALE || process_gone(run.pid, run.pid_started_at) {
        Health::Interrupted
    } else {
        Health::Alive
    }
}

/// Writes the end of a run whose process went away: failed, interrupted, ended now. The app
/// never stops the process itself.
pub(crate) fn close_interrupted(dir: &Path, run: &mut LiveRun, now: DateTime<Utc>) {
    run.state = State::Failed;
    run.interrupted = true;
    run.control = false;
    run.waiting = None;
    run.ended_at = Some(now);
    if let Err(e) = write_run(dir, run) {
        log::warn!("could not mark the interrupted run {}: {e}", run.id);
    }
}

/// The conversations of runs still going: the purge at start keeps them (§1.4 of the design).
pub(crate) fn live_conversations(config_dir: &Path) -> HashSet<String> {
    let now = Utc::now();
    list(config_dir)
        .into_iter()
        .filter(|(_, r)| health(r, now) == Health::Alive)
        .filter_map(|(_, r)| r.conversation_id)
        .collect()
}

/// Deletes the temporary conversations a previous session left, except live runs'.
pub(crate) fn purge_temporary(config_dir: &Path) {
    let temporary = cortex_store::index::temporary(config_dir);
    if crate::chat::kept_here::remember(config_dir, temporary).is_ok() {
        crate::chat::store::purge_temporary(config_dir, &live_conversations(config_dir));
    }
}

/// Marks runs whose process went away as interrupted, and deletes the folders of runs that ended
/// more than [`KEEP_ENDED`] ago (and of folders with no readable record, as old). Live runs are
/// never touched, nor is anything while the key is missing: an encrypted record then looks
/// unreadable. Returns how many folders were deleted.
pub(crate) fn clean(config_dir: &Path, now: DateTime<Utc>) -> usize {
    if crate::chat::at_rest::lock_reason(config_dir).is_some() {
        return 0;
    }
    let Ok(entries) = std::fs::read_dir(root(config_dir)) else {
        return 0;
    };
    let keep = chrono::Duration::from_std(KEEP_ENDED).unwrap_or_default();
    let mut deleted = 0;
    for dir in entries.flatten().map(|e| e.path()).filter(|p| p.is_dir()) {
        let ended_at = match read_run(&dir) {
            Some(mut run) => match health(&run, now) {
                Health::Alive => continue,
                Health::Interrupted => {
                    close_interrupted(&dir, &mut run, now);
                    continue;
                }
                Health::Ended => run.ended_at.unwrap_or(run.heartbeat_at),
            },
            // Unreadable (another format, or never finished being made): by its age on disk.
            None => match std::fs::metadata(&dir).and_then(|m| m.modified()) {
                Ok(at) => DateTime::<Utc>::from(at),
                Err(_) => continue,
            },
        };
        if now - ended_at > keep && std::fs::remove_dir_all(&dir).is_ok() {
            deleted += 1;
        }
    }
    deleted
}

/// The complete lines of `events.jsonl` from byte `offset`, opened and parsed, and the offset
/// after the last complete line. A last line still being written is left for the next read;
/// lines of another version, or that do not open, are skipped.
pub(crate) fn read_events(path: &Path, offset: u64) -> (Vec<EventLine>, u64) {
    use std::io::{Read as _, Seek as _, SeekFrom};
    let Ok(mut file) = std::fs::File::open(path) else {
        return (Vec::new(), offset);
    };
    let mut bytes = Vec::new();
    if file.seek(SeekFrom::Start(offset)).is_err() || file.read_to_end(&mut bytes).is_err() {
        return (Vec::new(), offset);
    }
    let Some(end) = bytes.iter().rposition(|b| *b == b'\n') else {
        return (Vec::new(), offset);
    };
    let lines = String::from_utf8_lossy(&bytes[..end])
        .lines()
        .filter(|l| !l.trim().is_empty())
        .filter_map(|l| crate::chat::at_rest::open_line(l).ok())
        .filter_map(|l| serde_json::from_str::<EventLine>(&l).ok())
        .filter(|l| l.v == FORMAT_VERSION)
        .collect();
    (lines, offset + end as u64 + 1)
}

/// When this process started, as the registry records it (`pidStartedAt`).
pub(crate) fn own_start() -> Option<DateTime<Utc>> {
    process_start(std::process::id())
}

/// When process `pid` started, where the platform tells: Linux's `/proc`.
#[cfg(target_os = "linux")]
fn process_start(pid: u32) -> Option<DateTime<Utc>> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    // The command name is in parentheses and may hold spaces; fields count from after it.
    let after = &stat[stat.rfind(')')? + 2..];
    let ticks: u64 = after.split_whitespace().nth(19)?.parse().ok()?;
    let boot: i64 = std::fs::read_to_string("/proc/stat")
        .ok()?
        .lines()
        .find_map(|l| l.strip_prefix("btime "))?
        .trim()
        .parse()
        .ok()?;
    // SAFETY: sysconf only reads a constant of the system.
    let hz = unsafe { libc::sysconf(libc::_SC_CLK_TCK) }.max(1) as u64;
    DateTime::from_timestamp(boot + (ticks / hz) as i64, 0)
}

#[cfg(not(target_os = "linux"))]
fn process_start(_pid: u32) -> Option<DateTime<Utc>> {
    None
}

/// Whether process `pid` is gone, or is another process that reused its number.
fn process_gone(pid: u32, started: Option<DateTime<Utc>>) -> bool {
    if pid == std::process::id() {
        return false;
    }
    #[cfg(target_os = "linux")]
    {
        match process_start(pid) {
            None => !Path::new(&format!("/proc/{pid}")).exists(),
            // A second either way: the start time is counted in clock ticks.
            Some(now) => started.is_some_and(|s| (now - s).num_seconds().abs() > 2),
        }
    }
    #[cfg(all(unix, not(target_os = "linux")))]
    {
        let _ = started;
        // SAFETY: signal 0 sends nothing; it only asks whether the process exists.
        let alive = unsafe { libc::kill(pid as libc::pid_t, 0) } == 0
            || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM);
        !alive
    }
    #[cfg(windows)]
    {
        // No check: the heartbeat alone decides (STALE).
        let _ = started;
        false
    }
}
