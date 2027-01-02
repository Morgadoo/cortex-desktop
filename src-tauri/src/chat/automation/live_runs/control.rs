//! The window appends one sealed command; the owning turn alone applies it.
use super::{
    health, questions::Questions, read_run, root, Health, Origin, Recorder, RecordingHost,
    FORMAT_VERSION,
};
use crate::chat::{
    at_rest,
    engine::{Finish, TurnRequest},
    error::ChatError,
    host::Host,
    ChatState,
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{
    collections::VecDeque,
    fs::OpenOptions,
    io::{Read, Seek, SeekFrom, Write},
    path::Path,
    sync::{Arc, Mutex},
    time::Duration,
};

pub(super) const FILE: &str = "control.jsonl";

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
#[cfg_attr(
    feature = "typescript",
    derive(ts_rs::TS),
    ts(export, rename = "RunControl")
)]
pub enum Command {
    Stop,
    Steer {
        text: String,
    },
    Queue {
        text: String,
    },
    Approve {
        #[serde(rename = "requestId")]
        request_id: String,
        #[serde(default)]
        always: bool,
    },
    Deny {
        #[serde(rename = "requestId")]
        request_id: String,
    },
}

#[derive(Serialize, Deserialize)]
struct Line {
    v: u32,
    seq: u64,
    at: chrono::DateTime<Utc>,
    #[serde(flatten)]
    command: Command,
}

fn valid(text: &str) -> bool {
    !text.trim().is_empty() && text.len() <= 16_384
}

#[derive(Default)]
pub(crate) struct Writer(Mutex<()>);

impl Writer {
    pub(crate) fn send(&self, config: &Path, id: &str, command: Command) -> Result<(), ChatError> {
        let _guard = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let unavailable = || ChatError::Invalid("This run is no longer available.".into());
        if uuid::Uuid::parse_str(id).is_err() || id.len() != 36 {
            return Err(unavailable());
        }
        let dir = root(config).join(id);
        let run = read_run(&dir).ok_or_else(unavailable)?;
        if run.id != id
            || dir.is_symlink()
            || run.origin != Origin::Terminal
            || !run.control
            || run.pid == std::process::id()
            || health(&run, Utc::now()) != Health::Alive
        {
            return Err(unavailable());
        }
        let allowed = match &command {
            Command::Steer { text } => valid(text),
            Command::Queue { text } => run.kind == super::Kind::Chat && valid(text),
            Command::Approve { request_id, .. } | Command::Deny { request_id } => run
                .waiting
                .as_ref()
                .is_some_and(|c| c["requestId"] == *request_id),
            Command::Stop => true,
        };
        if !allowed {
            return Err(unavailable());
        }
        append(&dir.join(FILE), command).map_err(ChatError::internal)
    }
}

pub(super) fn append(path: &Path, command: Command) -> std::io::Result<()> {
    let mut options = OpenOptions::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600).custom_flags(libc::O_NOFOLLOW);
    }
    if path.is_symlink() {
        return Err(std::io::ErrorKind::PermissionDenied.into());
    }
    let mut file = options.create(true).append(true).open(path)?;
    let meta = file.metadata()?;
    if !meta.is_file() {
        return Err(std::io::ErrorKind::InvalidInput.into());
    }
    // Byte positions are increasing even across window restarts, without a second index.
    let line = Line {
        v: FORMAT_VERSION,
        seq: meta.len() + 1,
        at: Utc::now(),
        command,
    };
    at_rest::with_sealed_line(path, &serde_json::to_string(&line)?, |mut encoded| {
        encoded.push('\n');
        if file.write(encoded.as_bytes())? != encoded.len() {
            return Err(std::io::ErrorKind::WriteZero.into());
        }
        Ok(())
    })
}

#[derive(Default)]
pub(super) struct Reader {
    offset: u64,
    seq: u64,
}

impl Reader {
    pub(super) fn poll(&mut self, rec: &Recorder, mut apply: impl FnMut(Command) -> bool) {
        let path = rec.dir().join(FILE);
        if path.is_symlink()
            || !std::fs::metadata(&path).is_ok_and(|m| m.is_file() && m.len() > self.offset)
        {
            return;
        }
        let Ok(mut file) = std::fs::File::open(&path) else {
            return;
        };
        let mut bytes = Vec::new();
        if file.seek(SeekFrom::Start(self.offset)).is_err()
            || file.take(256 * 1024).read_to_end(&mut bytes).is_err()
        {
            return;
        }
        // Plain JSON must not bypass authentication in an encrypted profile.
        let Ok(probe) = at_rest::seal_line(&path, "{}") else {
            return;
        };
        let sealed = !probe.starts_with('{');
        for raw in bytes.split_inclusive(|b| *b == b'\n') {
            if !raw.ends_with(b"\n") {
                break;
            }
            self.offset += raw.len() as u64;
            if sealed && raw.starts_with(b"{") {
                continue;
            }
            let Some(line) = std::str::from_utf8(raw)
                .ok()
                .and_then(|s| at_rest::open_line(s).ok())
                .and_then(|s| serde_json::from_str::<Line>(&s).ok())
            else {
                continue;
            };
            let reason = if line.v != FORMAT_VERSION || line.seq <= self.seq {
                Some("invalid sequence or version")
            } else {
                self.seq = line.seq;
                (!apply(line.command)).then_some("command unavailable or request closed")
            };
            rec.log_control(json!({"type":if reason.is_none(){"control_applied"}else{"control_refused"},"seq":line.seq,"reason":reason}));
        }
    }
}

fn apply(
    command: Command,
    state: &ChatState,
    id: &str,
    queue: Option<&mut VecDeque<String>>,
    questions: Option<&Questions>,
) -> bool {
    match command {
        Command::Stop => state.cancel(id),
        Command::Steer { text } => valid(&text) && state.steer(id, text, false),
        Command::Queue { text } => {
            valid(&text)
                && queue.is_some_and(|q| {
                    q.push_back(text);
                    true
                })
        }
        Command::Approve { request_id, always } => {
            questions.is_some_and(|q| q.answer(&request_id, true, always))
        }
        Command::Deny { request_id } => {
            questions.is_some_and(|q| q.answer(&request_id, false, false))
        }
    }
}

/// Poll alongside the turn so no task outlives it or consumes a later turn's commands.
pub(crate) async fn turn<H: Host + 'static>(
    host: Arc<H>,
    request: &TurnRequest,
    cancel: tokio::sync::watch::Receiver<bool>,
    rec: Option<Recorder>,
    ask: Option<Duration>,
    mut queue: Option<&mut VecDeque<String>>,
) -> Result<Finish, ChatError> {
    let id = &request.conversation_id;
    let mut recording = RecordingHost::new(host.clone(), rec.clone());
    let questions = ask.map(|wait| {
        Arc::new(Questions::new(
            crate::reporting::early_config_dir().or_else(|| host.config_dir().ok()),
            id,
            rec.clone(),
            wait,
            cancel.clone(),
        ))
    });
    recording.questions = questions.clone();
    let wrapped: Arc<dyn Host> = Arc::new(recording);
    let turn = crate::chat::engine::assessed_turn(&wrapped, request, cancel);
    let Some(rec) = rec else { return turn.await };
    rec.listen();
    let mut reader = Reader::default();
    let mut timer = tokio::time::interval(Duration::from_millis(300));
    tokio::pin!(turn);
    loop {
        tokio::select! {
            result=&mut turn=>return result,
            _=timer.tick()=>reader.poll(&rec,|cmd|apply(cmd,host.chat_state(),id,queue.as_deref_mut(),questions.as_deref())),
        }
    }
}

#[cfg(test)]
mod tests;
