//! Writing a run into the registry: [`Recorder`] keeps one run's folder (its `run.json`, the
//! heartbeat, and the events), and [`RecordingHost`] feeds it from any [`Host`], so no executor
//! changes inside (design §2.1).
//!
//! The run's process is the folder's only writer. `run.json` is replaced whole at every change
//! of state and every [`HEARTBEAT`]; each event is one appended line, sealed on its own when
//! encryption is on. Text pieces are joined for up to 200 ms so the disk is not written for every
//! token, and past 20 MB only steps and the end are kept.
//!
//! **For the headless code mode** (branch `feat/harness-bench`): start a recorder with
//! `Recorder::start(dir, Start { kind: Kind::Code, origin: Origin::Terminal, workspace: Some(…),
//! events: true, .. })` in the real data folder, wrap the run's host in `RecordingHost::new`, and
//! call `finish` with how it ended; [`recording_wanted`] reads `--no-record`.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

use chrono::Utc;
use serde_json::Value;

use super::{
    private_file, root, write_run, Cost, EventLine, Kind, LiveRun, Origin, State, Step, Tokens,
    Transcript, Workspace, EVENTS_FILE, FORMAT_VERSION, HEARTBEAT,
};
use crate::chat::engine::ChatEvent;
use crate::chat::error::ChatError;
use crate::chat::host::Host;
use crate::chat::tools::ChatTool;
use crate::tools::allowed_folder::AllowedFolder;
use crate::tools::registry::ApprovalDecision;

/// How long text pieces are joined before they are written.
const JOIN: Duration = Duration::from_millis(200);
/// Past this size, the log keeps steps and the end but no more text.
const LOG_CAP: u64 = 20 * 1024 * 1024;
/// A title is cut to this many characters in a finished headless run's summary.
const SUMMARY_TITLE: usize = 60;

/// Whether this command line wants its run recorded: not with `--no-record`, nor with
/// `CORTEX_NO_RECORD=1` in the environment (for scripts).
pub(crate) fn recording_wanted(args: &[String]) -> bool {
    !args.iter().any(|a| a == "--no-record")
        && std::env::var("CORTEX_NO_RECORD").map_or(true, |v| v.is_empty() || v == "0")
}

/// What a run is, when it starts.
pub(crate) struct Start {
    pub kind: Kind,
    pub origin: Origin,
    /// Empty for a confidential chat; later `title` events then change nothing.
    pub title: String,
    pub model: String,
    pub conversation: Option<String>,
    pub workspace: Option<Workspace>,
    /// Whether to write `events.jsonl` (runs outside the window).
    pub events: bool,
    /// Whether the title may follow the conversation's `title` events.
    pub titled_by_events: bool,
}

/// The log being written: its next sequence number, its size, and text waiting to be joined.
#[derive(Default)]
struct Log {
    seq: u64,
    bytes: u64,
    /// A `text` or `reasoning` event and when its first piece came.
    pending: Option<(Value, Instant)>,
    /// How the run's own events said it ended (`done`, `error`), if they did.
    ending: Option<Value>,
}

struct Inner {
    dir: PathBuf,
    events: bool,
    titled_by_events: bool,
    run: Mutex<LiveRun>,
    log: Mutex<Log>,
    finished: Mutex<bool>,
}

impl Inner {
    fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
        m.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn save(&self) {
        let run = Self::lock(&self.run);
        if let Err(e) = write_run(&self.dir, &run) {
            log::warn!("could not update the live run {}: {e}", run.id);
        }
    }

    fn heartbeat(&self) {
        Self::lock(&self.run).heartbeat_at = Utc::now();
        self.save();
    }

    fn append(&self, log: &mut Log, event: Value) {
        if !self.events {
            return;
        }
        let kind = event
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if log.bytes > LOG_CAP && matches!(kind, "text" | "reasoning") {
            return;
        }
        log.seq += 1;
        let line = EventLine {
            v: FORMAT_VERSION,
            seq: log.seq,
            at: Utc::now(),
            event,
        };
        let path = self.dir.join(EVENTS_FILE);
        let written = serde_json::to_string(&line)
            .map_err(std::io::Error::other)
            .and_then(|json| {
                crate::chat::at_rest::with_sealed_line(&path, &json, |mut sealed| {
                    let mut file = std::fs::OpenOptions::new()
                        .create(true)
                        .append(true)
                        .open(&path)?;
                    // One write per line, so a reader sees a line whole or not at all.
                    sealed.push('\n');
                    file.write_all(sealed.as_bytes())?;
                    if log.bytes == 0 {
                        private_file(&path);
                    }
                    Ok(sealed.len() as u64)
                })
            });
        match written {
            Ok(n) => log.bytes += n,
            Err(e) => log::warn!("could not record a live-run event: {e}"),
        }
    }

    /// Writes the joined text, if any.
    fn flush(&self, log: &mut Log) {
        if let Some((event, _)) = log.pending.take() {
            self.append(log, event);
        }
    }

    /// The joined text, if it has waited long enough.
    fn flush_old(&self) {
        let mut log = Self::lock(&self.log);
        if log
            .pending
            .as_ref()
            .is_some_and(|(_, at)| at.elapsed() >= JOIN)
        {
            self.flush(&mut log);
        }
    }

    fn event(&self, event: &ChatEvent) {
        self.observe(event);
        let Ok(value) = serde_json::to_value(event) else {
            return;
        };
        let kind = value
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let mut log = Self::lock(&self.log);
        if matches!(kind.as_str(), "done" | "error") {
            log.ending = Some(value.clone());
        }
        if matches!(kind.as_str(), "text" | "reasoning") {
            if let Some((pending, _)) = log.pending.as_mut() {
                if pending.get("type").and_then(Value::as_str) == Some(kind.as_str()) {
                    let joined = format!(
                        "{}{}",
                        pending
                            .get("text")
                            .and_then(Value::as_str)
                            .unwrap_or_default(),
                        value
                            .get("text")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                    );
                    pending["text"] = Value::String(joined);
                    return;
                }
            }
            self.flush(&mut log);
            log.pending = Some((value, Instant::now()));
            return;
        }
        self.flush(&mut log);
        self.append(&mut log, value);
    }

    /// What an event changes in `run.json`; written at the next heartbeat.
    fn observe(&self, event: &ChatEvent) {
        let mut run = Self::lock(&self.run);
        match event {
            ChatEvent::Usage { usage, .. } => {
                run.tokens = Tokens {
                    input: usage.input_tokens,
                    output: usage.output_tokens,
                    cached: run.tokens.cached,
                };
                run.cost = Cost {
                    usd: usage.cost,
                    known: usage.cost > 0.0,
                };
            }
            ChatEvent::ToolStart { name, .. } => {
                let n = run.step.as_ref().map_or(0, |s| s.n) + 1;
                run.step = Some(Step {
                    n,
                    label: name.clone(),
                });
            }
            ChatEvent::Title { title, .. } if self.titled_by_events => {
                run.title = title.chars().take(SUMMARY_TITLE * 2).collect();
            }
            _ => {}
        }
    }

    /// Ends the run once: the closing event when the run's own events had none, the state, and
    /// for a run that keeps no history (`-p`), only a short summary.
    fn finish(&self, state: State, message: Option<&str>, summary_only: bool) {
        {
            let mut finished = Self::lock(&self.finished);
            if *finished {
                return;
            }
            *finished = true;
        }
        let id = Self::lock(&self.run).id.clone();
        {
            let mut log = Self::lock(&self.log);
            self.flush(&mut log);
            if log.ending.is_none() {
                let conversation = format!("run:{id}");
                let closing = match (state, message) {
                    (State::Failed, Some(m)) => {
                        serde_json::json!({"type": "error", "conversationId": conversation, "message": m})
                    }
                    _ => {
                        serde_json::json!({"type": "done", "conversationId": conversation, "cancelled": state == State::Stopped})
                    }
                };
                self.append(&mut log, closing);
            }
        }
        {
            let mut run = Self::lock(&self.run);
            let now = Utc::now();
            run.state = state;
            run.waiting = None;
            run.control = false;
            run.ended_at = Some(now);
            run.heartbeat_at = now;
            if summary_only {
                run.title = run.title.chars().take(SUMMARY_TITLE).collect();
                run.transcript = Transcript::default();
            }
        }
        if summary_only {
            let _ = std::fs::remove_file(self.dir.join(EVENTS_FILE));
            let _ = std::fs::remove_file(self.dir.join(super::control::FILE));
        }
        self.save();
    }
}

impl Drop for Inner {
    /// A run dropped without its end (a panic, an early return) is recorded as stopped.
    fn drop(&mut self) {
        self.finish(State::Stopped, None, false);
    }
}

/// One run in the registry. Clones share the run.
#[derive(Clone)]
pub(crate) struct Recorder {
    inner: Arc<Inner>,
}

impl Recorder {
    /// Makes the run's folder and its first `run.json`, and starts the heartbeat. `None` when the
    /// folder cannot be written: with the data folder locked, one line on standard error says
    /// the run is not recorded, and the run goes on.
    pub(crate) fn start(config_dir: &Path, start: Start) -> Option<Recorder> {
        let id = uuid::Uuid::now_v7().to_string();
        let dir = root(config_dir).join(&id);
        let made =
            std::fs::create_dir_all(root(config_dir)).and_then(|()| std::fs::create_dir(&dir));
        if let Err(e) = made {
            log::warn!("could not make a live-run folder: {e}");
            return None;
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let _ = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700));
        }
        let now = Utc::now();
        let run = LiveRun {
            format_version: FORMAT_VERSION,
            id: id.clone(),
            kind: start.kind,
            origin: start.origin,
            tool: "cortex".into(),
            title: start.title,
            model: start.model,
            workspace: start.workspace,
            conversation_id: start.conversation.clone(),
            state: State::Running,
            step: None,
            waiting: None,
            decided_by: None,
            cost: Cost::default(),
            tokens: Tokens::default(),
            started_at: now,
            heartbeat_at: now,
            ended_at: None,
            pid: std::process::id(),
            pid_started_at: super::own_start(),
            transcript: Transcript {
                events: start.events.then(|| EVENTS_FILE.to_string()),
                conversation: start.conversation,
                external: None,
            },
            control: false,
            interrupted: false,
            unverified: None,
        };
        if let Err(e) = write_run(&dir, &run) {
            let _ = std::fs::remove_dir_all(&dir);
            if e.kind() == std::io::ErrorKind::PermissionDenied {
                eprintln!("cortex: this run is not shown in the app: {e}");
            } else {
                log::warn!("could not record a live run: {e}");
            }
            return None;
        }
        let inner = Arc::new(Inner {
            dir,
            events: start.events,
            titled_by_events: start.titled_by_events,
            run: Mutex::new(run),
            log: Mutex::new(Log::default()),
            finished: Mutex::new(false),
        });
        if start.events {
            // The stream starts as a window's does, so a reader draws it from the first line.
            let started =
                serde_json::json!({"type": "started", "conversationId": format!("run:{id}")});
            inner.append(&mut Inner::lock(&inner.log), started);
        }
        beat(Arc::downgrade(&inner));
        Some(Recorder { inner })
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn id(&self) -> String {
        Inner::lock(&self.inner.run).id.clone()
    }

    /// The run's folder.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn dir(&self) -> &Path {
        &self.inner.dir
    }

    pub(crate) fn event(&self, event: &ChatEvent) {
        self.inner.event(event);
    }

    pub(super) fn listen(&self) {
        Inner::lock(&self.inner.run).control = true;
        self.inner.save();
    }

    pub(super) fn card(&self, card: Option<Value>, who: Option<super::DecisionSource>) {
        let waiting = card.is_some();
        {
            let mut run = Inner::lock(&self.inner.run);
            run.waiting = card;
            run.decided_by = who;
        }
        self.waiting(waiting);
    }

    pub(super) fn log_control(&self, mut event: Value) {
        event["conversationId"] = format!("run:{}", self.id()).into();
        let mut log = Inner::lock(&self.inner.log);
        self.inner.flush(&mut log);
        self.inner.append(&mut log, event);
    }

    /// The run waits for an approval (`true`) or goes on.
    pub(crate) fn waiting(&self, waiting: bool) {
        Inner::lock(&self.inner.run).state = if waiting {
            State::Waiting
        } else {
            State::Running
        };
        self.inner.save();
    }

    /// Ends the run as its own events said (a `done`, cancelled or not, or an `error`), or as
    /// done when they said nothing.
    pub(crate) fn finish_as_events_say(&self) {
        let ending = Inner::lock(&self.inner.log).ending.clone();
        let state = match ending
            .as_ref()
            .and_then(|e| e.get("type"))
            .and_then(Value::as_str)
        {
            Some("error") => State::Failed,
            _ if ending
                .as_ref()
                .and_then(|e| e.get("cancelled"))
                .and_then(Value::as_bool)
                == Some(true) =>
            {
                State::Stopped
            }
            _ => State::Done,
        };
        self.inner.finish(state, None, false);
    }

    pub(crate) fn unverified(&self, reason: crate::chat::code::Unverified, summary_only: bool) {
        Inner::lock(&self.inner.run).unverified = Some(reason);
        let state = if reason.blocks() {
            State::Stopped
        } else {
            State::Done
        };
        self.finish(state, None, summary_only);
    }

    /// Ends the run with `state`; `message` says why it failed. `summary_only` drops the events
    /// and keeps a short `run.json` (a `-p` run keeps nothing else, design §2.3).
    pub(crate) fn finish(&self, state: State, message: Option<&str>, summary_only: bool) {
        self.inner.finish(state, message, summary_only);
    }
}

/// Renews the heartbeat every [`HEARTBEAT`] and writes joined text after 200 ms, until the run
/// ends or its recorder is dropped. It runs on the async runtime the run already uses.
fn beat(inner: Weak<Inner>) {
    tauri::async_runtime::spawn(async move {
        let mut last = Instant::now();
        loop {
            tokio::time::sleep(JOIN).await;
            let Some(inner) = inner.upgrade() else {
                return;
            };
            if *Inner::lock(&inner.finished) {
                return;
            }
            inner.flush_old();
            if last.elapsed() >= HEARTBEAT {
                last = Instant::now();
                inner.heartbeat();
            }
        }
    });
}

/// A [`Host`] that records the run it hosts: every event goes to the host it wraps and to the
/// recorder, and approvals mark the run as waiting. Without a recorder it only forwards.
pub(crate) struct RecordingHost<H: Host> {
    pub(super) questions: Option<Arc<super::questions::Questions>>,
    inner: Arc<H>,
    recorder: Option<Recorder>,
}

impl<H: Host> RecordingHost<H> {
    pub(crate) fn new(inner: Arc<H>, recorder: Option<Recorder>) -> Self {
        Self {
            inner,
            recorder,
            questions: None,
        }
    }

    /// The wrapped host's approvals call its own `waiting`, not this one's: the run is marked
    /// here around each approval.
    fn mark_waiting(&self, waiting: bool) {
        if let Some(r) = &self.recorder {
            r.waiting(waiting);
        }
    }
}

// async-trait's generated methods trip this lint on current clippy; the futures are awaited.
#[allow(clippy::double_must_use)]
#[async_trait::async_trait]
impl<H: Host + 'static> Host for RecordingHost<H> {
    fn config_dir(&self) -> Result<PathBuf, ChatError> {
        self.inner.config_dir()
    }

    fn emit(&self, event: ChatEvent) {
        if let Some(r) = &self.recorder {
            r.event(&event);
        }
        self.inner.emit(event);
    }

    fn chat_state(&self) -> &crate::chat::ChatState {
        self.inner.chat_state()
    }

    fn registry(&self) -> &crate::tools::registry::ToolRegistry {
        self.inner.registry()
    }

    async fn connect_model(
        &self,
        reference: &str,
    ) -> Result<rig_core::DynModel<rig_core::operation::Completion>, ChatError> {
        self.inner.connect_model(reference).await
    }

    async fn approve(
        &self,
        tool: &ChatTool,
        input: &Value,
        reason: Option<&str>,
    ) -> ApprovalDecision {
        if self.questions.is_some() {
            return self
                .approve_why(tool, input, &crate::chat::approval::Why::note(reason))
                .await;
        }
        self.mark_waiting(true);
        let decision = self.inner.approve(tool, input, reason).await;
        self.mark_waiting(false);
        decision
    }

    async fn approve_why(
        &self,
        tool: &ChatTool,
        input: &Value,
        why: &crate::chat::approval::Why,
    ) -> ApprovalDecision {
        if let Some(q) = &self.questions {
            return q.ask(tool, input, why).await;
        }
        self.mark_waiting(true);
        let decision = self.inner.approve_why(tool, input, why).await;
        self.mark_waiting(false);
        decision
    }

    fn act_as(&self, agent: Option<&str>) {
        self.inner.act_as(agent);
    }

    fn waiting(&self, why: Option<crate::chat::code::Waiting>) {
        self.mark_waiting(why.is_some());
        self.inner.waiting(why);
    }

    fn notify(&self, title: &str, body: &str) {
        self.inner.notify(title, body);
    }

    fn app(&self) -> Option<&tauri::AppHandle> {
        self.inner.app()
    }

    fn webhook_turn(&self) -> Option<&Arc<crate::chat::engine::WebhookTurn>> {
        self.inner.webhook_turn()
    }

    fn code_folders(&self) -> Vec<AllowedFolder> {
        self.inner.code_folders()
    }
}
