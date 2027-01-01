//! The proxy over loopback (R6.12): real HTTP and tunnels to a local server, with a resolver the
//! test controls, so a name can resolve anywhere; the relay's socket dialled without following a
//! link; the pool end to end through a socket the test owns, as the machine's relay would.

use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

use super::*;
use crate::chat::audit::{NetOutcome, NetRequest};

/// A world whose names resolve as the test says and whose every connection lands on one local
/// server, recording where the proxy meant to go and what it logged.
struct Fake {
    names: HashMap<&'static str, Vec<IpAddr>>,
    server: SocketAddr,
    resolved: Mutex<Vec<String>>,
    dialed: Mutex<Vec<SocketAddr>>,
    records: Mutex<Vec<NetRequest>>,
}

#[async_trait::async_trait]
impl World for Fake {
    async fn resolve(&self, host: &str, _port: u16) -> std::io::Result<Vec<IpAddr>> {
        self.resolved.lock().unwrap().push(host.to_string());
        Ok(self.names.get(host).cloned().unwrap_or_default())
    }

    async fn dial(&self, to: SocketAddr) -> std::io::Result<tokio::net::TcpStream> {
        self.dialed.lock().unwrap().push(to);
        tokio::net::TcpStream::connect(self.server).await
    }

    fn record(&self, request: NetRequest) {
        self.records.lock().unwrap().push(request);
    }

    fn pass(&self) -> Pass {
        Pass::app(Purpose::Connector)
    }
}

const PUBLIC: &str = "93.184.215.14";

fn ip(text: &str) -> IpAddr {
    text.parse().unwrap()
}

/// A local server: echoes a tunnel's bytes after `ping`, or answers a plain HTTP request with
/// `hello`; it keeps the heads it got.
async fn server() -> (SocketAddr, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let heads = Arc::new(Mutex::new(Vec::new()));
    let seen = heads.clone();
    tokio::spawn(async move {
        while let Ok((mut s, _)) = listener.accept().await {
            let seen = seen.clone();
            tokio::spawn(async move {
                let mut buf = vec![0; 4096];
                let n = s.read(&mut buf).await.unwrap_or(0);
                let got = String::from_utf8_lossy(&buf[..n]).to_string();
                seen.lock().unwrap().push(got.clone());
                let reply: &[u8] = if got.starts_with("ping") {
                    b"pong"
                } else {
                    b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\nConnection: close\r\n\r\nhello"
                };
                let _ = s.write_all(reply).await;
            });
        }
    });
    (addr, heads)
}

async fn fake(names: &[(&'static str, &[&str])]) -> (Arc<Fake>, Arc<Mutex<Vec<String>>>) {
    let (server, heads) = server().await;
    let names = names
        .iter()
        .map(|(n, ips)| (*n, ips.iter().map(|i| ip(i)).collect()))
        .collect();
    let world = Fake {
        names,
        server,
        resolved: Mutex::default(),
        dialed: Mutex::default(),
        records: Mutex::default(),
    };
    (Arc::new(world), heads)
}

fn live(mode: MachineNetwork, domains: &[&str]) -> Live {
    let policy = Policy {
        mode,
        domains: domains.iter().map(|d| d.to_string()).collect(),
        name: "Ana".into(),
    };
    Live::new(policy, Vec::new())
}

/// Sends `request` through the proxy as the machine would, then `then` if the proxy said yes;
/// gives everything the machine got back and what `serve` returned.
async fn through(
    live: &Live,
    world: &Fake,
    request: &str,
    then: &[u8],
) -> (String, Option<String>) {
    let (mut machine, proxy) = tokio::io::duplex(64 * 1024);
    let first = request.as_bytes().to_vec();
    let serving = serve(proxy, first, live, world);
    let talking = async {
        let mut got = Vec::new();
        let mut buf = vec![0; 4096];
        let n = machine.read(&mut buf).await.unwrap_or(0);
        got.extend_from_slice(&buf[..n]);
        if got.starts_with(b"HTTP/1.1 200 Connection established") && !then.is_empty() {
            machine.write_all(then).await.unwrap();
        }
        loop {
            match machine.read(&mut buf).await {
                Ok(0) | Err(_) => break,
                Ok(n) => got.extend_from_slice(&buf[..n]),
            }
        }
        // Done reading, as a browser is: it closes its side.
        let _ = machine.shutdown().await;
        String::from_utf8_lossy(&got).to_string()
    };
    let (blocked, got) = tokio::join!(serving, talking);
    (got, blocked)
}

#[tokio::test]
async fn a_listed_host_is_tunnelled_and_logged_by_host_only() {
    let (world, heads) = fake(&[("example.com", &[PUBLIC])]).await;
    let live = live(MachineNetwork::Approved, &["example.com"]);
    let (got, blocked) = through(
        &live,
        &world,
        "CONNECT example.com:443 HTTP/1.1\r\n\r\n",
        b"ping",
    )
    .await;
    assert_eq!(got, "HTTP/1.1 200 Connection established\r\n\r\npong");
    assert_eq!(blocked, None);
    assert_eq!(
        *world.dialed.lock().unwrap(),
        [SocketAddr::new(ip(PUBLIC), 443)]
    );
    assert_eq!(heads.lock().unwrap().as_slice(), ["ping"]);
    let records = world.records.lock().unwrap();
    let r = &records[0];
    assert_eq!(
        (r.agent.as_str(), r.method.as_str(), r.host.as_str(), r.port),
        ("Ana", "CONNECT", "example.com", 443)
    );
    assert_eq!(r.outcome, NetOutcome::Allowed { status: 200 });
    assert_eq!(r.bytes, 8);
}

#[tokio::test]
async fn a_domain_outside_the_list_fails_and_is_reported() {
    let (world, _) = fake(&[("example.com", &[PUBLIC])]).await;
    let live = live(MachineNetwork::Approved, &[]);
    let (got, blocked) = through(
        &live,
        &world,
        "CONNECT example.com:443 HTTP/1.1\r\n\r\n",
        b"",
    )
    .await;
    assert!(got.starts_with("HTTP/1.1 403 Forbidden"), "{got}");
    assert_eq!(blocked.as_deref(), Some("example.com"));
    assert!(
        world.resolved.lock().unwrap().is_empty(),
        "not even resolved"
    );
    assert!(world.dialed.lock().unwrap().is_empty());
    let r = world.records.lock().unwrap()[0].clone();
    assert_eq!(
        r.outcome,
        NetOutcome::Denied {
            status: 403,
            reason: "not on this agent's approved domains"
        }
    );
    // The turn asks once about it; the page lists it.
    assert!(!live.blocked("example.com"), "already waiting to be asked");
    let (_, again) = through(
        &live,
        &world,
        "CONNECT example.com:443 HTTP/1.1\r\n\r\n",
        b"",
    )
    .await;
    assert_eq!(again.as_deref(), Some("example.com"));
}

#[tokio::test]
async fn a_name_that_resolves_to_a_private_address_is_refused() {
    let (world, _) = fake(&[
        ("local.example.com", &["127.0.0.1"]),
        ("rebind.example.com", &[PUBLIC, "10.0.0.1"]),
        ("mapped.example.com", &["::ffff:192.168.1.1"]),
        ("v6.example.com", &["fe80::1"]),
    ])
    .await;
    for host in [
        "local.example.com",
        "rebind.example.com",
        "mapped.example.com",
        "v6.example.com",
    ] {
        let live = live(MachineNetwork::Open, &[]);
        let (got, _) = through(
            &live,
            &world,
            &format!("CONNECT {host}:443 HTTP/1.1\r\n\r\n"),
            b"",
        )
        .await;
        assert!(got.starts_with("HTTP/1.1 403"), "{host}: {got}");
    }
    assert!(
        world.dialed.lock().unwrap().is_empty(),
        "nothing was connected"
    );
}

#[tokio::test]
async fn this_computers_own_address_is_refused_even_when_public() {
    let (world, _) = fake(&[("me.example.com", &[PUBLIC])]).await;
    let policy = Policy {
        mode: MachineNetwork::Open,
        domains: vec![],
        name: "Ana".into(),
    };
    let live = Live::new(policy, vec![ip(PUBLIC)]);
    let (got, _) = through(
        &live,
        &world,
        "CONNECT me.example.com:443 HTTP/1.1\r\n\r\n",
        b"",
    )
    .await;
    assert!(got.starts_with("HTTP/1.1 403"), "{got}");
    assert!(world.dialed.lock().unwrap().is_empty());
}

#[tokio::test]
async fn addresses_other_ports_and_two_hosts_are_refused_without_a_lookup() {
    let (world, _) = fake(&[("example.com", &[PUBLIC])]).await;
    let live = live(MachineNetwork::Open, &[]);
    for request in [
        "CONNECT 93.184.215.14:443 HTTP/1.1\r\n\r\n",
        "CONNECT [2606:4700::1111]:443 HTTP/1.1\r\n\r\n",
        "GET http://2130706433/ HTTP/1.1\r\n\r\n",
        "CONNECT example.com:22 HTTP/1.1\r\n\r\n",
        "CONNECT example.com:80 HTTP/1.1\r\n\r\n",
        "GET http://example.com/ HTTP/1.1\r\nHost: evil.example.net\r\n\r\n",
        "GET / HTTP/1.1\r\nHost: example.com\r\n\r\n",
    ] {
        let (got, _) = through(&live, &world, request, b"").await;
        assert!(got.starts_with("HTTP/1.1 40"), "{request:?}: {got}");
    }
    assert!(world.resolved.lock().unwrap().is_empty());
    assert!(world.dialed.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_plain_request_goes_out_rewritten_and_its_path_is_never_logged() {
    let (world, heads) = fake(&[("example.com", &[PUBLIC])]).await;
    let live = live(MachineNetwork::Approved, &["example.com"]);
    let request = "GET http://example.com/private?token=abc HTTP/1.1\r\nHost: example.com\r\nCookie: s=1\r\nProxy-Connection: keep-alive\r\n\r\n";
    let (got, _) = through(&live, &world, request, b"").await;
    assert!(got.ends_with("hello"), "{got}");
    let head = heads.lock().unwrap()[0].clone();
    assert!(head.starts_with("GET /private?token=abc HTTP/1.1\r\nHost: example.com\r\n"));
    assert!(head.contains("Connection: close") && !head.contains("Proxy-Connection"));
    let r = world.records.lock().unwrap()[0].clone();
    assert_eq!(r.outcome, NetOutcome::Allowed { status: 200 });
    let logged = format!("{r:?}");
    for secret in ["private", "token", "abc", "Cookie", "s=1"] {
        assert!(!logged.contains(secret), "{secret} in {logged}");
    }
}

#[tokio::test]
async fn open_internet_reaches_any_public_host_and_none_reaches_nothing() {
    let (world, _) = fake(&[("anything.example.org", &[PUBLIC])]).await;
    let open = live(MachineNetwork::Open, &[]);
    let (got, _) = through(
        &open,
        &world,
        "CONNECT anything.example.org:443 HTTP/1.1\r\n\r\n",
        b"ping",
    )
    .await;
    assert!(got.ends_with("pong"), "{got}");
    let none = live(MachineNetwork::None, &["anything.example.org"]);
    let (got, blocked) = through(
        &none,
        &world,
        "CONNECT anything.example.org:443 HTTP/1.1\r\n\r\n",
        b"",
    )
    .await;
    assert!(got.starts_with("HTTP/1.1 403"));
    assert_eq!(blocked, None, "no list to ask about");
}

#[tokio::test]
async fn a_head_that_never_ends_is_refused() {
    let (world, _) = fake(&[]).await;
    let live = live(MachineNetwork::Open, &[]);
    let huge = format!(
        "GET http://example.com/ HTTP/1.1\r\nX: {}",
        "a".repeat(egress_limit() + 10)
    );
    let (got, _) = through(&live, &world, &huge, b"").await;
    assert!(got.starts_with("HTTP/1.1 400"), "{got}");
    assert_eq!(world.records.lock().unwrap()[0].host, "");
}

fn egress_limit() -> usize {
    cortex_machines::egress::HEAD_LIMIT
}

#[test]
fn allowances_refusals_and_what_waits_to_be_asked() {
    let net = Net::default();
    let live = Arc::new(live(MachineNetwork::Approved, &[]));
    net.map().insert("a1".into(), live.clone());
    for host in [
        "a.example.com",
        "b.example.com",
        "c.example.com",
        "d.example.com",
        "a.example.com",
    ] {
        live.blocked(host);
    }
    assert_eq!(
        net.seen("a1").blocked[0],
        "a.example.com",
        "newest first, once each"
    );
    assert_eq!(net.seen("a1").blocked.len(), 4);
    assert_eq!(net.take_pending("a1").len(), ASK_AT_ONCE);
    assert!(net.take_pending("a1").is_empty(), "taken once");
    // Refused: blocked again without asking again.
    net.refuse("a1", "a.example.com");
    assert!(!live.blocked("a.example.com"));
    // Allowed for this run.
    assert!(net.allow_once("a1", "b.example.com"));
    assert_eq!(
        live.decide("b.example.com"),
        (MachineNetwork::Approved, true)
    );
    assert_eq!(net.seen("a1").once, ["b.example.com"]);
    // A wildcard put on the list clears what it covers from the blocked list.
    net.forget_blocked("a1", "*.example.com");
    assert!(net.seen("a1").blocked.is_empty());
    // No proxy, nothing to allow.
    assert!(!net.allow_once("nobody", "x.example.com"));
    net.close("a1");
    assert!(net.get("a1").is_none());
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn the_relay_socket_is_not_reached_through_a_link() {
    let dir = tempfile::tempdir().unwrap();
    let other = dir.path().join("someone-elses.sock");
    let _listener = tokio::net::UnixListener::bind(&other).unwrap();
    std::os::unix::fs::symlink(&other, dir.path().join("pool.sock")).unwrap();
    assert!(dial(dir.path()).await.is_err(), "a link is not followed");
    std::fs::remove_file(dir.path().join("pool.sock")).unwrap();
    std::fs::write(dir.path().join("pool.sock"), b"").unwrap();
    assert!(dial(dir.path()).await.is_err(), "a file is not a socket");
    std::fs::remove_file(dir.path().join("pool.sock")).unwrap();
    let _relay = tokio::net::UnixListener::bind(dir.path().join("pool.sock")).unwrap();
    assert!(dial(dir.path()).await.is_ok());
    // A link in place of the folder itself is not followed either.
    let link = dir.path().join("linked");
    std::os::unix::fs::symlink(dir.path(), &link).unwrap();
    assert!(dial(&link).await.is_err());
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn the_pool_serves_what_the_relay_hands_it() {
    let dir = tempfile::tempdir().unwrap();
    // The test is the machine's relay: it owns the socket, and the app dials in.
    let relay = tokio::net::UnixListener::bind(dir.path().join("pool.sock")).unwrap();
    let (world, _) = fake(&[("example.com", &[PUBLIC])]).await;
    let net = Net::default();
    let policy = Policy {
        mode: MachineNetwork::Approved,
        domains: vec!["example.com".into()],
        name: "Ana".into(),
    };
    net.ensure("a1", policy, dir.path().to_path_buf(), world.clone());
    let (mut conn, _) = relay.accept().await.unwrap();
    conn.write_all(b"CONNECT example.com:443 HTTP/1.1\r\n\r\n")
        .await
        .unwrap();
    let mut buf = vec![0; 256];
    let n = conn.read(&mut buf).await.unwrap();
    assert!(buf[..n].starts_with(b"HTTP/1.1 200"));
    conn.write_all(b"ping").await.unwrap();
    let n = conn.read(&mut buf).await.unwrap();
    assert_eq!(&buf[..n], b"pong");
    // A domain the list does not hold, on another waiting connection, reaches the window.
    let mut events = net.events.subscribe();
    let (mut other, _) = relay.accept().await.unwrap();
    other
        .write_all(b"CONNECT other.example.com:443 HTTP/1.1\r\n\r\n")
        .await
        .unwrap();
    let n = other.read(&mut buf).await.unwrap();
    assert!(buf[..n].starts_with(b"HTTP/1.1 403"));
    let event = events.recv().await.unwrap();
    assert_eq!(
        (event.agent.as_str(), event.host.as_str()),
        ("a1", "other.example.com")
    );
    net.close("a1");
}

/// Privado: the real world refuses to resolve a name outside this computer, so a machine reaches
/// nothing there either; this computer stays reachable.
#[tokio::test]
async fn privado_keeps_an_agent_machine_on_this_computer() {
    let dir = crate::chat::egress::private_folder(false);
    let world = Real {
        config_dir: dir.path().to_path_buf(),
    };
    let e = world.resolve("example.org", 443).await.unwrap_err();
    assert_eq!(e.kind(), std::io::ErrorKind::PermissionDenied);
    assert!(
        e.to_string().starts_with("[privado-blocked:connector]"),
        "{e}"
    );
    assert!(world.resolve("localhost", 80).await.is_ok());
}

/// A world where looking up a name never ends, and what it logged.
#[derive(Default)]
struct Slow(Mutex<Vec<NetRequest>>);

#[async_trait::async_trait]
impl World for Slow {
    async fn resolve(&self, _host: &str, _port: u16) -> std::io::Result<Vec<IpAddr>> {
        std::future::pending().await
    }
    async fn dial(&self, _to: SocketAddr) -> std::io::Result<tokio::net::TcpStream> {
        panic!("the proxy was closed")
    }
    fn record(&self, request: NetRequest) {
        self.0.lock().unwrap().push(request);
    }

    fn pass(&self) -> Pass {
        Pass::app(Purpose::Connector)
    }
}

/// A request that was let in and is not connected yet goes no further once the proxy closes.
#[tokio::test(start_paused = true)]
async fn closing_the_proxy_ends_a_request_that_is_being_connected() {
    let live = live(MachineNetwork::Approved, &["example.org"]);
    let (_machine, proxy) = tokio::io::duplex(1024);
    let first = b"CONNECT example.org:443 HTTP/1.1\r\nHost: example.org:443\r\n\r\n".to_vec();
    let world = Slow::default();
    let serving = serve(proxy, first, &live, &world);
    tokio::pin!(serving);
    assert!(futures::poll!(&mut serving).is_pending());
    live.stop.send(true).unwrap();
    let ended = tokio::time::timeout(Duration::from_millis(1), serving).await;
    assert_eq!(ended, Ok(None));
    let logged = world.0.lock().unwrap();
    assert_eq!(logged.len(), 1, "a request that was let in is in the log");
    assert_eq!(logged[0].host, "example.org");
    assert!(matches!(logged[0].outcome, NetOutcome::Failed { .. }));
}

/// A tunnel stays open for the machine's next requests: with Private on they go no further.
#[tokio::test]
async fn an_open_tunnel_carries_nothing_more_once_private_is_on() {
    let dir = tempfile::tempdir().unwrap();
    let _here = crate::chat::egress::in_folder(dir.path());
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let (mut world, _) = fake(&[("example.com", &[PUBLIC])]).await;
    Arc::get_mut(&mut world).unwrap().server = listener.local_addr().unwrap();
    let live = live(MachineNetwork::Approved, &["example.com"]);
    let (mut machine, proxy) = tokio::io::duplex(64 * 1024);
    let first = b"CONNECT example.com:443 HTTP/1.1\r\n\r\n".to_vec();
    let talking = async {
        let (mut server, _) = listener.accept().await.unwrap();
        let mut buf = [0; 256];
        let _ = machine.read(&mut buf).await.unwrap();
        machine.write_all(b"one").await.unwrap();
        assert_eq!(server.read(&mut buf).await.unwrap(), 3);
        crate::chat::egress::set_private(dir.path(), true);
        machine.write_all(b"two").await.unwrap();
        assert_eq!(
            server.read(&mut buf).await.unwrap(),
            0,
            "nothing, and the end"
        );
        drop((server, machine));
    };
    tokio::join!(serve(proxy, first, &live, &*world), talking);
}
