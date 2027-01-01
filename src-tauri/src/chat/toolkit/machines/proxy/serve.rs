//! One connection through an agent machine's proxy (R6.12 design D3): read the head within its
//! limits, decide with `cortex_machines::egress`, resolve the name, check every address, connect
//! to one that passed, and copy bytes both ways within the idle, life and byte limits. Every
//! request that arrived is recorded once, when it ends, by host and method only.

use std::net::SocketAddr;
use std::sync::atomic::{AtomicU16, AtomicU64, Ordering};
use std::time::Instant;

use cortex_machines::egress::{self, Head, Kind, Refusal};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::sync::watch;

use super::{Live, World};
use crate::chat::audit::{NetOutcome, NetRequest};

const ESTABLISHED: &[u8] = b"HTTP/1.1 200 Connection established\r\n\r\n";

/// Serves one connection whose first bytes are `buf`. Returns the host when the agent's list
/// refused it, so the caller can tell the window.
pub(crate) async fn serve<S>(
    mut conn: S,
    mut buf: Vec<u8>,
    live: &Live,
    world: &dyn World,
) -> Option<String>
where
    S: AsyncRead + AsyncWrite + Unpin + Send,
{
    let started = Instant::now();
    let end = tokio::time::timeout(egress::HEAD_TIME, read_head(&mut conn, &mut buf))
        .await
        .ok()
        .flatten();
    let head = match end
        .ok_or(Refusal::BadRequest)
        .and_then(|end| egress::parse(&buf[..end]))
    {
        Ok(head) => head,
        Err(refusal) => {
            let _ = conn.write_all(&refusal.response("")).await;
            world.record(entry(live, None, refusal.into(), 0, started));
            return None;
        }
    };
    let end = end.unwrap_or(buf.len());
    let (mode, listed) = live.decide(&head.host);
    if let Err(refusal) = egress::check(&head, mode, |_| listed) {
        let _ = conn.write_all(&refusal.response(&head.host)).await;
        world.record(entry(live, Some(&head), refusal.into(), 0, started));
        if refusal == Refusal::NotListed {
            live.blocked(&head.host);
            return Some(head.host);
        }
        return None;
    }
    // Until it is connected and has the first bytes, a request ends with the proxy; after that
    // the relay sees to it.
    let mut closed = live.stopped();
    let cut_short = || {
        let (status, reason) = (502, "ended before it was answered");
        let outcome = NetOutcome::Failed { status, reason };
        world.record(entry(live, Some(&head), outcome, 0, started));
    };
    let connected = tokio::select! {
        biased;
        _ = closed.wait_for(|s| *s) => {
            cut_short();
            return None;
        }
        connected = connect(&head, live, world) => connected,
    };
    let mut upstream = match connected {
        Ok(upstream) => world.pass().over(&head.host, upstream),
        Err(refusal) => {
            let _ = conn.write_all(&refusal.response(&head.host)).await;
            world.record(entry(live, Some(&head), refusal.into(), 0, started));
            return None;
        }
    };
    let mut out = match &head.kind {
        Kind::Tunnel => {
            if conn.write_all(ESTABLISHED).await.is_err() {
                cut_short();
                return None;
            }
            Vec::new()
        }
        Kind::Forward { head } => head.clone(),
    };
    out.extend_from_slice(&buf[end..]);
    let sent = tokio::select! {
        biased;
        _ = closed.wait_for(|s| *s) => {
            cut_short();
            return None;
        }
        sent = upstream.write_all(&out) => sent,
    };
    if sent.is_err() {
        world.record(entry(
            live,
            Some(&head),
            Refusal::Unreachable.into(),
            0,
            started,
        ));
        return None;
    }
    let sniff = matches!(head.kind, Kind::Forward { .. });
    let (bytes, status) = relay(conn, upstream, sniff, live.stopped()).await;
    let status = if sniff { status } else { 200 };
    let done = NetOutcome::Allowed { status };
    world.record(entry(
        live,
        Some(&head),
        done,
        bytes + out.len() as u64,
        started,
    ));
    None
}

/// Reads until the head's blank line; `None` when the connection ends first or the head grows
/// past [`egress::HEAD_LIMIT`].
async fn read_head<S: AsyncRead + Unpin>(conn: &mut S, buf: &mut Vec<u8>) -> Option<usize> {
    let mut chunk = [0u8; 4096];
    loop {
        if let Some(end) = egress::head_end(buf) {
            return Some(end);
        }
        if buf.len() > egress::HEAD_LIMIT {
            return None;
        }
        match conn.read(&mut chunk).await {
            Ok(0) | Err(_) => return None,
            Ok(n) => buf.extend_from_slice(&chunk[..n]),
        }
    }
}

/// Resolves the head's host, checks every address, and connects to the first that answers,
/// never to an address that was not checked.
async fn connect(
    head: &Head,
    live: &Live,
    world: &dyn World,
) -> Result<tokio::net::TcpStream, Refusal> {
    let addresses = tokio::time::timeout(egress::LOOKUP_TIME, world.resolve(&head.host, head.port))
        .await
        .ok()
        .and_then(Result::ok)
        .unwrap_or_default();
    egress::check_addresses(&addresses, live.own())?;
    for ip in addresses {
        let to = SocketAddr::new(ip, head.port);
        if let Ok(Ok(stream)) = tokio::time::timeout(egress::CONNECT_TIME, world.dial(to)).await {
            return Ok(stream);
        }
    }
    Err(Refusal::Unreachable)
}

/// The activity log's entry: host and port, the method, how it ended. Never the path.
fn entry(
    live: &Live,
    head: Option<&Head>,
    outcome: NetOutcome,
    bytes: u64,
    started: Instant,
) -> NetRequest {
    NetRequest {
        agent: live.name(),
        method: head.map(|h| h.method.clone()).unwrap_or_default(),
        host: head.map(|h| h.host.clone()).unwrap_or_default(),
        port: head.map_or(0, |h| h.port),
        outcome,
        bytes,
        millis: started.elapsed().as_millis().min(u128::from(u64::MAX)) as u64,
    }
}

impl From<Refusal> for NetOutcome {
    fn from(refusal: Refusal) -> Self {
        let (status, reason) = (refusal.status(), refusal.reason());
        match refusal {
            Refusal::Unresolved | Refusal::Unreachable => NetOutcome::Failed { status, reason },
            _ => NetOutcome::Denied { status, reason },
        }
    }
}

/// Copies bytes both ways until both sides end, nothing moves for
/// [`egress::IDLE_TIME`], the connection reaches [`egress::LIFE_TIME`], or the machine's proxy
/// closes. Gives the bytes carried and, for plain HTTP (`sniff`), the response's status.
async fn relay<A, B>(a: A, b: B, sniff: bool, mut stopped: watch::Receiver<bool>) -> (u64, u16)
where
    A: AsyncRead + AsyncWrite + Unpin + Send,
    B: AsyncRead + AsyncWrite + Unpin + Send,
{
    let (a_read, a_write) = tokio::io::split(a);
    let (b_read, b_write) = tokio::io::split(b);
    let start = Instant::now();
    let (last, up, down) = (AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0));
    let status = AtomicU16::new(0);
    let pumps = async {
        tokio::join!(
            pump(a_read, b_write, &up, &last, start, None),
            pump(
                b_read,
                a_write,
                &down,
                &last,
                start,
                sniff.then_some(&status)
            ),
        )
    };
    let idle = async {
        let limit = egress::IDLE_TIME.as_millis() as u64;
        loop {
            tokio::time::sleep(egress::IDLE_TIME / 4).await;
            let now = start.elapsed().as_millis() as u64;
            if now.saturating_sub(last.load(Ordering::Relaxed)) >= limit {
                return;
            }
        }
    };
    tokio::select! {
        _ = pumps => {}
        _ = idle => {}
        _ = tokio::time::sleep(egress::LIFE_TIME) => {}
        _ = stopped.wait_for(|s| *s) => {}
    }
    let bytes = up.load(Ordering::Relaxed) + down.load(Ordering::Relaxed);
    (bytes, status.load(Ordering::Relaxed))
}

/// One direction: copies until the end, an error, or [`egress::BYTE_LIMIT`], then closes the
/// other side's writing half so it sees the end.
async fn pump<R, W>(
    mut from: R,
    mut to: W,
    count: &AtomicU64,
    last: &AtomicU64,
    start: Instant,
    status: Option<&AtomicU16>,
) where
    R: AsyncRead + Unpin,
    W: AsyncWrite + Unpin,
{
    let mut buf = vec![0u8; 16 * 1024];
    let mut first = true;
    loop {
        let n = match from.read(&mut buf).await {
            Ok(0) | Err(_) => break,
            Ok(n) => n,
        };
        if let (true, Some(status)) = (std::mem::take(&mut first), status) {
            if let Some(code) = egress::response_status(&buf[..n]) {
                status.store(code, Ordering::Relaxed);
            }
        }
        if count.fetch_add(n as u64, Ordering::Relaxed) + n as u64 > egress::BYTE_LIMIT {
            break;
        }
        if to.write_all(&buf[..n]).await.is_err() {
            break;
        }
        last.store(start.elapsed().as_millis() as u64, Ordering::Relaxed);
    }
    let _ = to.shutdown().await;
}
