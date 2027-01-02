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
    _base: TempDir,
    registry: StandIn,
    shop: Arc<Shop>,
}

/// What is mounted in the isolation of one command: it stays when the names are gone.
struct Command {
    way: Way,
    words: Words,
    socket: OwnedFd,
    trusted: RootCertStore,
}

impl World {
    fn new() -> Self {
        let (base, registry) = (tempfile::tempdir().unwrap(), StandIn::default());
        registry.npm("left", &[("1.0.0", GOOD), ("1.1.0", b"bad")]);
        std::fs::write(base.path().join("relay"), "the helper").unwrap();
        let shop = registry.shop(base.path(), base.path().join("relay"));
        Self {
            _base: base,
            registry,
            shop,
        }
    }

    fn command(&self) -> Command {
        let (way, words) = self.shop.way(Path::new("/w"), "w".into());
        let way = way.unwrap();
        let at = |file: &str| way.folder().join(file);
        let pem = CertificateDer::from_pem_file(at("ca.pem")).unwrap();
        let mut trusted = RootCertStore::empty();
        trusted.add(pem).unwrap();
        let socket = rustix::fs::open(at(SOCKET), OFlags::PATH, Mode::empty()).unwrap();
        Command {
            way,
            words,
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

    async fn connect(&self, target: &str) -> (UnixStream, String) {
        connect(self.dial().await, target).await
    }

    async fn tls(&self, name: Option<&str>) -> io::Result<TlsStream<UnixStream>> {
        tls(self.dial().await, self.trusted.clone(), name).await
    }

    /// Sends `requests` on one connection, at once, and gives all that comes until it closes.
    async fn say(&self, requests: &str) -> String {
        let mut tool = self.tls(Some(NPM)).await.unwrap();
        tool.write_all(requests.as_bytes()).await.unwrap();
        rest(&mut tool).await
    }
}

/// Says `CONNECT` and gives the head of the answer.
async fn connect(mut tool: UnixStream, target: &str) -> (UnixStream, String) {
    let said = format!("CONNECT {target} HTTP/1.1\r\nHost: {target}\r\n\r\n");
    let _ = tool.write_all(said.as_bytes()).await;
    let head = head(&mut tool).await;
    (tool, head)
}

async fn tls(
    tool: UnixStream,
    trusted: RootCertStore,
    name: Option<&str>,
) -> io::Result<TlsStream<UnixStream>> {
    let (tool, head) = connect(tool, &format!("{NPM}:443")).await;
    assert!(head.contains(" 200 "), "{head}");
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let mut client = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_root_certificates(trusted)
        .with_no_client_auth();
    client.enable_sni = name.is_some();
    let name = ServerName::try_from(name.unwrap_or(NPM).to_owned()).unwrap();
    let client = TlsConnector::from(Arc::new(client));
    client.connect(name, tool).await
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
    assert_eq!(command.words.told(Some(String::new())).await, [UNREACHED]);
    let said = command.say(&last(FILE)).await;
    assert!(said.ends_with("what was published"), "{said}");
    assert!(said.contains("content-length: 18\r\n"), "{said}");
    assert!(command.words.told(Some(String::new())).await.is_empty() && !folder.exists());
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
        "me:secret@example.com:443",
    ]) {
        let (mut tool, head) = command.connect(host).await;
        assert!(head.starts_with("HTTP/1.1 403 "), "{host}: {head}");
        assert!(rest(&mut tool).await.contains("only the registries of npm"));
    }
    let told = command.words.told(None).await.join("\n");
    assert!(told.contains("asked for \"example.com\""), "{told}");
    assert!(!told.contains("secret"), "{told}");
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
    let told = command.words.told(None).await.join("\n");
    assert!(told.contains("\"left 1.1.0\""), "{told}");
    // It is told of what this command asked for, and no other's.
    let other = world.command();
    other.say(&last(FILE)).await;
    assert_eq!(other.words.told(Some(String::new())).await, [""; 0]);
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
        // What the two good ones need is stored.
        assert_eq!(world.registry.asked(), [""; 0], "{refused}");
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

/// How far a tool comes before it says nothing more, or a letter at a time.
#[derive(Clone, Copy, Debug)]
enum Opened {
    Nothing,
    Connect,
    Tls,
}

/// How long the store stays with such a tool. It is asked here and not at the tool's end: a program
/// that another test starts holds a copy of the connection for a moment, in which it seems open.
async fn stays(world: &World, opened: Opened, letters: bool) -> Duration {
    let (tool, store) = UnixStream::pair().unwrap();
    let shop = &world.shop;
    let acceptor = TlsAcceptor::from(shop.authority.server());
    let visit = Arc::new(Visit::new(&shop.config_dir, "w".into(), Path::new("/w")));
    let counter = (shop.store.clone(), acceptor, visit);
    let served = tokio::spawn(async move {
        connection(store, counter).await;
        Instant::now()
    });
    let mut tool: Box<dyn Both> = match opened {
        Opened::Nothing => Box::new(tool),
        Opened::Connect => Box::new(connect(tool, &format!("{NPM}:443")).await.0),
        Opened::Tls => {
            let trusted = world.command().trusted;
            Box::new(tls(tool, trusted, Some(NPM)).await.unwrap())
        }
    };
    let since = Instant::now();
    while letters && !served.is_finished() && since.elapsed() < LIFE {
        let _ = tool.write_all(b"G").await;
        let _ = tool.flush().await;
        sleep(Duration::from_secs(1)).await;
    }
    served.await.unwrap() - since
}

#[tokio::test(start_paused = true)]
async fn a_tool_that_says_nothing_or_too_slowly_is_dropped() {
    let world = World::new();
    for (opened, letters, limit) in [
        (Opened::Nothing, false, OPENING),
        (Opened::Nothing, true, OPENING),
        (Opened::Connect, false, OPENING),
        (Opened::Tls, false, NEXT),
        (Opened::Tls, true, NEXT),
    ] {
        let stayed = stays(&world, opened, letters).await;
        let second = Duration::from_secs(1);
        assert!(
            stayed + second >= limit && stayed <= limit + second,
            "{opened:?}, {letters}: {stayed:?}"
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

#[tokio::test]
async fn what_a_killed_app_left_goes_and_what_is_in_use_stays() {
    let world = World::new();
    let runtime = &world.shop.runtime;
    let left = runtime.join("cortex-packages-left");
    std::fs::create_dir(&left).unwrap();
    drop(StdListener::bind(left.join(SOCKET)).unwrap());
    // Neither a file by such a name nor a link to another folder is followed.
    let other = runtime.join("other");
    std::fs::create_dir(&other).unwrap();
    std::fs::write(other.join("kept"), "").unwrap();
    std::os::unix::fs::symlink(&other, runtime.join("cortex-packages-link")).unwrap();
    let waiting = world.command();
    assert!(!left.exists() && other.join("kept").exists());
    // The other has not come to its socket yet.
    let next = world.command();
    assert!(waiting.way.folder().exists());
    for command in [waiting, next] {
        assert_eq!(statuses(&command.say(&last(FILE)).await), ["200"]);
    }
}

/// The label of who listens there, as a client sees it. AppArmor gives one too, of another form.
fn label_of(path: &Path) -> Option<String> {
    let tool = std::os::unix::net::UnixStream::connect(path).unwrap();
    let (mut label, mut size) = ([0_u8; 256], 256);
    // SAFETY: the kernel writes at most `size` bytes in `label`, and how many in `size`.
    let got = unsafe {
        let (level, name) = (libc::SOL_SOCKET, libc::SO_PEERSEC);
        let to = label.as_mut_ptr().cast();
        libc::getsockopt(tool.as_raw_fd(), level, name, to, &mut size)
    };
    let label = String::from_utf8_lossy(&label[..size as usize]).into_owned();
    (got == 0).then(|| label.trim_end_matches('\0').to_owned())
}

/// A container confined by SELinux may only connect to a socket with this label. From a toolbox
/// any does, so what is looked at is the label.
#[tokio::test]
async fn the_socket_itself_has_the_label_of_containers_and_no_other_socket_gets_it() {
    let world = World::new();
    let command = world.command();
    let plain = world.shop.runtime.join("plain");
    let _plain = StdListener::bind(&plain).unwrap();
    // Told by the other socket, so that a missing label on the store's own never skips this.
    let plain = label_of(&plain).unwrap_or_default();
    if plain.split(':').count() < 4 {
        cortex_machines::testing::skipped(&format!("no SELinux ({plain})"));
        return;
    }
    let label = label_of(&command.way.folder().join(SOCKET)).unwrap();
    assert!(label.starts_with(LABEL), "{label}");
    assert!(!plain.contains(":container_t:"), "{plain}");
}

/// Between making a folder and holding it, another way must not take it for one that was left.
#[tokio::test]
async fn a_way_waits_while_another_is_made() {
    let world = World::new();
    let other = File::open(&world.shop.runtime).unwrap();
    other.lock().unwrap();
    let shop = world.shop.clone();
    let made =
        tokio::task::spawn_blocking(move || shop.way(Path::new("/w"), "w".into()).0.is_some());
    tokio::pin!(made);
    assert!(timeout(SOON, &mut made).await.is_err());
    drop(other);
    assert!(timeout(SOON * 20, made).await.unwrap().unwrap());
}

/// Made at the same moment, none takes the folder of another for one that was left.
#[tokio::test(flavor = "multi_thread")]
async fn many_ways_can_be_made_at_once() {
    let world = World::new();
    let make = |_| {
        let shop = world.shop.clone();
        tokio::spawn(async move { shop.way(Path::new("/w"), "w".into()).0 })
    };
    let made: Vec<_> = (0..60).map(make).collect();
    let mut ways = Vec::new();
    for way in made {
        ways.push(way.await.unwrap().unwrap());
    }
    assert!(ways.iter().all(|way| way.folder().join(SOCKET).exists()));
}

#[test]
fn a_folder_from_which_no_program_runs_is_told_apart() {
    let runs = |path: &str| runs_programs(&File::open(path).unwrap()).unwrap();
    assert!(!runs("/proc"));
    assert!(runs(env!("CARGO_MANIFEST_DIR")));
}

/// Podman would read a part of its name as another mount, or as an option.
#[tokio::test]
async fn no_way_is_made_in_a_folder_that_podman_would_read_otherwise() {
    let world = World::new();
    for (name, opens) in [("plain", true), ("a:b", false), ("a,b", false)] {
        let runtime = world._base.path().join(name);
        std::fs::create_dir(&runtime).unwrap();
        let shop = world.registry.shop(&runtime, world.shop.relay.clone());
        assert_eq!(
            shop.way(Path::new("/w"), "w".into()).0.is_some(),
            opens,
            "{name}"
        );
        let left = std::fs::read_dir(&shop.runtime).unwrap().flatten();
        let left = left.filter(|e| e.file_name().to_string_lossy().starts_with(FOLDER));
        assert!(opens || left.count() == 0, "{name}");
    }
}

/// What a tool waited for is left when its command ends.
#[tokio::test]
async fn a_closed_way_ends_what_it_fetches() {
    use super::super::stand_in::web_tests::{Step, Web};
    let (base, web) = (tempfile::tempdir().unwrap(), Web::new().await);
    std::fs::write(base.path().join("relay"), "the helper").unwrap();
    let head = "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\r\n";
    let more = Step::Forever(b" ".to_vec(), Duration::from_millis(5));
    web.put(
        "registry.npmjs.org/left",
        vec![Step::Send(head.into()), more],
    );
    let world = World {
        shop: web.shop(base.path(), base.path().join("relay")),
        registry: StandIn::default(),
        _base: base,
    };
    let command = world.command();
    let mut tool = command.tls(Some(NPM)).await.unwrap();
    tool.write_all(get("/left").as_bytes()).await.unwrap();
    let until = |open| {
        let web = web.clone();
        timeout(SOON * 20, async move {
            while web.open() != open {
                sleep(Duration::from_millis(5)).await;
            }
        })
    };
    until(1).await.unwrap();
    assert!(timeout(SOON, tool.read_u8()).await.is_err());
    drop(command.way);
    until(0).await.unwrap();
}
