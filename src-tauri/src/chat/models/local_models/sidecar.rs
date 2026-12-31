//! The `llama-server` process the built-in chat models run on (report 05 §9 phase 1): started
//! for one model at a time, reachable only from this app (127.0.0.1, a random port, a key made
//! for each start), checked for health before use, started again with back-off after a crash,
//! and never left running after the app.

use super::gpu::{Placement, Target};
use crate::chat::error::ChatError;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::watch;

/// The context every model gets: long enough for tools and documents (report 05 §9: ≥ 32K).
pub(crate) const CONTEXT: u32 = 32_768;

/// What a server is started for: its context and the flags of its role.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Mode {
    pub ctx: u32,
    pub flags: &'static [&'static str],
}

impl Mode {
    /// Chat: a long context, the model's own chat template.
    pub(crate) const CHAT: Mode = Mode {
        ctx: CONTEXT,
        flags: &[],
    };
    /// Chat on the processor. A server hears that a request was dropped only between batches: at
    /// its own 2,048 tokens the next one waited 14 seconds (median of ten, Qwen3.5 0.8B on four
    /// threads), at 512 two, and reading took as long.
    pub(crate) const CHAT_ON_PROCESSOR: Mode = Mode {
        ctx: CONTEXT,
        flags: &["--batch-size", "512"],
    };
    /// Embeddings, always started on [`Placement::Cpu`] (report 05 §6.4): `--device none`, since
    /// `--n-gpu-layers 0` alone still sends large batches to a Vulkan device, which made a
    /// one-line query take 25 s instead of 0.3 s on an integrated GPU (measured, R5.6). An input
    /// must fit in one micro-batch: project messages are
    /// cut at 4 000 characters and passages are shorter, so 4 096 tokens holds any of them.
    /// Last-token pooling is harrier's (its `1_Pooling/config.json`), stated, not left to the
    /// conversion.
    pub(crate) const EMBEDDING: Mode = Mode {
        ctx: 4_096,
        flags: &[
            "--embedding",
            "--pooling",
            "last",
            "--batch-size",
            "4096",
            "--ubatch-size",
            "4096",
        ],
    };
    /// The Decisor's decision model (R5.11): llama.cpp evaluates a Laya prompt in one
    /// micro-batch, so the batch is the whole context; the Decisor cuts a state to fit.
    pub(crate) const DECISION: Mode = Mode {
        ctx: 4_096,
        flags: &["--batch-size", "4096", "--ubatch-size", "4096"],
    };
    /// Reranking; a query and a passage fit in one micro-batch.
    pub(crate) const RERANKER: Mode = Mode {
        ctx: 4_096,
        flags: &[
            "--reranking",
            "--batch-size",
            "4096",
            "--ubatch-size",
            "4096",
        ],
    };
}

/// Lines of the server's output kept for the error a failed start shows.
const OUTPUT_LINES: usize = 40;

/// How a running server is reached.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Endpoint {
    pub port: u16,
    /// Sent as `Authorization: Bearer <key>`; new for each start.
    pub key: String,
}

/// How long to wait and how often to try; shorter in tests.
#[derive(Debug, Clone)]
pub(crate) struct Timing {
    /// Loading a 7B model on a processor takes a while.
    pub health_timeout: Duration,
    /// The first wait after a crash; doubles with each crash in a row.
    pub backoff: Duration,
    pub backoff_cap: Duration,
    /// A server up this long has not been crashing: the count starts again.
    pub stable_after: Duration,
    /// Crashes in a row before giving up.
    pub max_crashes: u32,
}

impl Default for Timing {
    fn default() -> Self {
        Timing {
            health_timeout: Duration::from_secs(120),
            backoff: Duration::from_secs(1),
            backoff_cap: Duration::from_secs(30),
            stable_after: Duration::from_secs(60),
            max_crashes: 5,
        }
    }
}

/// What the supervisor says about the server.
#[derive(Debug, Clone)]
enum Status {
    Starting,
    Ready(Endpoint),
    /// Gave up, with the reason and the server's last output.
    Failed(String),
    Stopped,
}

/// The child process; killed and reaped when dropped, so no path leaves it behind.
struct Proc {
    child: std::process::Child,
    output: Arc<Mutex<VecDeque<String>>>,
}

impl Proc {
    fn exited(&mut self) -> bool {
        !matches!(self.child.try_wait(), Ok(None))
    }

    fn output(&self) -> String {
        self.output
            .lock()
            .map(|o| o.iter().cloned().collect::<Vec<_>>().join("\n"))
            .unwrap_or_default()
    }
}

impl Drop for Proc {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Where the process lives, shared by the supervisor and the exit hook, which cannot wait.
type Slot = Arc<Mutex<Option<Proc>>>;

/// A server's supervisor and the handles to end it.
struct Running {
    model: String,
    target: Target,
    status: watch::Receiver<Status>,
    task: tokio::task::JoinHandle<()>,
}

/// The managed server: at most one, for one model.
pub(crate) struct Sidecar {
    running: tokio::sync::Mutex<Option<Running>>,
    process: Slot,
    /// The model running now and the signal that stops its supervisor, in a plain mutex so
    /// the exit hook reaches them while `ensure` holds `running`.
    current: Mutex<Option<(String, watch::Sender<bool>)>>,
    timing: Timing,
}

impl Default for Sidecar {
    fn default() -> Self {
        Sidecar::with_timing(Timing::default())
    }
}

impl Drop for Sidecar {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// What starting one server needs.
#[derive(Clone)]
struct Launch {
    binary: PathBuf,
    model_dir: PathBuf,
    model: String,
    /// Where: the processor (`--device none`), or a card by `llama-server`'s name (R5.3).
    target: Target,
    mode: Mode,
}

impl Sidecar {
    pub(crate) fn with_timing(timing: Timing) -> Self {
        Sidecar {
            running: tokio::sync::Mutex::new(None),
            process: Arc::new(Mutex::new(None)),
            current: Mutex::new(None),
            timing,
        }
    }

    /// A ready server for `model` (its folder holds `model.gguf`, and `mmproj.gguf` when it reads
    /// images) on `target`: the one running, else a new one, stopping the server first when it
    /// runs another model or on another device. The graphics card's manager decides where. The
    /// app starts chat servers with the tier's context (`server::serve`); the tests use this.
    #[cfg(test)]
    pub(crate) async fn ensure(
        &self,
        binary: &Path,
        model_dir: &Path,
        model: &str,
        target: impl Into<Target>,
    ) -> Result<Endpoint, ChatError> {
        self.ensure_with(binary, model_dir, model, target, Mode::CHAT)
            .await
    }

    /// As [`Sidecar::ensure`], for a server started in `mode` (embeddings, reranking).
    pub(crate) async fn ensure_with(
        &self,
        binary: &Path,
        model_dir: &Path,
        model: &str,
        target: impl Into<Target>,
        mode: Mode,
    ) -> Result<Endpoint, ChatError> {
        let target = target.into();
        let mut running = self.running.lock().await;
        let reusable = running.as_ref().is_some_and(|r| {
            r.model == model
                && r.target == target
                && !matches!(*r.status.borrow(), Status::Failed(_) | Status::Stopped)
        });
        if !reusable {
            if let Some(old) = running.take() {
                self.signal_stop();
                let _ = old.task.await;
            }
            let launch = Launch {
                binary: binary.to_path_buf(),
                model_dir: model_dir.to_path_buf(),
                model: model.to_string(),
                target: target.clone(),
                mode,
            };
            let (status_tx, status_rx) = watch::channel(Status::Starting);
            let (stop_tx, stop_rx) = watch::channel(false);
            let task = tokio::spawn(supervise(
                launch,
                self.process.clone(),
                self.timing.clone(),
                status_tx,
                stop_rx,
            ));
            if let Ok(mut c) = self.current.lock() {
                *c = Some((model.to_string(), stop_tx));
            }
            *running = Some(Running {
                model: model.to_string(),
                target,
                status: status_rx,
                task,
            });
        }
        let Some(r) = running.as_mut() else {
            return Err(ChatError::internal("the local server did not start"));
        };
        // Long enough for the health wait of every attempt the supervisor may make.
        let patience =
            (self.timing.health_timeout + self.timing.backoff_cap) * (self.timing.max_crashes + 1);
        let settled = tokio::time::timeout(
            patience,
            r.status.wait_for(|s| !matches!(s, Status::Starting)),
        )
        .await
        .map_err(|_| ChatError::Invalid("The local model server did not start in time.".into()))?
        .map(|s| s.clone())
        .unwrap_or(Status::Stopped);
        match settled {
            Status::Ready(endpoint) => Ok(endpoint),
            Status::Failed(why) => Err(ChatError::Invalid(why)),
            Status::Starting | Status::Stopped => {
                Err(ChatError::Invalid("The local model server stopped.".into()))
            }
        }
    }

    /// Stops the server, if one runs, and waits until it is gone. The app itself only stops it
    /// on exit or for a model being deleted, with the synchronous `shutdown`.
    #[cfg(test)]
    pub(crate) async fn stop(&self) {
        let mut running = self.running.lock().await;
        self.signal_stop();
        if let Some(old) = running.take() {
            let _ = old.task.await;
        }
    }

    /// Tells the supervisor to stop; it kills the process on its way out.
    fn signal_stop(&self) {
        let current = self.current.lock().ok().and_then(|mut c| c.take());
        if let Some((_, stop)) = current {
            let _ = stop.send(true);
        }
    }

    /// Kills the server at once, without waiting for a lock: for the app's exit, and before a
    /// running model's files are deleted.
    pub(crate) fn shutdown(&self) {
        self.signal_stop();
        // Dropping the process kills and reaps it.
        let gone = self.process.lock().ok().and_then(|mut p| p.take());
        drop(gone);
    }

    /// Kills the server if it runs `model`; says whether it did.
    pub(crate) fn stop_model(&self, model: &str) -> bool {
        let runs = self
            .current
            .lock()
            .is_ok_and(|c| c.as_ref().is_some_and(|(m, _)| m == model));
        if runs {
            self.shutdown();
        }
        runs
    }

    /// The model being served now and how to reach it, without starting, stopping or waiting
    /// for anything: `None` unless a server is ready (or `ensure` holds the lock right now).
    pub(crate) fn serving(&self) -> Option<(String, Endpoint)> {
        let running = self.running.try_lock().ok()?;
        let r = running.as_ref()?;
        let status = r.status.borrow();
        match &*status {
            Status::Ready(endpoint) => Some((r.model.clone(), endpoint.clone())),
            _ => None,
        }
    }

    /// The server's process id, while one runs.
    #[cfg(test)]
    pub(crate) fn pid(&self) -> Option<u32> {
        self.process
            .lock()
            .ok()
            .and_then(|p| p.as_ref().map(|p| p.child.id()))
    }
}

/// Runs the server until asked to stop: starts it, watches it, and after a crash starts it
/// again after a growing pause, giving up after `max_crashes` in a row.
async fn supervise(
    launch: Launch,
    slot: Slot,
    timing: Timing,
    status: watch::Sender<Status>,
    mut stop: watch::Receiver<bool>,
) {
    let mut crashes = 0u32;
    loop {
        let started = Instant::now();
        let why = match start(&launch, &slot, &timing, &mut stop).await {
            Ok(endpoint) => {
                let _ = status.send(Status::Ready(endpoint));
                log::info!("local model server ready for {}", launch.model);
                match watch_until_exit(&slot, &mut stop).await {
                    Exit::Asked => break,
                    Exit::Crashed(output) => {
                        format!("The local model server stopped unexpectedly.\n{}", output)
                    }
                }
            }
            Err(Start::Asked) => break,
            Err(Start::Failed(why)) => why,
        };
        let _ = status.send(Status::Starting);
        if started.elapsed() >= timing.stable_after {
            crashes = 0;
        }
        crashes += 1;
        log::warn!(
            "local model server for {} failed ({crashes} in a row): {why}",
            launch.model
        );
        // Out of card memory fails the same way each time: the manager moves it to the processor.
        if crashes >= timing.max_crashes || super::gpu::out_of_memory(&why) {
            let _ = status.send(Status::Failed(why));
            if let Ok(mut s) = slot.lock() {
                s.take();
            }
            return;
        }
        let pause = timing
            .backoff
            .saturating_mul(1 << (crashes - 1).min(16))
            .min(timing.backoff_cap);
        tokio::select! {
            _ = tokio::time::sleep(pause) => {}
            _ = stop.wait_for(|s| *s) => break,
        }
    }
    if let Ok(mut s) = slot.lock() {
        s.take();
    }
    let _ = status.send(Status::Stopped);
}

enum Exit {
    Asked,
    /// The process ended by itself, with its last output.
    Crashed(String),
}

/// Waits until the process exits or a stop is asked. Polls, so the process can stay in a
/// plain mutex the exit hook reaches without awaiting.
async fn watch_until_exit(slot: &Slot, stop: &mut watch::Receiver<bool>) -> Exit {
    loop {
        if *stop.borrow() {
            return Exit::Asked;
        }
        let crashed = match slot.lock() {
            Ok(mut s) => match s.as_mut() {
                Some(p) => p.exited().then(|| p.output()),
                // Killed by the exit hook.
                None => return Exit::Asked,
            },
            Err(_) => return Exit::Asked,
        };
        if let Some(output) = crashed {
            if let Ok(mut s) = slot.lock() {
                s.take();
            }
            return Exit::Crashed(output);
        }
        tokio::select! {
            _ = tokio::time::sleep(Duration::from_millis(250)) => {}
            changed = stop.changed() => if changed.is_err() { return Exit::Asked },
        }
    }
}

enum Start {
    Asked,
    Failed(String),
}

/// One start: a free port and a new key, then the health check. A process that dies before it
/// is healthy may have lost its port to another program, so that is tried three times.
async fn start(
    launch: &Launch,
    slot: &Slot,
    timing: &Timing,
    stop: &mut watch::Receiver<bool>,
) -> Result<Endpoint, Start> {
    let mut last = String::new();
    for _ in 0..3 {
        let port = free_port().map_err(|e| Start::Failed(e.to_string()))?;
        let key = new_key();
        // Which copy runs (the package's own, a downloaded one or a developer's) is what a bug
        // report about a built-in model needs first; the release smoke test reads it (V1.3).
        log::info!(
            "local model server for {}: {}",
            launch.model,
            launch.binary.display()
        );
        let proc = spawn(launch, port, &key).map_err(|e| {
            Start::Failed(format!(
                "The local model server could not start ({}): {e}",
                launch.binary.display()
            ))
        })?;
        // In the slot from the start, so the exit hook can kill a server still loading.
        if let Ok(mut s) = slot.lock() {
            *s = Some(proc);
        }
        let health = healthy(slot, port, &key, timing.health_timeout, stop).await;
        if health == Health::Ready {
            return Ok(Endpoint { port, key });
        }
        // Dropped here, so killed.
        let output = slot
            .lock()
            .ok()
            .and_then(|mut s| s.take())
            .map(|p| p.output())
            .unwrap_or_default();
        match health {
            Health::Ready => {}
            Health::Asked => return Err(Start::Asked),
            Health::TimedOut => {
                return Err(Start::Failed(format!(
                    "The local model server did not get ready in {} seconds.\n{output}",
                    timing.health_timeout.as_secs(),
                )))
            }
            Health::Exited => {
                last = format!("The local model server stopped while starting.\n{output}");
                // Out of card memory is not a lost port: another try fails the same way.
                if super::gpu::out_of_memory(&output) {
                    break;
                }
            }
        }
    }
    Err(Start::Failed(last))
}

/// A port no one listens on now. Closed before the server takes it; `start` retries if another
/// program took it in between.
fn free_port() -> std::io::Result<u16> {
    Ok(std::net::TcpListener::bind("127.0.0.1:0")?
        .local_addr()?
        .port())
}

/// 32 random bytes in hex.
fn new_key() -> String {
    rand::random::<[u8; 32]>()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The server's arguments. The key is not among them: another user can read a process's
/// arguments, not its environment.
fn args(launch: &Launch, port: u16) -> Vec<std::ffi::OsString> {
    let mut out: Vec<std::ffi::OsString> = vec![
        "--model".into(),
        launch.model_dir.join("model.gguf").into(),
        "--alias".into(),
        launch.model.clone().into(),
        "--host".into(),
        "127.0.0.1".into(),
        "--port".into(),
        port.to_string().into(),
        "--ctx-size".into(),
        launch.mode.ctx.to_string().into(),
        "--parallel".into(),
        "1".into(),
        // The model's own chat template, which is what makes tool calls work.
        "--jinja".into(),
        "--no-webui".into(),
        // The server never downloads anything itself.
        "--offline".into(),
    ];
    match (&launch.target.placement, &launch.target.device) {
        // The processor only: chosen, or the card is another model's, or had no room.
        (Placement::Cpu, _) => {
            for arg in ["--device", "none", "--n-gpu-layers", "0"] {
                out.push(arg.into());
            }
        }
        (Placement::Gpu, Some(device)) => {
            out.push("--device".into());
            out.push(device.into());
        }
        (Placement::Gpu, None) => {}
    }
    out.extend(launch.mode.flags.iter().map(Into::into));
    let projector = launch.model_dir.join("mmproj.gguf");
    if projector.is_file() {
        out.push("--mmproj".into());
        out.push(projector.into());
    }
    out
}

fn spawn(launch: &Launch, port: u16, key: &str) -> std::io::Result<Proc> {
    use std::io::BufRead as _;
    use std::process::Stdio;
    let mut cmd = std::process::Command::new(&launch.binary);
    cmd.args(args(launch, port))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    // llama-server reads its settings from `LLAMA_*` variables too: none of the user's may
    // change the host, open the web interface or the peer-to-peer tunnel.
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("LLAMA_") {
            cmd.env_remove(name);
        }
    }
    cmd.env("LLAMA_API_KEY", key);
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::process::CommandExt as _;
        // The server dies with the app even when the app is killed. The signal follows the
        // thread that spawned the child: this runs on the supervisor's task, on a runtime
        // worker that lives as long as the app, never on a short-lived blocking thread.
        // SAFETY: `prctl` is async-signal-safe and touches no memory of the parent.
        unsafe {
            cmd.pre_exec(|| {
                libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
                Ok(())
            });
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        // No console window.
        cmd.creation_flags(0x0800_0000);
    }
    let mut child = cmd.spawn()?;
    let output = Arc::new(Mutex::new(VecDeque::new()));
    let pipes: [Option<Box<dyn std::io::Read + Send>>; 2] = [
        child
            .stdout
            .take()
            .map(|p| Box::new(p) as Box<dyn std::io::Read + Send>),
        child
            .stderr
            .take()
            .map(|p| Box::new(p) as Box<dyn std::io::Read + Send>),
    ];
    for pipe in pipes.into_iter().flatten() {
        let output = output.clone();
        // Ends when the process closes its output, that is when it exits.
        std::thread::spawn(move || {
            for line in std::io::BufReader::new(pipe).lines().map_while(Result::ok) {
                if let Ok(mut o) = output.lock() {
                    if o.len() == OUTPUT_LINES {
                        o.pop_front();
                    }
                    o.push_back(line);
                }
            }
        });
    }
    Ok(Proc { child, output })
}

#[derive(PartialEq)]
enum Health {
    Ready,
    Exited,
    TimedOut,
    Asked,
}

/// Waits for `/health` to answer 200 (the model is loaded), the process to exit, the time to
/// run out, or a stop. A healthy answer counts only from the server holding `key`: the port was
/// free a moment before the server took it, and another server that took it in between answers
/// `/health` too (seen with two tests' servers on one port); that is a lost port, tried again.
async fn healthy(
    slot: &Slot,
    port: u16,
    key: &str,
    timeout: Duration,
    stop: &mut watch::Receiver<bool>,
) -> Health {
    let url = format!("http://127.0.0.1:{port}/health");
    let Ok(client) = crate::chat::egress::only_here().client(&url, Duration::from_secs(2)) else {
        return Health::Exited;
    };
    let client = client.direct();
    let deadline = Instant::now() + timeout;
    loop {
        if *stop.borrow() {
            return Health::Asked;
        }
        let exited = match slot.lock() {
            Ok(mut s) => match s.as_mut() {
                Some(p) => p.exited(),
                // Killed by the exit hook.
                None => return Health::Asked,
            },
            Err(_) => return Health::Asked,
        };
        if exited {
            return Health::Exited;
        }
        if client
            .get(&url)
            .send()
            .await
            .is_ok_and(|r| r.status().is_success())
        {
            return if holds_key(&client, port, key).await {
                Health::Ready
            } else {
                Health::Exited
            };
        }
        if Instant::now() >= deadline {
            return Health::TimedOut;
        }
        tokio::select! {
            _ = tokio::time::sleep(Duration::from_millis(200)) => {}
            changed = stop.changed() => if changed.is_err() { return Health::Asked },
        }
    }
}

/// Whether the server on `port` is the one given `key`: one started with another key refuses it.
/// A server that does not check keys on `/v1/models` passes, as before.
async fn holds_key(client: &crate::chat::egress::Client, port: u16, key: &str) -> bool {
    let url = format!("http://127.0.0.1:{port}/v1/models");
    let mut request = client.get(&url);
    if let Some(key) = &crate::chat::egress::Key::new(key, &url) {
        request = request.bearer(key);
    }
    match request.send().await {
        Ok(r) => !matches!(r.status().as_u16(), 401 | 403),
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests;
