//! An agent machine's only way out (roadmap R6.12, decision C8, report 07 §5.2 and F3): the
//! HTTP proxy the app runs for each machine that has network.
//!
//! The machine runs with `--network none`. Its relay (`assets/desktop/net-relay.py`) owns
//! `127.0.0.1:3128` inside the machine and a Unix socket in a folder the app mounts
//! (`/run/cortex-net/pool.sock`). Here, a pool keeps a few connections open into that socket
//! ([`keep`]); the relay joins each program connection to one of them, and [`serve`] reads the
//! request, decides with `cortex_machines::egress`, resolves the name, checks every address and
//! connects to the ones that passed. The app dials in because SELinux keeps a container from
//! connecting to a socket outside it (design D1).
//!
//! The socket's folder is writable from inside the machine, so the pool never connects to the
//! path: it opens the socket's inode without following links and connects to that ([`dial`]).
//!
//! What is allowed for the current run, what the person refused, and what was blocked live here
//! in memory ([`Net`]); the list of approved domains is the agent's (`Agent.machine.domains`),
//! handed in with [`Net::ensure`] whenever it changes.

mod serve;

use std::collections::{HashMap, HashSet, VecDeque};
use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use cortex_machines::egress::MachineNetwork;
use serde::Serialize;
use tokio::sync::{broadcast, watch};

use crate::chat::audit::NetRequest;
use crate::chat::egress::{Pass, Purpose};

pub(crate) use serve::serve;

/// The event the window hears when a machine is refused a domain.
pub(crate) const EVENT: &str = "chat://machine-network";

/// How many connections the pool keeps waiting in the relay.
const IDLE: usize = 4;
/// How long the pool keeps trying to reach a relay that does not answer (the machine stopped).
const GIVE_UP: Duration = Duration::from_secs(60);
/// How many recently blocked domains the page lists, and how many the agent's next action asks
/// the person about.
const RECENT: usize = 20;
pub(crate) const ASK_AT_ONCE: usize = 3;

/// What the proxy lets through for one agent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Policy {
    pub mode: MachineNetwork,
    /// The agent's approved domains, in their written form.
    pub domains: Vec<String>,
    /// The agent's name, for the activity log.
    pub name: String,
}

/// A domain the machine was refused.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct NetBlocked {
    pub agent: String,
    pub host: String,
}

/// One agent's proxy while its machine runs.
pub(crate) struct Live {
    state: Mutex<State>,
    stop: watch::Sender<bool>,
    /// This computer's own addresses, never reached even when public.
    own: Vec<IpAddr>,
}

#[derive(Default)]
struct State {
    policy: Option<Policy>,
    /// Allowed for this run of the machine ("Permitir este domínio").
    once: HashSet<String>,
    /// Refused by the person in this run: blocked without asking again.
    refused: HashSet<String>,
    /// Blocked recently, newest first, each once.
    recent: VecDeque<String>,
    /// Blocked since the agent's last action, for the turn to ask about.
    pending: Vec<String>,
}

impl Live {
    pub(crate) fn new(policy: Policy, own: Vec<IpAddr>) -> Self {
        Live {
            state: Mutex::new(State {
                policy: Some(policy),
                ..State::default()
            }),
            stop: watch::channel(false).0,
            own,
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The mode, and whether `host` is approved (on the list or for this run).
    pub(crate) fn decide(&self, host: &str) -> (MachineNetwork, bool) {
        let state = self.state();
        let Some(policy) = &state.policy else {
            return (MachineNetwork::None, false);
        };
        let listed =
            cortex_machines::allowlist::listed(&policy.domains, host) || state.once.contains(host);
        (policy.mode, listed)
    }

    pub(crate) fn name(&self) -> String {
        self.state()
            .policy
            .as_ref()
            .map(|p| p.name.clone())
            .unwrap_or_default()
    }

    /// Notes a host the list refused; true when it is new since the agent's last action and the
    /// person did not already refuse it, so the turn will ask.
    pub(crate) fn blocked(&self, host: &str) -> bool {
        let mut state = self.state();
        state.recent.retain(|h| h != host);
        state.recent.push_front(host.to_string());
        state.recent.truncate(RECENT);
        if state.refused.contains(host) || state.pending.iter().any(|h| h == host) {
            return false;
        }
        state.pending.push(host.to_string());
        true
    }

    pub(crate) fn own(&self) -> &[IpAddr] {
        &self.own
    }

    pub(crate) fn stopped(&self) -> watch::Receiver<bool> {
        self.stop.subscribe()
    }
}

/// How the proxy reaches the world: resolving names, connecting, and recording each request.
/// The real ones use the host's resolver, TCP and the activity log; tests give their own.
#[async_trait::async_trait]
pub(crate) trait World: Send + Sync {
    async fn resolve(&self, host: &str, port: u16) -> std::io::Result<Vec<IpAddr>>;
    async fn dial(&self, to: SocketAddr) -> std::io::Result<tokio::net::TcpStream>;
    fn record(&self, request: NetRequest);
    /// When what a machine sends may go on, asked for each part of an open connection.
    fn pass(&self) -> Pass;
}

/// The real world: the host's resolver, TCP, and the activity log under `config_dir`.
pub(crate) struct Real {
    pub config_dir: PathBuf,
}

#[async_trait::async_trait]
impl World for Real {
    async fn resolve(&self, host: &str, port: u16) -> std::io::Result<Vec<IpAddr>> {
        // Privado: an agent machine reaches nothing outside this computer either.
        let denied = |why| std::io::Error::new(std::io::ErrorKind::PermissionDenied, why);
        self.pass().check(host).map_err(denied)?;
        Ok(tokio::net::lookup_host((host, port))
            .await?
            .map(|a| a.ip())
            .collect())
    }

    async fn dial(&self, to: SocketAddr) -> std::io::Result<tokio::net::TcpStream> {
        tokio::net::TcpStream::connect(to).await
    }

    fn record(&self, request: NetRequest) {
        let dir = self.config_dir.clone();
        // One write per connection, off the async threads.
        tokio::task::spawn_blocking(move || crate::chat::audit::machine_network(&dir, &request));
    }

    fn pass(&self) -> Pass {
        Pass::new(&self.config_dir, Purpose::Connector)
    }
}

/// The proxies of every running machine (`Machines::net`). No new static: it lives in the app's
/// state with the rest of the machines.
pub(crate) struct Net {
    live: Mutex<HashMap<String, Arc<Live>>>,
    events: broadcast::Sender<NetBlocked>,
    forwarding: AtomicBool,
    /// Domains a run with nobody to answer skipped (change `agent-computer-ux`): by the run's
    /// chat, for its report, and by agent, for its page until they are approved. Kept apart from
    /// [`Live`], which ends when the machine stops.
    skipped: Mutex<Skipped>,
}

#[derive(Default)]
struct Skipped {
    by_chat: HashMap<String, Vec<String>>,
    by_agent: HashMap<String, Vec<String>>,
}

impl Default for Net {
    fn default() -> Self {
        Net {
            live: Mutex::new(HashMap::new()),
            events: broadcast::channel(64).0,
            forwarding: AtomicBool::new(false),
            skipped: Mutex::new(Skipped::default()),
        }
    }
}

/// What the page shows of an agent's proxy now.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Seen {
    pub blocked: Vec<String>,
    pub once: Vec<String>,
}

impl Net {
    fn map(&self) -> MutexGuard<'_, HashMap<String, Arc<Live>>> {
        self.live.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub(crate) fn get(&self, agent: &str) -> Option<Arc<Live>> {
        self.map().get(agent).cloned()
    }

    /// Starts `agent`'s proxy on the relay folder `dir`, or gives the running one the new
    /// policy. A policy without network closes it.
    #[cfg(test)]
    pub(crate) fn ensure(&self, agent: &str, policy: Policy, dir: PathBuf, world: Arc<dyn World>) {
        self.update(agent, policy, dir, world, true);
    }

    /// [`ensure`](Self::ensure), where only a proxy that already runs is touched unless `open`.
    pub(crate) fn update(
        &self,
        agent: &str,
        policy: Policy,
        dir: PathBuf,
        world: Arc<dyn World>,
        open: bool,
    ) {
        if policy.mode == MachineNetwork::None {
            self.close(agent);
            return;
        }
        let mut map = self.map();
        if let Some(live) = map.get(agent) {
            if !*live.stop.borrow() {
                live.state().policy = Some(policy);
                return;
            }
        }
        if !open {
            return;
        }
        let live = Arc::new(Live::new(policy, own_addresses()));
        map.insert(agent.to_string(), live.clone());
        drop(map);
        let events = self.events.clone();
        let agent = agent.to_string();
        tauri::async_runtime::spawn(keep(agent, live, dir, world, events));
    }

    /// Ends `agent`'s proxy: its connections close, and this run's allowances are forgotten.
    pub(crate) fn close(&self, agent: &str) {
        if let Some(live) = self.map().remove(agent) {
            let _ = live.stop.send(true);
        }
    }

    /// Lets `host` through until the machine stops. False when the machine has no proxy now.
    pub(crate) fn allow_once(&self, agent: &str, host: &str) -> bool {
        self.get(agent).is_some_and(|live| {
            let mut state = live.state();
            state.refused.remove(host);
            state.recent.retain(|h| h != host);
            state.once.insert(host.to_string());
            true
        })
    }

    /// The person refused `host`: it stays blocked and is not asked about again in this run.
    pub(crate) fn refuse(&self, agent: &str, host: &str) {
        if let Some(live) = self.get(agent) {
            live.state().refused.insert(host.to_string());
        }
    }

    /// `entry` went on the list: what it approves no longer shows as blocked or waits to be
    /// asked about.
    pub(crate) fn forget_blocked(&self, agent: &str, entry: &str) {
        if let Some(list) = self.skipped().by_agent.get_mut(agent) {
            list.retain(|h| !cortex_machines::allowlist::matches(entry, h));
        }
        if let Some(live) = self.get(agent) {
            let mut state = live.state();
            let approved = |h: &String| cortex_machines::allowlist::matches(entry, h);
            state.recent.retain(|h| !approved(h));
            state.pending.retain(|h| !approved(h));
            state.refused.retain(|h| !approved(h));
        }
    }

    /// The hosts blocked since the agent's last action, at most [`ASK_AT_ONCE`].
    pub(crate) fn take_pending(&self, agent: &str) -> Vec<String> {
        let Some(live) = self.get(agent) else {
            return Vec::new();
        };
        let mut state = live.state();
        let mut taken = std::mem::take(&mut state.pending);
        taken.truncate(ASK_AT_ONCE);
        taken
    }

    fn skipped(&self) -> MutexGuard<'_, Skipped> {
        self.skipped.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Notes that `agent`'s run in chat `conversation` skipped `host`, once.
    pub(crate) fn skip(&self, agent: &str, conversation: &str, host: &str) {
        let add = |list: &mut Vec<String>| {
            if !list.iter().any(|h| h == host) {
                list.push(host.to_string());
            }
        };
        let mut skipped = self.skipped();
        add(skipped.by_chat.entry(conversation.to_string()).or_default());
        add(skipped.by_agent.entry(agent.to_string()).or_default());
    }

    /// The domains the run in chat `conversation` skipped, in order, forgotten once taken.
    pub(crate) fn take_skipped(&self, conversation: &str) -> Vec<String> {
        self.skipped()
            .by_chat
            .remove(conversation)
            .unwrap_or_default()
    }

    /// What the page shows: the domains refused while the machine runs, then those a run with
    /// nobody there skipped, which stay listed after the machine stops until they are approved.
    pub(crate) fn seen(&self, agent: &str) -> Seen {
        let mut seen = Seen::default();
        if let Some(live) = self.get(agent) {
            let state = live.state();
            seen.once = state.once.iter().cloned().collect();
            seen.once.sort();
            seen.blocked = state.recent.iter().cloned().collect();
        }
        for host in self.skipped().by_agent.get(agent).into_iter().flatten() {
            if !seen.blocked.contains(host) && !seen.once.contains(host) {
                seen.blocked.push(host.clone());
            }
        }
        seen
    }

    /// Sends each blocked domain to `emit`, from the first call on (later calls do nothing).
    pub(crate) fn forward(&self, emit: impl Fn(&NetBlocked) + Send + 'static) {
        if self.forwarding.swap(true, Ordering::SeqCst) {
            return;
        }
        let mut rx = self.events.subscribe();
        tauri::async_runtime::spawn(async move {
            loop {
                match rx.recv().await {
                    Ok(event) => emit(&event),
                    Err(broadcast::error::RecvError::Lagged(_)) => {}
                    Err(broadcast::error::RecvError::Closed) => break,
                }
            }
        });
    }
}

/// Sends the machines' blocked domains to the window as [`EVENT`].
pub(crate) fn forward_to(net: &Net, app: Option<&tauri::AppHandle>) {
    use tauri::Emitter;
    if let Some(app) = app {
        let app = app.clone();
        net.forward(move |event| {
            let _ = app.emit(EVENT, event);
        });
    }
}

/// The pool: [`IDLE`] tasks each keep one connection waiting in the relay, hand it to [`serve`]
/// when its first bytes arrive, and dial again. A semaphore of
/// [`CONNECTIONS`](cortex_machines::egress::CONNECTIONS) counts waiting and serving ones. The
/// pool ends when the machine's proxy is closed, or when the relay has not answered for
/// [`GIVE_UP`].
async fn keep(
    agent: String,
    live: Arc<Live>,
    dir: PathBuf,
    world: Arc<dyn World>,
    events: broadcast::Sender<NetBlocked>,
) {
    let permits = Arc::new(tokio::sync::Semaphore::new(
        cortex_machines::egress::CONNECTIONS,
    ));
    let mut slots = tokio::task::JoinSet::new();
    for _ in 0..IDLE {
        let (live, dir, world, permits) =
            (live.clone(), dir.clone(), world.clone(), permits.clone());
        let (agent, events) = (agent.clone(), events.clone());
        slots.spawn(async move { slot(&agent, live, &dir, world, permits, events).await });
    }
    while slots.join_next().await.is_some() {}
    // Gave up on its own: let the next `ensure` start a new one.
    let _ = live.stop.send(true);
}

async fn slot(
    agent: &str,
    live: Arc<Live>,
    dir: &std::path::Path,
    world: Arc<dyn World>,
    permits: Arc<tokio::sync::Semaphore>,
    events: broadcast::Sender<NetBlocked>,
) {
    use tokio::io::AsyncReadExt;
    let mut stopped = live.stopped();
    let mut backoff = Duration::from_millis(100);
    let mut last_ok = tokio::time::Instant::now();
    loop {
        if *stopped.borrow() {
            return;
        }
        let Ok(permit) = permits.clone().acquire_owned().await else {
            return;
        };
        let mut stream = match dial(dir).await {
            Ok(stream) => stream,
            Err(_) => {
                drop(permit);
                if last_ok.elapsed() > GIVE_UP {
                    return;
                }
                tokio::select! {
                    _ = tokio::time::sleep(backoff) => {}
                    _ = stopped.changed() => return,
                }
                backoff = (backoff * 2).min(Duration::from_secs(2));
                continue;
            }
        };
        backoff = Duration::from_millis(100);
        last_ok = tokio::time::Instant::now();
        let mut first = vec![0; 4096];
        let read = tokio::select! {
            read = stream.read(&mut first) => read,
            _ = stopped.changed() => return,
        };
        let Ok(n) = read else { continue };
        if n == 0 {
            // The relay closed a waiting connection (it restarted): dial again.
            continue;
        }
        first.truncate(n);
        let (live, world, events, agent) = (
            live.clone(),
            world.clone(),
            events.clone(),
            agent.to_string(),
        );
        tokio::spawn(async move {
            let blocked = serve(stream, first, &live, world.as_ref()).await;
            if let Some(host) = blocked {
                let _ = events.send(NetBlocked { agent, host });
            }
            drop(permit);
        });
    }
}

/// Connects to the relay's socket in `dir` without following a link: the machine can write in
/// that folder and could put a link there to another socket of the person's. The folder and
/// the socket are opened as paths with `O_NOFOLLOW`, the socket must be a socket of this user,
/// and the connection goes to that inode through `/proc/self/fd`.
#[cfg(target_os = "linux")]
pub(crate) async fn dial(dir: &std::path::Path) -> std::io::Result<tokio::net::UnixStream> {
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
    use std::os::unix::fs::{FileTypeExt, MetadataExt, OpenOptionsExt};
    let folder = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_PATH | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC)
        .open(dir)?;
    // SAFETY: `openat` gets a valid folder descriptor and a NUL-terminated name; the result is
    // checked before it is owned.
    let fd = unsafe {
        libc::openat(
            folder.as_raw_fd(),
            c"pool.sock".as_ptr(),
            libc::O_PATH | libc::O_NOFOLLOW | libc::O_CLOEXEC,
        )
    };
    if fd < 0 {
        return Err(std::io::Error::last_os_error());
    }
    // SAFETY: `fd` was just opened above and is owned by nothing else.
    let socket = std::fs::File::from(unsafe { OwnedFd::from_raw_fd(fd) });
    let meta = socket.metadata()?;
    // SAFETY: `getuid` has no preconditions.
    let me = unsafe { libc::getuid() };
    if !meta.file_type().is_socket() || meta.uid() != me {
        return Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "the relay's socket is not a socket of this user",
        ));
    }
    let path = format!("/proc/self/fd/{}", socket.as_raw_fd());
    let stream = tokio::net::UnixStream::connect(path).await;
    drop(socket);
    stream
}

#[cfg(not(target_os = "linux"))]
pub(crate) async fn dial(_dir: &std::path::Path) -> std::io::Result<tokio::net::TcpStream> {
    // Machines are Linux only (R6.1); nothing calls this elsewhere.
    Err(std::io::ErrorKind::Unsupported.into())
}

/// This computer's own addresses (every interface's), so the proxy never reaches its services
/// even through a public address.
#[cfg(target_os = "linux")]
pub(crate) fn own_addresses() -> Vec<IpAddr> {
    let mut out = Vec::new();
    let mut list: *mut libc::ifaddrs = std::ptr::null_mut();
    // SAFETY: `getifaddrs` fills `list` with a linked list it allocates; each node is read while
    // the list lives, the address is read by its family's size, and the list is freed once.
    unsafe {
        if libc::getifaddrs(&mut list) != 0 {
            return out;
        }
        let mut node = list;
        while !node.is_null() {
            let addr = (*node).ifa_addr;
            if !addr.is_null() {
                match i32::from((*addr).sa_family) {
                    libc::AF_INET => {
                        let v4 = &*(addr as *const libc::sockaddr_in);
                        out.push(IpAddr::from(u32::from_be(v4.sin_addr.s_addr).to_be_bytes()));
                    }
                    libc::AF_INET6 => {
                        let v6 = &*(addr as *const libc::sockaddr_in6);
                        out.push(IpAddr::from(v6.sin6_addr.s6_addr));
                    }
                    _ => {}
                }
            }
            node = (*node).ifa_next;
        }
        libc::freeifaddrs(list);
    }
    out
}

#[cfg(not(target_os = "linux"))]
pub(crate) fn own_addresses() -> Vec<IpAddr> {
    Vec::new()
}

#[cfg(test)]
mod tests;
