//! The socket through which one isolated command reaches the package store, and nothing else
//! (design D2 and D3 of `trusted-packages`).
//!
//! The helper inside passes the tools' connections here as they are. Each opens with `CONNECT` to
//! one of the registries' hosts; the store then ends the TLS itself and judges every request on the
//! connection by itself. Nothing a command sends goes further than here.
//!
//! Each command has its own socket, connections and limits, so a tool that is slow or says nothing
//! holds up only itself.

#![cfg_attr(
    not(test),
    allow(dead_code, reason = "no command is given a way to the store yet")
)]

use std::convert::Infallible;
use std::fs::Permissions;
use std::io;
use std::os::unix::fs::PermissionsExt as _;
use std::os::unix::net::UnixListener as StdListener;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use axum::body::Body;
use axum::http::header::{CONNECTION, CONTENT_LENGTH, CONTENT_TYPE, HOST};
use axum::http::{HeaderValue, Request, Response, StatusCode};
use cortex_machines::egress::{self, Kind};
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

/// The SELinux label with which a confined container may connect. It goes on the socket itself; the
/// file of its name is relabelled by Podman.
const LABEL: &str = "system_u:system_r:container_t:s0";

/// A command's way to the store. When it is dropped nothing listens any more.
pub(super) struct Way {
    folder: PathBuf,
    visit: Arc<Visit>,
    reached: Arc<AtomicBool>,
    listening: JoinHandle<()>,
}

impl Way {
    /// Makes one in `runtime`, a folder of this person only; `relay` is the helper. The names of
    /// the files go at the first connection, when they are mounted: from then on nobody else can
    /// find them, whatever happens to the app.
    pub(super) fn open(
        store: Arc<Store>,
        authority: &Authority,
        relay: &Path,
        runtime: &Path,
    ) -> io::Result<Self> {
        let folder = tempfile::Builder::new()
            .prefix("cortex-packages-")
            .permissions(Permissions::from_mode(0o700))
            .tempdir_in(runtime)?;
        let at = |file: &str| folder.path().join(file);
        std::fs::copy(relay, at(RELAY))?;
        std::fs::set_permissions(at(RELAY), Permissions::from_mode(0o555))?;
        authority.write_certificate(folder.path())?;
        let listener = bind(&at(SOCKET))?;
        std::fs::set_permissions(at(SOCKET), Permissions::from_mode(0o600))?;
        listener.set_nonblocking(true)?;
        let listener = UnixListener::from_std(listener)?;
        let (visit, reached) = (Arc::<Visit>::default(), Arc::<AtomicBool>::default());
        let tls = TlsAcceptor::from(authority.server());
        Ok(Self {
            folder: folder.path().to_path_buf(),
            visit: visit.clone(),
            reached: reached.clone(),
            listening: tokio::spawn(listen(listener, folder, reached, (store, tls, visit))),
        })
    }

    /// What `cortex_machines::task_shell` mounts.
    pub(super) fn folder(&self) -> &Path {
        &self.folder
    }

    /// Whether the helper came. When it did not, the command has no way to packages.
    pub(super) fn reached(&self) -> bool {
        self.reached.load(Ordering::Relaxed)
    }

    pub(super) fn said(&self, failed: bool) -> Vec<String> {
        self.visit.said(failed)
    }
}

impl Drop for Way {
    fn drop(&mut self) {
        self.listening.abort();
    }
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

type Shop = (Arc<Store>, TlsAcceptor, Arc<Visit>);

async fn listen(listener: UnixListener, folder: TempDir, reached: Arc<AtomicBool>, shop: Shop) {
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
        open.spawn(timeout(LIFE, connection(tool, shop.clone())));
    }
}

/// One connection of a tool. `None` when it did not open as it should.
async fn connection(mut tool: UnixStream, (store, tls, visit): Shop) -> Option<()> {
    let host = match timeout(OPENING, target(&mut tool)).await.ok()?.ok()? {
        Ok(host) => host,
        Err(why) => {
            let text = why.to_string();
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

/// The host that a tool asks to be connected to.
async fn target(tool: &mut UnixStream) -> io::Result<Result<&'static str, Refused>> {
    let mut head = Vec::with_capacity(1024);
    while egress::head_end(&head).is_none() {
        if head.len() > HEAD || tool.read_buf(&mut head).await? == 0 {
            return Err(io::ErrorKind::InvalidData.into());
        }
    }
    // All that came: a tool waits for the answer before it says more, so more is refused.
    Ok(match egress::parse(&head) {
        Ok(head) if head.kind == Kind::Tunnel => {
            connects_to(&format!("{}:{}", head.host, head.port))
        }
        _ => Err(Refused::Host),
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
                No::Failed(why) => (StatusCode::BAD_GATEWAY, why.into()),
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
