//! Tests of the live screen's bridge against the fake Podman: real sockets on loopback, an
//! in-memory relay in place of `podman exec`.

use super::*;
use crate::chat::machines::image::MachineImage;
use crate::chat::machines::lifecycle::fake::Fake;
use crate::chat::machines::{MachineConfig, MachineStart};
use tokio_tungstenite::tungstenite::client::IntoClientRequest;

struct Setup {
    fake: Arc<Fake>,
    machines: Machines,
    image: MachineImage,
    dir: tempfile::TempDir,
}

impl Setup {
    async fn running(agent: &str) -> Self {
        let s = Setup {
            fake: Arc::new(Fake::new()),
            machines: Machines::default(),
            image: MachineImage::default(),
            dir: tempfile::tempdir().unwrap(),
        };
        let started = s
            .manager()
            .start(agent, &MachineConfig::default(), &mut |_| {})
            .await;
        assert_eq!(
            started,
            MachineStart::Done {
                state: MachineState::Running
            }
        );
        s
    }

    fn manager(&self) -> Manager<'_> {
        Manager {
            runner: self.fake.as_ref(),
            machines: &self.machines,
            image: &self.image,
            image_dir: self.dir.path().to_path_buf(),
            net_root: self.dir.path().join("net"),
            install: "test".into(),
        }
    }

    async fn open(&self, agent: &str) -> MachineScreenSession {
        open(&self.manager(), self.fake.clone(), agent)
            .await
            .unwrap()
    }

    fn relays(&self) -> Vec<Vec<String>> {
        self.fake
            .calls()
            .into_iter()
            .filter(|c| c[0] == "exec" && c.iter().any(|a| a == RELAY))
            .collect()
    }
}

type Client = WebSocketStream<tokio_tungstenite::MaybeTlsStream<TcpStream>>;

async fn connect(url: &str, origin: Option<&str>) -> Result<Client, String> {
    let mut request = url.into_client_request().unwrap();
    if let Some(origin) = origin {
        request
            .headers_mut()
            .insert("origin", origin.parse().unwrap());
    }
    tokio_tungstenite::connect_async(request)
        .await
        .map(|(ws, _)| ws)
        .map_err(|e| e.to_string())
}

const APP: Option<&str> = Some("tauri://localhost");

fn without_token(url: &str) -> String {
    url.split('?').next().unwrap().to_string()
}

/// Waits until the socket says it is closed (or ends), with a limit.
async fn closes(ws: &mut Client) -> bool {
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            match ws.next().await {
                Some(Ok(Message::Close(_))) | None | Some(Err(_)) => return true,
                Some(Ok(_)) => {}
            }
        }
    })
    .await
    .unwrap_or(false)
}

#[test]
fn the_relay_is_a_fixed_exec_on_the_container_id() {
    let args: Vec<String> = relay_args("abc123")
        .into_iter()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    assert_eq!(args[..5], ["exec", "-i", "abc123", "bash", "-c"]);
    assert_eq!(args[5], RELAY);
    assert!(RELAY.starts_with("exec 3<>/dev/tcp/127.0.0.1/5900 "));
    assert_eq!(args.len(), 6, "nothing from the window is added");
}

#[tokio::test]
async fn only_127_0_0_1_is_bound() {
    let s = Setup::running("agent-1").await;
    let opened = s.open("agent-1").await;
    assert!(opened.url.starts_with("ws://127.0.0.1:"), "{}", opened.url);
    assert!(opened.url.contains("/machine/agent-1?token="));
    let port: u16 = opened.url["ws://127.0.0.1:".len()..]
        .split('/')
        .next()
        .unwrap()
        .parse()
        .unwrap();
    assert_ne!(port, 0);
    // The same port on every other address of this computer refuses: only loopback listens.
    let outside = std::net::UdpSocket::bind("0.0.0.0:0")
        .and_then(|u| u.connect("192.0.2.1:9").map(|()| u))
        .and_then(|u| u.local_addr());
    if let Ok(addr) = outside {
        if !addr.ip().is_unspecified() && !addr.ip().is_loopback() {
            assert!(TcpStream::connect((addr.ip(), port)).await.is_err());
        }
    }
}

#[tokio::test]
async fn no_token_or_a_wrong_token_is_refused() {
    let s = Setup::running("agent-1").await;
    let opened = s.open("agent-1").await;
    let bare = without_token(&opened.url);
    assert!(connect(&bare, APP).await.is_err());
    assert!(connect(&format!("{bare}?token=0000"), APP).await.is_err());
    let token = opened.url.split("token=").nth(1).unwrap();
    let other = format!("{}?token={token}", bare.replace("agent-1", "agent-2"));
    assert!(connect(&other, APP).await.is_err());
    assert!(s.relays().is_empty(), "nothing reached the machine");
    // The panel still gets in afterwards.
    assert!(connect(&opened.url, APP).await.is_ok());
}

#[tokio::test]
async fn another_origin_is_refused() {
    let s = Setup::running("agent-1").await;
    let opened = s.open("agent-1").await;
    assert!(connect(&opened.url, None).await.is_err());
    assert!(connect(&opened.url, Some("http://localhost:8080"))
        .await
        .is_err());
    assert!(connect(&opened.url, Some("null")).await.is_err());
    assert!(s.relays().is_empty());
    assert!(connect(&opened.url, Some("http://tauri.localhost"))
        .await
        .is_ok());
}

#[tokio::test]
async fn the_token_works_once() {
    let s = Setup::running("agent-1").await;
    let opened = s.open("agent-1").await;
    let _first = connect(&opened.url, APP).await.unwrap();
    assert!(connect(&opened.url, APP).await.is_err());
    assert_eq!(s.relays().len(), 1);
}

#[tokio::test]
async fn reopening_ends_the_old_session_with_a_new_token() {
    let s = Setup::running("agent-1").await;
    let first = s.open("agent-1").await;
    let mut ws = connect(&first.url, APP).await.unwrap();
    let second = s.open("agent-1").await;
    assert_ne!(first.url, second.url);
    assert_ne!(first.session, second.session);
    assert!(closes(&mut ws).await);
    assert_eq!(s.machines.streams.live(), 1);
}

#[tokio::test]
async fn the_screen_flows_and_input_never_reaches_the_machine() {
    let s = Setup::running("agent-1").await;
    let opened = s.open("agent-1").await;
    let mut ws = connect(&opened.url, APP).await.unwrap();
    // The machine speaks first.
    let mut vnc = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            if let Some(v) = s.fake.vnc.lock().unwrap().pop() {
                return v;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    vnc.write_all(b"RFB 003.008\n").await.unwrap();
    let Some(Ok(Message::Binary(got))) = ws.next().await else {
        panic!("no screen bytes")
    };
    assert_eq!(&got[..], b"RFB 003.008\n");

    let mut sent = b"RFB 003.008\n".to_vec();
    sent.extend([1, 0]);
    sent.extend([4, 1, 0, 0, 0, 0, 0, 0x61]); // a key
    sent.extend([5, 1, 0, 10, 0, 20]); // a click
    sent.extend([3, 1, 0, 0, 0, 0, 5, 0, 3, 32]); // an update request
    ws.send(Message::binary(sent)).await.unwrap();
    let mut want = b"RFB 003.008\n".to_vec();
    want.extend([1, 1]);
    want.extend([3, 1, 0, 0, 0, 0, 5, 0, 3, 32]);
    let mut got = vec![0u8; want.len()];
    tokio::time::timeout(Duration::from_secs(5), vnc.read_exact(&mut got))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(got, want);

    // An unknown message ends the stream.
    ws.send(Message::binary(vec![99])).await.unwrap();
    assert!(closes(&mut ws).await);
}

#[tokio::test]
async fn the_stream_closes_when_the_machine_is_stopped() {
    let s = Setup::running("agent-1").await;
    let opened = s.open("agent-1").await;
    let mut ws = connect(&opened.url, APP).await.unwrap();
    assert_eq!(s.manager().stop("agent-1").await, MachineState::Stopped);
    assert!(closes(&mut ws).await);
    assert_eq!(s.machines.streams.live(), 0);
}

#[tokio::test]
async fn the_stream_closes_when_the_machine_stops_by_itself() {
    let s = Setup::running("agent-1").await;
    let opened = s.open("agent-1").await;
    let mut ws = connect(&opened.url, APP).await.unwrap();
    tokio::time::sleep(Duration::from_millis(50)).await;
    // The exec ends: the machine's end of the relay goes away.
    s.fake.vnc.lock().unwrap().clear();
    assert!(closes(&mut ws).await);
}

#[tokio::test]
async fn closing_the_panel_ends_the_session() {
    let s = Setup::running("agent-1").await;
    let opened = s.open("agent-1").await;
    let mut ws = connect(&opened.url, APP).await.unwrap();
    close(&s.machines, &opened.session);
    assert!(closes(&mut ws).await);
    // An unused session ends too, and its port stops listening.
    let unused = s.open("agent-1").await;
    close(&s.machines, &unused.session);
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(connect(&unused.url, APP).await.is_err());
}

#[tokio::test]
async fn a_stopped_machine_has_no_screen() {
    let s = Setup::running("agent-1").await;
    s.manager().stop("agent-1").await;
    let refused = open(&s.manager(), s.fake.clone(), "agent-1").await;
    assert!(refused.is_err());
    assert!(open(&s.manager(), s.fake.clone(), "../x").await.is_err());
}

#[tokio::test]
async fn a_run_of_refusals_ends_the_session() {
    let s = Setup::running("agent-1").await;
    let opened = s.open("agent-1").await;
    let wrong = format!("{}?token=0000", without_token(&opened.url));
    for _ in 0..REFUSALS {
        assert!(connect(&wrong, APP).await.is_err());
    }
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(
        connect(&opened.url, APP).await.is_err(),
        "the listener closed"
    );
    assert_eq!(s.machines.streams.live(), 0);
}

/// Connects the panel and the fake machine, past the RFB handshake; the machine's end.
async fn handshaken(s: &Setup, opened: &MachineScreenSession) -> (Client, tokio::io::DuplexStream) {
    let mut ws = connect(&opened.url, APP).await.unwrap();
    let mut vnc = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            if let Some(v) = s.fake.vnc.lock().unwrap().pop() {
                return v;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    let mut hello = b"RFB 003.008\n".to_vec();
    hello.extend([1, 0]);
    ws.send(Message::binary(hello)).await.unwrap();
    let mut got = [0u8; 14];
    vnc.read_exact(&mut got).await.unwrap();
    (ws, vnc)
}

const KEY_A: [u8; 8] = [4, 1, 0, 0, 0, 0, 0, 0x61];
const CLICK: [u8; 6] = [5, 1, 0, 10, 0, 20];
const UPDATE: [u8; 10] = [3, 1, 0, 0, 0, 0, 5, 0, 3, 32];

/// Sends `input` then an update request; what reached the machine up to the request's end.
async fn reaches(ws: &mut Client, vnc: &mut tokio::io::DuplexStream, input: &[u8]) -> Vec<u8> {
    let mut sent = input.to_vec();
    sent.extend(UPDATE);
    ws.send(Message::binary(sent)).await.unwrap();
    let mut got = Vec::new();
    let mut buf = [0u8; 256];
    while !got.ends_with(&UPDATE) {
        let n = tokio::time::timeout(Duration::from_secs(5), vnc.read(&mut buf))
            .await
            .unwrap()
            .unwrap();
        got.extend(&buf[..n]);
    }
    got.truncate(got.len() - UPDATE.len());
    got
}

#[tokio::test]
async fn input_reaches_the_machine_only_while_the_person_holds_it() {
    use crate::chat::machines::control::ControlRequest;
    let s = Setup::running("agent-1").await;
    let opened = s.open("agent-1").await;
    let (mut ws, mut vnc) = handshaken(&s, &opened).await;
    let controls = &s.machines.controls;
    let mut input = KEY_A.to_vec();
    input.extend(CLICK);

    assert!(
        reaches(&mut ws, &mut vnc, &input).await.is_empty(),
        "agent holds it"
    );
    controls.request("agent-1", ControlRequest::Pause);
    assert!(
        reaches(&mut ws, &mut vnc, &input).await.is_empty(),
        "paused"
    );

    controls.request("agent-1", ControlRequest::Take);
    assert_eq!(
        reaches(&mut ws, &mut vnc, &input).await,
        input,
        "person holds it"
    );

    // Giving it back lets go of the key and the button, then drops input again.
    controls.request("agent-1", ControlRequest::GiveBack);
    tokio::time::sleep(Duration::from_millis(50)).await;
    let mut release = vec![4, 0, 0, 0, 0, 0, 0, 0x61];
    release.extend([5, 0, 0, 10, 0, 20]);
    assert_eq!(reaches(&mut ws, &mut vnc, &input).await, release);
}

#[tokio::test]
async fn a_click_while_the_agent_acts_pauses_it() {
    let s = Setup::running("agent-1").await;
    let opened = s.open("agent-1").await;
    let (mut ws, mut vnc) = handshaken(&s, &opened).await;
    let controls = &s.machines.controls;
    // Idle: a click changes nothing.
    assert!(reaches(&mut ws, &mut vnc, &CLICK).await.is_empty());
    assert_eq!(controls.control("agent-1"), policy::Control::Agent);
    // Acting (an action of it just ended): the click pauses it and still does not reach it.
    drop(controls.wait_turn("agent-1", Duration::from_secs(1)).await);
    assert!(reaches(&mut ws, &mut vnc, &CLICK).await.is_empty());
    assert_eq!(controls.control("agent-1"), policy::Control::Paused);
}

#[tokio::test]
async fn closing_the_screen_while_holding_the_machine_pauses_the_agent() {
    use crate::chat::machines::control::ControlRequest;
    let s = Setup::running("agent-1").await;
    let opened = s.open("agent-1").await;
    let (_ws, _vnc) = handshaken(&s, &opened).await;
    s.machines.controls.request("agent-1", ControlRequest::Take);
    close(&s.machines, &opened.session);
    tokio::time::timeout(Duration::from_secs(5), async {
        while s.machines.controls.control("agent-1") != policy::Control::Paused {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    // Stopping the machine gives it back to the agent.
    s.manager().stop("agent-1").await;
    assert_eq!(
        s.machines.controls.control("agent-1"),
        policy::Control::Agent
    );
}
