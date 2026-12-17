//! The agent's live screen (roadmap R6.5, report 07 §6.5 and §8): a WebSocket on `127.0.0.1`
//! that the window's viewer (noVNC) connects to, and a relay from it to the machine's VNC.
//!
//! Each time the panel opens, [`open`] binds a new listener on loopback, on a random port, and
//! makes a random single-use token. The listener accepts the first connection whose path, token
//! and `Origin` pass [`rfb::check_request`], then closes; if none comes in [`UNUSED`], the session
//! ends. Behind the accepted connection, `podman exec -i` runs a byte relay to the VNC server on
//! the machine's own loopback (see [`relay_args`]): no port of the machine is published and its
//! network stays off. The viewer's bytes pass through [`rfb::Filter`]: the person's keys and
//! pointer reach the machine only while the backend's state says the person holds it (R6.6,
//! [`super::control`]), read for every message; otherwise no input reaches the machine whatever
//! the window sends, and a click or key while the agent acts pauses it.
//!
//! The stream ends when the window closes the socket or the panel ([`close`]), when the machine
//! is stopped or destroyed ([`Streams::end_agent`], from the life cycle), or when the machine
//! stops by itself (the exec ends).

use std::collections::HashMap;
use std::ffi::OsString;
use std::net::Ipv4Addr;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use cortex_machines::policy::{self, Change};
use cortex_machines::rfb::{self, Filter};
use futures::{SinkExt, StreamExt};
use serde::Serialize;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;
use tokio_tungstenite::tungstenite::handshake::server::{ErrorResponse, Request, Response};
use tokio_tungstenite::tungstenite::http::StatusCode;
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::WebSocketStream;

use super::control::Controls;
use super::image::Runner;
use super::lifecycle::Manager;
use super::{MachineState, Machines};
use crate::chat::error::ChatError;

/// The origins of the app's own window: Tauri 2 serves it as `tauri://localhost` on Linux and
/// macOS and as `http(s)://tauri.localhost` on Windows.
const ORIGINS: [&str; 3] = [
    "tauri://localhost",
    "http://tauri.localhost",
    "https://tauri.localhost",
];

/// How long a session waits for the panel to connect before its token dies.
const UNUSED: Duration = Duration::from_secs(30);

/// How long one connection may take to finish its handshake.
const HANDSHAKE: Duration = Duration::from_secs(5);

/// How many refused handshakes end a session: the panel needs one try, so a stream of refusals
/// is someone else guessing (and filling the log).
const REFUSALS: usize = 16;

/// The longest one write to either side may wait: a side that stops reading ends the stream.
const WRITE_LIMIT: Duration = Duration::from_secs(10);

/// The largest message the viewer may send: its real messages are a few bytes.
const MESSAGE_LIMIT: usize = 1 << 20;

/// The relay inside the machine: bash opens the VNC port on the container's own loopback as fd 3,
/// one `cat` copies the machine's screen to the exec's output, another copies the viewer's
/// (filtered) bytes to VNC; when either ends (the bridge closes the exec's input, or VNC closes),
/// both stop, are reaped, and the exec ends. Standard input is kept as fd 4 first, because bash
/// gives a background command `/dev/null` as its input.
const RELAY: &str = "exec 3<>/dev/tcp/127.0.0.1/5900 4<&0 || exit 1; \
    cat <&3 & a=$!; cat <&4 >&3 & b=$!; wait -n; kill $a $b 2>/dev/null; wait; exit 0";

/// Where the panel connects, and the session's id to close it with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct MachineScreenSession {
    /// `ws://127.0.0.1:<port>/machine/<agent>?token=<token>`.
    pub url: String,
    pub session: String,
}

struct Session {
    agent: String,
    /// Dropping it (removing the session) ends the session's task.
    _end: watch::Sender<()>,
}

/// The live screens while the app runs, kept in [`Machines`]: session id → its agent.
#[derive(Default)]
pub(crate) struct Streams {
    sessions: Arc<Mutex<HashMap<String, Session>>>,
}

fn lock(sessions: &Mutex<HashMap<String, Session>>) -> MutexGuard<'_, HashMap<String, Session>> {
    sessions.lock().unwrap_or_else(|e| e.into_inner())
}

impl Streams {
    /// Ends every stream of `agent`'s machine (it is stopping, going, or gets a new panel).
    pub(crate) fn end_agent(&self, agent: &str) {
        lock(&self.sessions).retain(|_, s| s.agent != agent);
    }

    #[cfg(test)]
    pub(crate) fn live(&self) -> usize {
        lock(&self.sessions).len()
    }
}

/// Ends a panel's session, if it is still there.
pub(crate) fn close(machines: &Machines, session: &str) {
    lock(&machines.streams.sessions).remove(session);
}

/// The arguments after `podman` that relay the viewer's bytes to the VNC server inside the
/// container `id` (the id from the labelled list). A fixed argv: nothing in it comes from the
/// window.
pub(crate) fn relay_args(id: &str) -> Vec<OsString> {
    ["exec", "-i", id, "bash", "-c", RELAY]
        .iter()
        .map(OsString::from)
        .collect()
}

fn random_hex<const N: usize>() -> String {
    let bytes: [u8; N] = rand::random();
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Opens a live screen of `agent`'s running machine; `relay` runs its exec (Podman, or a fake).
pub(crate) async fn open(
    manager: &Manager<'_>,
    relay: Arc<dyn Runner>,
    agent: &str,
) -> Result<MachineScreenSession, ChatError> {
    if !crate::chat::store::valid_id(agent) {
        return Err(ChatError::Invalid("Invalid agent id.".into()));
    }
    if !manager.runner.reachable() {
        return Err(ChatError::Invalid("Podman cannot be reached.".into()));
    }
    let machine = manager
        .list()
        .await?
        .into_iter()
        .find(|m| m.agent == agent && m.state == MachineState::Running)
        .ok_or_else(|| ChatError::Invalid("The machine is not running.".into()))?;
    let streams = &manager.machines.streams;
    // One stream per agent: a new panel ends the old one, and its token with it.
    streams.end_agent(agent);
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
        .await
        .map_err(ChatError::internal)?;
    let port = listener.local_addr().map_err(ChatError::internal)?.port();
    let token = random_hex::<32>();
    let session = random_hex::<16>();
    let (end_tx, end) = watch::channel(());
    lock(&streams.sessions).insert(
        session.clone(),
        Session {
            agent: agent.to_string(),
            _end: end_tx,
        },
    );
    let path = format!("/machine/{agent}");
    let url = format!("ws://127.0.0.1:{port}{path}?token={token}");
    tokio::spawn(serve(Serve {
        listener,
        path,
        token,
        args: relay_args(&machine.id),
        relay,
        end,
        sessions: Arc::clone(&streams.sessions),
        session: session.clone(),
        controls: manager.machines.controls.clone(),
        agent: agent.to_string(),
    }));
    Ok(MachineScreenSession { url, session })
}

struct Serve {
    listener: TcpListener,
    path: String,
    token: String,
    args: Vec<OsString>,
    relay: Arc<dyn Runner>,
    end: watch::Receiver<()>,
    sessions: Arc<Mutex<HashMap<String, Session>>>,
    session: String,
    controls: Controls,
    agent: String,
}

fn config() -> WebSocketConfig {
    WebSocketConfig::default()
        .max_message_size(Some(MESSAGE_LIMIT))
        .max_frame_size(Some(MESSAGE_LIMIT))
}

/// One session: wait for the panel's connection, then relay until something ends it.
async fn serve(s: Serve) {
    let Serve {
        listener,
        path,
        token,
        args,
        relay,
        mut end,
        sessions,
        session,
        controls,
        agent,
    } = s;
    let deadline = tokio::time::sleep(UNUSED);
    tokio::pin!(deadline);
    let mut refused = 0;
    let ws = loop {
        tokio::select! {
            _ = end.changed() => break None,
            () = &mut deadline => break None,
            accepted = listener.accept() => {
                let Ok((tcp, peer)) = accepted else { continue };
                // Bound to loopback already; a peer from elsewhere is never served.
                if !peer.ip().is_loopback() {
                    continue;
                }
                if let Some(ws) = handshake(tcp, &path, &token).await {
                    break Some(ws);
                }
                refused += 1;
                if refused >= REFUSALS {
                    log::warn!("Live screen: too many refused connections; the session ended.");
                    break None;
                }
            }
        }
    };
    // The token is spent: nothing else can connect.
    drop(listener);
    if let Some(ws) = ws {
        let link = Link {
            relay: relay.as_ref(),
            args: &args,
            controls: &controls,
            agent: &agent,
        };
        pump(ws, link, &mut end).await;
        // The person cannot act through a closed screen: a machine they held stays paused.
        controls.apply(&agent, Change::StreamEnded);
    }
    lock(&sessions).remove(&session);
}

/// The WebSocket handshake, refused with 403 unless [`rfb::check_request`] passes.
async fn handshake(tcp: TcpStream, path: &str, token: &str) -> Option<WebSocketStream<TcpStream>> {
    // The callback's type is tungstenite's, and its error is the HTTP answer itself.
    #[allow(clippy::result_large_err)]
    let check = |request: &Request, response: Response| -> Result<Response, ErrorResponse> {
        let target = request.uri().path_and_query().map_or("", |p| p.as_str());
        let origin = request
            .headers()
            .get("origin")
            .and_then(|o| o.to_str().ok());
        match rfb::check_request(target, origin, path, token, &ORIGINS) {
            Ok(()) => Ok(response),
            Err(refusal) => {
                log::warn!("Live screen: refused a connection ({refusal:?}).");
                let mut refused = ErrorResponse::new(None);
                *refused.status_mut() = StatusCode::FORBIDDEN;
                Err(refused)
            }
        }
    };
    let accept = tokio_tungstenite::accept_hdr_async_with_config(tcp, check, Some(config()));
    tokio::time::timeout(HANDSHAKE, accept).await.ok()?.ok()
}

/// What the pump reaches: the relay's command, and the agent whose control state it follows.
struct Link<'a> {
    relay: &'a dyn Runner,
    args: &'a [OsString],
    controls: &'a Controls,
    agent: &'a str,
}

/// Writes `bytes` to the machine, in [`WRITE_LIMIT`]; whether it went.
async fn to_machine(input: &mut (impl AsyncWriteExt + Unpin), bytes: &[u8]) -> bool {
    if bytes.is_empty() {
        return true;
    }
    let written = tokio::time::timeout(WRITE_LIMIT, async {
        input.write_all(bytes).await?;
        input.flush().await
    });
    matches!(written.await, Ok(Ok(())))
}

/// Copies the machine's screen to the viewer and the viewer's allowed bytes to the machine. The
/// person's input goes through only while the agent's state is [`policy::forwards_input`], read
/// for each message; when the person's hold ends, what they held down is let go.
async fn pump(ws: WebSocketStream<TcpStream>, link: Link<'_>, end: &mut watch::Receiver<()>) {
    let (mut tx, mut rx) = ws.split();
    let mut piped = match link.relay.pipe(link.args).await {
        Ok(piped) => piped,
        Err(e) => {
            log::warn!("Live screen: the relay did not start: {e}");
            let _ = tx.close().await;
            return;
        }
    };
    let mut state = link.controls.subscribe(link.agent);
    let mut holding = policy::forwards_input(state.borrow_and_update().control);
    let mut filter = Filter::default();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        tokio::select! {
            _ = end.changed() => break,
            changed = state.changed() => {
                if changed.is_err() {
                    break;
                }
                let now = policy::forwards_input(state.borrow_and_update().control);
                if holding && !now && !to_machine(&mut piped.input, &filter.release()).await {
                    break;
                }
                holding = now;
            },
            read = piped.output.read(&mut buf) => match read {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    let sent = tokio::time::timeout(WRITE_LIMIT, tx.send(Message::binary(buf[..n].to_vec())));
                    if !matches!(sent.await, Ok(Ok(()))) {
                        break;
                    }
                }
            },
            message = rx.next() => match message {
                Some(Ok(Message::Binary(bytes))) => {
                    // The state now, not when the last change was seen.
                    let forward = policy::forwards_input(link.controls.control(link.agent));
                    match filter.feed(&bytes, forward) {
                        Ok(fed) => {
                            if fed.input && !forward {
                                link.controls.apply(link.agent, Change::PersonInput);
                            }
                            if !to_machine(&mut piped.input, &fed.out).await {
                                break;
                            }
                        }
                        Err(e) => {
                            log::warn!("Live screen: ended the stream: {e}.");
                            break;
                        }
                    }
                }
                Some(Ok(Message::Ping(_) | Message::Pong(_) | Message::Frame(_))) => {}
                // Text, a close, an error or the end of the socket.
                _ => break,
            },
        }
    }
    // Nothing stays held in the machine after the stream.
    let _ = to_machine(&mut piped.input, &filter.release()).await;
    let _ = tx.send(Message::Close(None)).await;
    let _ = tx.close().await;
    piped.end().await;
}

#[cfg(test)]
mod tests;
