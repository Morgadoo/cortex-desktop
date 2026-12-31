use std::os::fd::{AsRawFd as _, OwnedFd};

use rustix::fs::{Mode, OFlags};
use rustls::pki_types::pem::PemObject as _;
use rustls::pki_types::{CertificateDer, ServerName};
use rustls::{ClientConfig, RootCertStore};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::time::Instant;
use tokio_rustls::client::TlsStream;
use tokio_rustls::TlsConnector;

use super::super::stand_in::StandIn;
use super::*;

const NPM: &str = "registry.npmjs.org";
const GOOD: &[u8] = b"what was published";
const FILE: &str = "/left/-/left-1.0.0.tgz";
const MALICIOUS: &str = "/left/-/left-1.1.0.tgz";
const SOON: Duration = Duration::from_millis(300);

/// The store and what it was asked for.
struct World {
    base: TempDir,
    registry: StandIn,
    store: Arc<Store>,
    authority: Authority,
}

/// What is mounted in the isolation of one command: it stays when the names are gone.
struct Command {
    way: Way,
    socket: OwnedFd,
    trusted: RootCertStore,
}

impl World {
    fn new() -> Self {
        let (base, registry) = (tempfile::tempdir().unwrap(), StandIn::default());
        registry.npm("left", &[("1.0.0", GOOD), ("1.1.0", b"bad")]);
        std::fs::write(base.path().join("relay"), "the helper").unwrap();
        Self {
            store: registry.store(base.path(), "nleft\tM|MAL-2026-1|=1.1.0\n"),
            authority: Authority::new(chrono::Utc::now()).unwrap(),
            base,
            registry,
        }
    }

    fn command(&self) -> Command {
        let (base, store) = (self.base.path(), self.store.clone());
        let way = Way::open(store, &self.authority, &base.join("relay"), base).unwrap();
        let at = |file: &str| way.folder().join(file);
        let pem = CertificateDer::from_pem_file(at("ca.pem")).unwrap();
        let mut trusted = RootCertStore::empty();
        trusted.add(pem).unwrap();
        let socket = rustix::fs::open(at(SOCKET), OFlags::PATH, Mode::empty()).unwrap();
        Command {
            way,
            socket,
            trusted,
        }
    }
}

impl Command {
    async fn dial(&self) -> UnixStream {
        let path = format!("/proc/self/fd/{}", self.socket.as_raw_fd());
        UnixStream::connect(path).await.unwrap()
    }

    /// Says `CONNECT` and gives the first line of the answer.
    async fn connect(&self, target: &str) -> (UnixStream, String) {
        let mut tool = self.dial().await;
        let said = format!("CONNECT {target} HTTP/1.1\r\nHost: {target}\r\n\r\n");
        let _ = tool.write_all(said.as_bytes()).await;
        let head = head(&mut tool).await;
        (tool, head)
    }

    async fn tls(&self, name: Option<&str>) -> io::Result<TlsStream<UnixStream>> {
        let (tool, head) = self.connect(&format!("{NPM}:443")).await;
        assert!(head.contains(" 200 "), "{head}");
        let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
        let mut client = ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_root_certificates(self.trusted.clone())
            .with_no_client_auth();
        client.enable_sni = name.is_some();
        let name = ServerName::try_from(name.unwrap_or(NPM).to_owned()).unwrap();
        TlsConnector::from(Arc::new(client))
            .connect(name, tool)
            .await
    }

    /// Sends `requests` on one connection, at once, and gives all that comes until it closes.
    async fn say(&self, requests: &str) -> String {
        let mut tool = self.tls(Some(NPM)).await.unwrap();
        tool.write_all(requests.as_bytes()).await.unwrap();
        rest(&mut tool).await
    }
}

/// Up to the empty line; what there is when it closes before.
async fn head(tool: &mut (impl AsyncRead + Unpin)) -> String {
    let mut head = Vec::new();
    while egress::head_end(&head).is_none() {
        match tool.read_u8().await {
            Ok(byte) => head.push(byte),
            Err(_) => break,
        }
    }
    String::from_utf8(head).unwrap()
}

async fn rest(tool: &mut (impl AsyncRead + Unpin)) -> String {
    let mut all = Vec::new();
    let _ = tool.read_to_end(&mut all).await;
    String::from_utf8_lossy(&all).into_owned()
}

fn get(path: &str) -> String {
    format!("GET {path} HTTP/1.1\r\nHost: {NPM}\r\n\r\n")
}

fn last(path: &str) -> String {
    get(path).replace("\r\n\r\n", "\r\nConnection: close\r\n\r\n")
}

/// The status of each answer.
fn statuses(answers: &str) -> Vec<&str> {
    let answers = answers.split("HTTP/1.1 ").skip(1);
    answers.map(|answer| &answer[..3]).collect()
}

#[tokio::test]
async fn a_tool_gets_a_checked_file_and_the_names_are_gone_by_then() {
    use std::os::unix::fs::MetadataExt as _;
    let world = World::new();
    let command = world.command();
    let folder = command.way.folder().to_path_buf();
    let mode = |file: &str| folder.join(file).metadata().unwrap().mode() & 0o777;
    let modes = [mode(""), mode(SOCKET), mode(RELAY)];
    assert_eq!(modes, [0o700, 0o600, 0o555]);
    assert!(!command.way.reached());
    let said = command.say(&last(FILE)).await;
    assert!(said.ends_with("what was published"), "{said}");
    assert!(said.contains("content-length: 18\r\n"), "{said}");
    assert!(command.way.reached() && !folder.exists());
    // The tools' next connections find it all the same.
    assert_eq!(statuses(&command.say(&last("/left")).await), ["200"]);
}

#[tokio::test]
async fn only_the_registries_are_connected_to() {
    let world = World::new();
    let command = world.command();
    for host in [
        "example.com:443",
        "registry.npmjs.org:80",
        "registry.npmjs.org:22",
    ]
    .into_iter()
    .chain([
        "127.0.0.1:443",
        "[::1]:443",
        "npmjs.org:443",
        "a.pypi.org:443",
    ]) {
        let (mut tool, head) = command.connect(host).await;
        assert!(head.starts_with("HTTP/1.1 403 "), "{host}: {head}");
        assert!(rest(&mut tool).await.contains("only the registries of npm"));
    }
    // It is no proxy for plain requests, and nothing may follow before its answer.
    for said in [
        "GET http://registry.npmjs.org/left HTTP/1.1\r\nHost: registry.npmjs.org\r\n\r\n",
        "GET /left HTTP/1.1\r\nHost: registry.npmjs.org\r\n\r\n",
        "CONNECT registry.npmjs.org:443 HTTP/1.1\r\n\r\nGET /left HTTP/1.1\r\n\r\n",
    ] {
        let mut tool = command.dial().await;
        tool.write_all(said.as_bytes()).await.unwrap();
        assert!(rest(&mut tool).await.starts_with("HTTP/1.1 403 "), "{said}");
    }
    assert_eq!(world.registry.asked(), [""; 0]);
}

#[tokio::test]
async fn each_request_of_a_connection_is_judged_by_itself() {
    let world = World::new();
    // One after the other, as a tool that waits for each answer.
    let command = world.command();
    let mut tool = command.tls(Some(NPM)).await.unwrap();
    for (path, status) in [(FILE, "200"), (MALICIOUS, "403"), (FILE, "200")] {
        tool.write_all(get(path).as_bytes()).await.unwrap();
        let head = head(&mut tool).await;
        assert!(head.starts_with(&format!("HTTP/1.1 {status}")), "{head}");
        let size = head.split("content-length: ").nth(1).unwrap();
        let mut body = vec![0; size.split('\r').next().unwrap().parse().unwrap()];
        tool.read_exact(&mut body).await.unwrap();
        assert_eq!(body == GOOD, status == "200");
    }
    drop(tool);
    let told = command.way.said(false).join("\n");
    assert!(told.contains("\"left 1.1.0\""), "{told}");
    // It is told of what this command asked for, and no other's.
    assert_eq!(world.command().way.said(true), [""; 0]);
    world.registry.asked();

    // All sent at once, with each kind of refusal between two good ones.
    let other_host = get(FILE).replace(NPM, "example.com");
    let whole = get(&format!("https://example.com{FILE}"));
    for refused in [
        get(MALICIOUS),
        get("/left?a=secret"),
        get(FILE).replace("GET", "HEAD"),
        get(FILE).replace("GET", "DELETE"),
        other_host,
        whole,
    ] {
        let said = command
            .say(&[get(FILE), refused.clone(), last(FILE)].concat())
            .await;
        assert_eq!(statuses(&said), ["200", "403", "200"], "{refused}: {said}");
        // The file is kept, so these are the two good ones.
        assert_eq!(world.registry.asked(), ["/left", "/left"], "{refused}");
    }
}

#[tokio::test]
async fn a_name_other_than_the_one_connected_to_is_refused() {
    let world = World::new();
    let command = world.command();
    // Another registry, which the certificate is for too, or no name at all.
    for name in [Some("pypi.org"), None] {
        if let Ok(mut tool) = command.tls(name).await {
            let _ = tool.write_all(last(FILE).as_bytes()).await;
            assert_eq!(rest(&mut tool).await, "", "{name:?}");
        }
    }
    let host = |line: &str| last(FILE).replace(&format!("Host: {NPM}\r\n"), line);
    let twice = format!("Host: {NPM}\r\nHost: {NPM}\r\n");
    let two = format!("Host: {NPM}\r\nHost: example.com\r\n");
    for line in ["Host: pypi.org\r\n", "Host: \r\n", "", &twice, &two] {
        assert_eq!(
            statuses(&command.say(&host(line)).await),
            ["403"],
            "{line:?}"
        );
    }
    assert_eq!(world.registry.asked(), [""; 0]);
    let with_port = host(&format!("Host: {NPM}:443\r\n"));
    assert_eq!(statuses(&command.say(&with_port).await), ["200"]);
}

#[tokio::test]
async fn a_request_with_a_body_is_refused_and_nothing_in_it_is_a_request() {
    let world = World::new();
    let command = world.command();
    let inner = get(FILE);
    let size = inner.len();
    let chunked = format!("{size:x}\r\n{inner}\r\n0\r\n\r\n");
    let with = |lines: &str, body: &str| {
        let head = get(FILE).replace("\r\n\r\n", &format!("\r\n{lines}\r\n\r\n"));
        head + body
    };
    for said in [
        with(&format!("Content-Length: {size}"), &inner),
        with("Transfer-Encoding: chunked", &chunked),
        with(
            &format!("Content-Length: {size}\r\nTransfer-Encoding: chunked"),
            &chunked,
        ),
        with("Transfer-Encoding: chunked\r\nContent-Length: 0", &chunked),
        with(
            "Content-Length: 0\r\nTransfer-Encoding: chunked",
            "0\r\n\r\n",
        ),
        with(
            &format!("Content-Length: 0\r\nContent-Length: {size}"),
            &inner,
        ),
        with("Transfer-Encoding: gzip", &inner),
    ] {
        // The connection ends with it: what follows on it could be read in two ways.
        let answers = command.say(&(said.clone() + &last(FILE))).await;
        let statuses = statuses(&answers);
        assert!(
            matches!(statuses[..], ["403"] | ["400"]),
            "{said}: {answers}"
        );
        assert_eq!(world.registry.asked(), [""; 0], "{said}");
    }
}

#[tokio::test(start_paused = true)]
async fn a_tool_that_says_nothing_or_too_slowly_is_dropped() {
    let world = World::new();
    let command = world.command();
    let second = Duration::from_secs(1);
    // Nothing at all; nothing after `CONNECT`; nothing after the TLS.
    let since = Instant::now();
    assert_eq!(rest(&mut command.dial().await).await, "");
    assert!(since.elapsed() <= OPENING + second, "{:?}", since.elapsed());
    let since = Instant::now();
    let (mut tool, _) = command.connect("registry.npmjs.org:443").await;
    rest(&mut tool).await;
    assert!(since.elapsed() <= OPENING + second, "{:?}", since.elapsed());
    let mut tool = command.tls(Some(NPM)).await.unwrap();
    let since = Instant::now();
    rest(&mut tool).await;
    assert!(since.elapsed() <= NEXT + second, "{:?}", since.elapsed());
    // A letter at a time, never done.
    for tls in [false, true] {
        let mut tool: Box<dyn Both> = match tls {
            true => Box::new(command.tls(Some(NPM)).await.unwrap()),
            false => Box::new(command.dial().await),
        };
        let since = Instant::now();
        while since.elapsed() < LIFE {
            if tool.write_all(b"G").await.is_err() || tool.flush().await.is_err() {
                break;
            }
            sleep(second).await;
        }
        assert!(
            since.elapsed() <= NEXT + second * 3,
            "{:?}",
            since.elapsed()
        );
    }
}

trait Both: AsyncRead + AsyncWrite + Unpin {}
impl<T: AsyncRead + AsyncWrite + Unpin> Both for T {}

#[tokio::test]
async fn endless_headers_are_read_no_further_than_the_limit() {
    let world = World::new();
    let command = world.command();
    let line = format!("X-A: {}\r\n", "a".repeat(1000));
    for tls in [false, true] {
        let (mut tool, start): (Box<dyn Both>, _) = match tls {
            true => (Box::new(command.tls(Some(NPM)).await.unwrap()), "GET /left"),
            false => (Box::new(command.dial().await), "CONNECT a:443"),
        };
        let start = format!("{start} HTTP/1.1\r\n");
        tool.write_all(start.as_bytes()).await.unwrap();
        let mut lines = 0;
        // What the kernel holds between the two comes on top of the limit.
        while lines < 5000 && tool.write_all(line.as_bytes()).await.is_ok() {
            lines += 1;
        }
        assert!(lines < 2000, "{lines}");
    }
    let short = (0..LINES + 1)
        .map(|n| format!("X-{n}: a\r\n"))
        .collect::<String>();
    let many = get("/left").replace("\r\n\r\n", &format!("\r\n{short}\r\n"));
    let said = command.say(&many).await;
    assert!(!said.contains(" 200 "), "{said}");
    assert_eq!(world.registry.asked(), [""; 0]);
}

#[tokio::test]
async fn a_command_has_so_many_connections_at_once_and_the_next_waits() {
    let world = World::new();
    let command = world.command();
    let mut open = Vec::new();
    for _ in 0..CONNECTIONS {
        open.push(command.tls(Some(NPM)).await.unwrap());
    }
    let next = command.connect("registry.npmjs.org:443");
    tokio::pin!(next);
    assert!(timeout(SOON, &mut next).await.is_err());
    open.pop();
    let (_, head) = timeout(SOON * 20, next).await.unwrap();
    assert!(head.contains(" 200 "), "{head}");
}

#[tokio::test]
async fn a_command_that_holds_all_it_can_holds_up_no_other() {
    let world = World::new();
    let (bad, good) = (world.command(), world.command());
    let mut open: Vec<Box<dyn Both>> = Vec::new();
    for n in 0..2 * CONNECTIONS {
        // Silent ones, and some that opened and take nothing of what they asked for.
        open.push(match n < 8 {
            true => {
                let mut tool = bad.tls(Some(NPM)).await.unwrap();
                tool.write_all(get("/left").repeat(8).as_bytes())
                    .await
                    .unwrap();
                Box::new(tool)
            }
            false => Box::new(bad.dial().await),
        });
    }
    let said = timeout(SOON * 10, good.say(&last(FILE))).await.unwrap();
    assert_eq!(statuses(&said), ["200"]);
    // And the first command has none left.
    let next = timeout(SOON, bad.connect("registry.npmjs.org:443")).await;
    assert!(next.is_err());
}

#[tokio::test]
async fn nothing_listens_once_the_way_is_dropped() {
    let world = World::new();
    for used in [false, true] {
        let command = world.command();
        let folder = command.way.folder().to_path_buf();
        let mut open = None;
        if used {
            open = Some(command.tls(Some(NPM)).await.unwrap());
        }
        let (way, socket) = (command.way, command.socket);
        drop(way);
        sleep(SOON).await;
        let path = format!("/proc/self/fd/{}", socket.as_raw_fd());
        assert!(UnixStream::connect(path).await.is_err());
        assert!(!folder.exists());
        // An open connection ended too.
        if let Some(mut tool) = open {
            let _ = tool.write_all(last(FILE).as_bytes()).await;
            assert_eq!(rest(&mut tool).await, "");
        }
    }
    assert_eq!(world.registry.asked(), [""; 0]);
}
