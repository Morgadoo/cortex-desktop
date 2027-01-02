//! The socket through which one isolated command reaches the package store, and nothing else
//! (design D2 and D3 of `trusted-packages`).
//!
//! The helper inside passes the tools' connections here as they are. Each opens with `CONNECT` to
//! one of the registries' hosts; the store then ends the TLS itself and judges every request on the
//! connection by itself. Nothing a command sends goes further than here.
//!
//! Each command has its own socket, connections and limits, so a tool that is slow or says nothing
//! holds up only itself.

use std::collections::HashSet;
use std::convert::Infallible;
use std::fs::{File, Permissions};
use std::io;
use std::os::unix::fs::PermissionsExt as _;
use std::os::unix::net::UnixListener as StdListener;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use axum::body::Body;
use axum::http::header::{CONNECTION, CONTENT_LENGTH, CONTENT_TYPE, HOST};
use axum::http::{HeaderValue, Request, Response, StatusCode};
use cortex_machines::egress::{self, Kind};
use cortex_machines::task_shell::check_mount_path;
use cortex_machines::task_shell::packages::{RELAY, SOCKET};
use cortex_packages::request::{asked, connects_to, Refused};
use hyper::body::{Body as _, Incoming};
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper_util::rt::{TokioIo, TokioTimer};
use tempfile::TempDir;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{UnixListener, UnixStream};
use tokio::task::{JoinHandle, JoinSet};
use tokio::time::{sleep, timeout};
use tokio_rustls::TlsAcceptor;

use super::authority::Authority;
use super::kept;
use super::serve::{No, Served, Store, Visit};

/// Connections of one command at once; `uv` opens some 50. More wait for one to end.
const CONNECTIONS: usize = 64;
/// For `CONNECT`, and again for the TLS after it.
const OPENING: Duration = Duration::from_secs(10);
/// For the next request to come, whole.
const NEXT: Duration = Duration::from_secs(30);
/// For everything on a connection, also a tool that stops reading.
const LIFE: Duration = Duration::from_secs(60 * 60);
/// The most bytes and lines before a request's end.
const HEAD: usize = 16 << 10;
const LINES: usize = 64;
/// Headers with which a tool sends what opens a private registry. Only that one is there is known.
const KEYS: [&str; 4] = ["authorization", "proxy-authorization", "cookie", "npm-otp"];

/// The SELinux label with which a confined container may connect. It goes on the socket itself; the
/// file of its name is relabelled by Podman.
const LABEL: &str = "system_u:system_r:container_t:s0";

/// The package store as the isolated commands of the app are given it.
pub(crate) struct Shop {
    pub(super) store: Arc<Store>,
    /// Where the settings are, Privado among them.
    pub(super) config_dir: PathBuf,
    pub(super) authority: Authority,
    /// The helper that runs inside, and a folder of this person only.
    pub(super) relay: PathBuf,
    pub(super) runtime: PathBuf,
    /// The folders for whose commands it was said that they have no way here.
    pub(super) unreached: Arc<Mutex<HashSet<PathBuf>>>,
}

/// A command's way to the store. When it is dropped nothing listens any more.
pub(crate) struct Way {
    folder: PathBuf,
    listening: JoinHandle<()>,
}

/// What the assistant is told of the store at the end of one command.
pub(crate) struct Words {
    visit: Arc<Visit>,
    reached: Arc<AtomicBool>,
    /// Where the command runs.
    folder: PathBuf,
    unreached: Arc<Mutex<HashSet<PathBuf>>>,
}

/// Said once in a folder, when a command got no way or its helper did not come.
pub(super) const UNREACHED: &str = "Packages cannot be fetched from npm, PyPI or crates.io in \
    isolated commands here, because the way to Cortex's package store did not open. The commands \
    still run. Do not try to install packages again; tell the person.";

impl Words {
    /// `failed` is what a command that failed printed, or the end of it; `None` for one that ended
    /// well, for which nothing is looked for.
    pub(crate) async fn told(&self, failed: Option<String>) -> Vec<String> {
        if self.reached.load(Ordering::Relaxed) {
            let Some(output) = failed else {
                return self.visit.said(None);
            };
            let visit = self.visit.clone();
            let needed = tokio::task::spawn_blocking(move || visit.needed(&output)).await;
            return self.visit.said(Some(&needed.unwrap_or_default()));
        }
        let mut told = self
            .unreached
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let first = told.insert(self.folder.clone());
        first.then(|| UNREACHED.to_owned()).into_iter().collect()
    }
}

/// The start of the name of a command's folder.
const FOLDER: &str = "cortex-packages-";

impl Shop {
    /// Off: commands start as if there were none.
    pub(crate) fn is_on(&self) -> bool {
        kept::STATE.load(&self.config_dir).is_on()
    }

    /// A way for one command in `folder`, which is of `project`, asked for in the work of its chat.
    /// Without one, which is told, the command still runs.
    pub(crate) fn way(&self, folder: &Path, project: String) -> (Option<Way>, Words) {
        let words = Words {
            visit: Arc::new(Visit::new(&self.config_dir, project, folder)),
            reached: Arc::default(),
            folder: folder.to_path_buf(),
            unreached: self.unreached.clone(),
        };
        let way = self.open(&words);
        let way = way.inspect_err(|why| log::warn!("no way to the package store: {why}"));
        (way.ok(), words)
    }

    /// The names of the files go at the first connection, when they are mounted: from then on
    /// nobody else can find them, whatever happens to the app.
    fn open(&self, words: &Words) -> io::Result<Way> {
        // One at a time, so that a new folder is not taken for one that was left.
        let alone = File::open(&self.runtime)?;
        alone.lock()?;
        remove_left(&self.runtime);
        let folder = tempfile::Builder::new()
            .prefix(FOLDER)
            .permissions(Permissions::from_mode(0o700))
            .tempdir_in(&self.runtime)?;
        let path = folder.path().to_path_buf();
        check_mount_path(&path).map_err(io::Error::other)?;
        // The system lets go of it when the app ends, also when it is killed.
        let lock = File::open(folder.path())?;
        lock.try_lock()?;
        if !runs_programs(&lock)? {
            return Err(io::Error::other("no program runs from the runtime folder"));
        }
        let at = |file: &str| path.join(file);
        std::fs::copy(&self.relay, at(RELAY))?;
        std::fs::set_permissions(at(RELAY), Permissions::from_mode(0o555))?;
        self.authority.write_certificate(folder.path())?;
        let listener = bind(&at(SOCKET))?;
        std::fs::set_permissions(at(SOCKET), Permissions::from_mode(0o600))?;
        listener.set_nonblocking(true)?;
        let listener = UnixListener::from_std(listener)?;
        let tls = TlsAcceptor::from(self.authority.server());
        let counter = (self.store.clone(), tls, words.visit.clone());
        let listen = listen(listener, (folder, lock), words.reached.clone(), counter);
        Ok(Way {
            folder: path,
            listening: tokio::spawn(listen),
        })
    }
}

impl Way {
    /// What `cortex_machines::task_shell` mounts.
    pub(crate) fn folder(&self) -> &Path {
        &self.folder
    }
}

impl Drop for Way {
    fn drop(&mut self) {
        self.listening.abort();
    }
}

/// Removes what an app that was killed left before its command came to the socket. Nothing listens
/// there, and no command is given another's folder.
fn remove_left(runtime: &Path) {
    for entry in std::fs::read_dir(runtime).into_iter().flatten().flatten() {
        let ours = entry.file_name().to_string_lossy().starts_with(FOLDER);
        // A link is none.
        let is_folder = entry.file_type().is_ok_and(|kind| kind.is_dir());
        let free = || File::open(entry.path()).is_ok_and(|folder| folder.try_lock().is_ok());
        if ours && is_folder && free() {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

/// Whether the helper can start from there. Mounted in the isolation, it keeps that rule.
fn runs_programs(folder: &File) -> io::Result<bool> {
    let flags = rustix::fs::fstatvfs(folder)?.f_flag;
    Ok(!flags.contains(rustix::fs::StatVfsMountFlags::NOEXEC))
}

/// The label is asked for on a thread that ends here, so that no other socket of the app gets it.
/// Without SELinux there is none.
fn bind(path: &Path) -> io::Result<StdListener> {
    let labelled = || {
        let _ = std::fs::write("/proc/thread-self/attr/sockcreate", LABEL);
        StdListener::bind(path)
    };
    let made = std::thread::scope(|scope| scope.spawn(labelled).join());
    made.unwrap_or_else(|_| Err(io::Error::other("the socket was not made")))
}

type Counter = (Arc<Store>, TlsAcceptor, Arc<Visit>);

async fn listen(
    listener: UnixListener,
    folder: (TempDir, File),
    reached: Arc<AtomicBool>,
    counter: Counter,
) {
    let mut folder = Some(folder);
    let me = rustix::process::geteuid().as_raw();
    // Dropped with this, it ends them all.
    let mut open = JoinSet::new();
    loop {
        while open.try_join_next().is_some() {}
        if open.len() >= CONNECTIONS {
            open.join_next().await;
        }
        let Ok((tool, _)) = listener.accept().await else {
            // Too many files are open, for example.
            sleep(Duration::from_millis(50)).await;
            continue;
        };
        if tool.peer_cred().map_or(true, |peer| peer.uid() != me) {
            continue;
        }
        drop(folder.take());
        reached.store(true, Ordering::Relaxed);
        open.spawn(timeout(LIFE, connection(tool, counter.clone())));
    }
}

/// One connection of a tool. `None` when it did not open as it should.
async fn connection(mut tool: UnixStream, (store, tls, visit): Counter) -> Option<()> {
    let host = match timeout(OPENING, target(&mut tool)).await.ok()?.ok()? {
        Ok(host) => host,
        Err(elsewhere) => {
            if let Some(host) = elsewhere {
                visit.asked_elsewhere(&host);
            }
            let text = Refused::Host.to_string();
            let head = "HTTP/1.1 403 Forbidden\r\nConnection: close\r\nContent-Length:";
            let answer = format!("{head} {}\r\n\r\n{text}", text.len());
            return timeout(OPENING, tool.write_all(answer.as_bytes()))
                .await
                .ok()?
                .ok();
        }
    };
    tool.write_all(b"HTTP/1.1 200 Connection established\r\n\r\n")
        .await
        .ok()?;
    let tool = timeout(OPENING, tls.accept(tool)).await.ok()?.ok()?;
    if tool.get_ref().1.server_name() != Some(host) {
        return None;
    }
    // Called for each request, however many come on the connection.
    let service = service_fn(|request| async {
        let served = answer(request, host, &store, &visit).await;
        Ok::<_, Infallible>(response(served))
    });
    http1::Builder::new()
        .timer(TokioTimer::new())
        .header_read_timeout(NEXT)
        .max_buf_size(HEAD)
        .max_headers(LINES)
        .serve_connection(TokioIo::new(tool), service)
        .await
        .ok()
}

/// The host that a tool asks to be connected to, or the one that is not served.
async fn target(tool: &mut UnixStream) -> io::Result<Result<&'static str, Option<String>>> {
    let mut head = Vec::with_capacity(1024);
    while egress::head_end(&head).is_none() {
        if head.len() > HEAD || tool.read_buf(&mut head).await? == 0 {
            return Err(io::ErrorKind::InvalidData.into());
        }
    }
    // All that came: a tool waits for the answer before it says more, so more is refused.
    Ok(match egress::parse(&head) {
        Ok(head) if head.kind == Kind::Tunnel => {
            connects_to(&format!("{}:{}", head.host, head.port)).map_err(|_| Some(head.host))
        }
        _ => Err(None),
    })
}

/// Judges one request: `host` is the one that the connection was opened for.
async fn answer(
    request: Request<Incoming>,
    host: &'static str,
    store: &Arc<Store>,
    visit: &Visit,
) -> Result<Served, No> {
    let mut named = request.headers().get_all(HOST).iter();
    let same = |name: &[u8]| name.strip_suffix(b":443").unwrap_or(name) == host.as_bytes();
    let is_named = named.next().is_some_and(|name| same(name.as_bytes()));
    if !is_named || named.next().is_some() || request.uri().authority().is_some() {
        return Err(Refused::Host.into());
    }
    if KEYS.iter().any(|key| request.headers().contains_key(*key)) {
        visit.had_key();
    }
    let path = request.uri().path_and_query();
    let path = path.map_or("", |path| path.as_str());
    let asked = asked(request.method().as_str(), host, path)?;
    if !request.body().is_end_stream() {
        return Err(No::HasBody);
    }
    store.serve(asked, visit).await
}

fn response(served: Result<Served, No>) -> Response<Body> {
    // What follows a body that was not read could be taken for another request.
    let ends = matches!(served, Err(No::HasBody));
    let (status, served) = match served {
        Ok(served) => (StatusCode::OK, served),
        Err(no) => {
            let (status, text) = match no {
                No::NotAsked(why) => (StatusCode::FORBIDDEN, why.to_string()),
                No::HasBody => (StatusCode::FORBIDDEN, "nothing can be sent here".into()),
                No::NotThere => (
                    StatusCode::NOT_FOUND,
                    "the registry has no such file".into(),
                ),
                No::Refused(why) => (StatusCode::FORBIDDEN, why),
                No::Ask(question) => (StatusCode::FORBIDDEN, question.sentence()),
                No::Failed(why) | No::CannotAsk(why) => (StatusCode::BAD_GATEWAY, why.into()),
            };
            let (size, body) = (text.len() as u64, Body::from(text));
            let kind = "text/plain; charset=utf-8";
            (status, Served { kind, size, body })
        }
    };
    let mut response = Response::new(served.body);
    *response.status_mut() = status;
    let headers = response.headers_mut();
    headers.insert(CONTENT_TYPE, HeaderValue::from_static(served.kind));
    headers.insert(CONTENT_LENGTH, served.size.into());
    if ends {
        headers.insert(CONNECTION, HeaderValue::from_static("close"));
    }
    response
}

#[cfg(test)]
mod tests;
