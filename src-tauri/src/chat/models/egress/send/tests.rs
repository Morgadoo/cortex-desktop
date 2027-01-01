//! What a pass lets through, over two servers on this computer. `0.0.0.0` reaches it too, and
//! counts as another machine.

use super::super::set_private;
use super::*;
use axum::http::{header::LOCATION, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

const WAIT: Duration = Duration::from_secs(5);

#[cfg(target_os = "linux")]
impl Client {
    /// Over connections that the test made, without redirects, until it is given a pass.
    pub(crate) fn for_test(http: reqwest::Client) -> Self {
        Client {
            http,
            pass: Pass::new(Path::new("/nonexistent"), Purpose::Packages),
            direct: true,
        }
    }
}

/// The requests a server got: the path with its query, and the headers.
type Got = Arc<Mutex<Vec<(String, axum::http::HeaderMap)>>>;

async fn serve(app: axum::Router) -> u16 {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    port
}

/// A server that answers `/end`, sends `/here…` on to it and everything else to `/end` of
/// `other`; it does `first` before it answers with a redirect.
async fn server(other: u16, first: impl Fn() + Clone + Send + Sync + 'static) -> (u16, Got) {
    let got = Got::default();
    let seen = got.clone();
    let answer = move |uri: Uri, headers: axum::http::HeaderMap| async move {
        seen.lock()
            .unwrap()
            .push((uri.to_string(), headers.clone()));
        let to = match uri.path() {
            "/end" => return "read".into_response(),
            path if path.starts_with("/here") => "/end".to_string(),
            "/named" => format!("http://me:mine@0.0.0.0:{other}/end"),
            "/named-here" => format!("http://me:mine@127.0.0.1:{}/end", port_of(&headers)),
            "/round" => format!("http://0.0.0.0:{}/named-here", port_of(&headers)),
            "/signed" => format!("http://0.0.0.0:{other}/end?signature=1"),
            _ => format!("http://0.0.0.0:{other}/end"),
        };
        first();
        let moved: Response = (StatusCode::TEMPORARY_REDIRECT, [(LOCATION, to)]).into_response();
        moved
    };
    (serve(axum::Router::new().fallback(answer)).await, got)
}

fn port_of(headers: &axum::http::HeaderMap) -> String {
    let host = headers["host"].to_str().unwrap();
    host.rsplit(':').next().unwrap().to_string()
}

fn paths(got: &Got) -> Vec<String> {
    let got = got.lock().unwrap();
    got.iter().map(|(path, _)| path.clone()).collect()
}

fn refused<T: std::fmt::Debug>(sent: Result<T, Failed>) -> String {
    match sent {
        Err(Failed::Refused(why)) => why.to_string(),
        other => panic!("{other:?}"),
    }
}

/// One request of rig's, as an embedding asks it.
#[allow(clippy::result_large_err)] // The error is rig's own.
async fn rig_request(http: &DynHttpClient, url: &str) -> http_client::Result<()> {
    let request = http_client::Request::post(url).body(Bytes::from("mine"));
    let sent = http.send::<_, Vec<u8>>(request.unwrap()).await?;
    sent.into_body().await.map(|_| ())
}

#[tokio::test]
async fn nothing_leaves_after_private_is_turned_on_whenever_the_client_was_made() {
    let dir = tempfile::tempdir().unwrap();
    let (port, got) = server(0, || {}).await;
    let url = format!("http://0.0.0.0:{port}/end");
    let pass = Pass::new(dir.path(), Purpose::Embeddings);
    let (client, rig) = (pass.client(&url, WAIT).unwrap(), pass.rig(&url).unwrap());
    client.get(&url).send().await.unwrap();
    rig_request(&rig, &url).await.unwrap();
    let request = client.post(&url).json(&"made before");
    set_private(dir.path(), true);
    for why in [
        refused(request.send().await),
        refused(client.clone().direct().get(&url).send().await),
    ] {
        assert!(why.starts_with("[privado-blocked:embeddings]"), "{why}");
    }
    let http_client::Error::Unbuilt(why) = rig_request(&rig, &url).await.unwrap_err() else {
        panic!("rig may try that again");
    };
    assert!(why.to_string().starts_with("[privado-blocked:embeddings]"));
    assert_eq!(paths(&got), ["/end", "/end"]);
}

#[tokio::test]
async fn a_redirect_on_the_same_server_asks_again() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().to_path_buf();
    // The person turns Private on while the server is answering.
    let (port, got) = server(0, move || set_private(&folder, true)).await;
    let url = format!("http://0.0.0.0:{port}/here");
    let pass = Pass::new(dir.path(), Purpose::Embeddings);
    let client = pass.client(&url, WAIT).unwrap();
    let why = refused(client.post(&url).json(&"mine").send().await);
    assert!(why.starts_with("[privado-blocked:embeddings]"), "{why}");
    set_private(dir.path(), false);
    let failed = rig_request(&pass.rig(&url).unwrap(), &url).await;
    let why = failed.unwrap_err();
    assert!(matches!(why, http_client::Error::Unbuilt(_)), "{why}");
    assert_eq!(paths(&got), ["/here", "/here"]);
}

#[tokio::test]
async fn only_a_plain_read_goes_on_to_another_server_and_is_not_told_from_where() {
    let dir = tempfile::tempdir().unwrap();
    let (other, reached) = server(0, || {}).await;
    let (port, _) = server(other, || {}).await;
    let start = format!("http://127.0.0.1:{port}");
    let client = Pass::new(dir.path(), Purpose::WebPage)
        .client(&start, WAIT)
        .unwrap();
    let away = format!("{start}/away");
    let stays = [
        client.get(format!("{away}?q=mine")),
        client.get(&away).query(&[("q", "mine")]),
        client.get(format!("http://me@127.0.0.1:{port}/away")),
        client.get(&away).header("accept", "text/plain"),
        client.get(&away).keeps_to_its_server(),
        // The address it is sent on to has a user name.
        client.get(format!("{start}/named")),
        client.get(&away).json(&"mine"),
        client.post(&away),
        client.get(&away).bearer(&Key::new("sk-1", &start).unwrap()),
    ];
    for request in stays {
        let answer = request.send().await.unwrap();
        assert_eq!(answer.status(), StatusCode::TEMPORARY_REDIRECT);
    }
    assert_eq!(paths(&reached), Vec::<String>::new());

    let answer = client.get(&away).send().await.unwrap();
    assert_eq!(answer.text().await.unwrap(), "read");
    let headers = reached.lock().unwrap()[0].1.clone();
    assert!(!headers.contains_key("referer"), "{headers:?}");
    // A signed address, as downloads are sent on to, is the first server's to write.
    let signed = client.get(format!("{start}/signed")).send().await.unwrap();
    assert_eq!(signed.text().await.unwrap(), "read");
    // With Private on it does not go there, whoever sends it on.
    set_private(dir.path(), true);
    let why = refused(client.get(&away).send().await);
    assert!(why.starts_with("[privado-blocked:web-page]"), "{why}");
    assert_eq!(paths(&reached), ["/end", "/end?signature=1"]);
}

/// Also on the same server, and back to the first one after another.
#[tokio::test]
async fn no_redirect_leads_to_an_address_with_a_user_name() {
    let dir = tempfile::tempdir().unwrap();
    let (port, got) = server(0, || {}).await;
    let start = format!("http://127.0.0.1:{port}");
    let pass = Pass::new(dir.path(), Purpose::WebPage);
    let client = pass.client(&start, WAIT).unwrap();
    for path in ["named-here", "round"] {
        let answer = client.get(format!("{start}/{path}")).send().await.unwrap();
        assert_eq!(answer.status(), StatusCode::TEMPORARY_REDIRECT);
    }
    assert_eq!(paths(&got), ["/named-here", "/round", "/named-here"]);
}

#[tokio::test]
async fn a_key_goes_to_its_own_server_only() {
    let dir = tempfile::tempdir().unwrap();
    let (port, got) = server(0, || {}).await;
    let (other, elsewhere) = server(0, || {}).await;
    let ours = format!("http://127.0.0.1:{port}/end");
    let key = Key::new("sk-1", &ours).unwrap();
    let client = Pass::new(dir.path(), Purpose::Model)
        .client(&ours, WAIT)
        .unwrap();
    client.get(&ours).bearer(&key).send().await.unwrap();
    assert_eq!(got.lock().unwrap()[0].1["authorization"], "Bearer sk-1");
    let theirs = format!("http://127.0.0.1:{other}/end");
    let why = refused(client.get(&theirs).bearer(&key).send().await);
    assert_eq!(why, super::super::key::ANOTHER_SERVER);
    // The same server without encryption, at an address that counts as another machine.
    let plain = format!("http://0.0.0.0:{port}/end");
    let key = Key::new("sk-1", &plain).unwrap();
    let why = refused(client.get(&plain).bearer(&key).send().await);
    assert_eq!(why, super::super::key::NO_ENCRYPTION);
    assert_eq!((paths(&got).len(), paths(&elsewhere).len()), (1, 0));
}

#[tokio::test]
async fn what_becomes_confidential_before_it_is_sent_stays() {
    let dir = tempfile::tempdir().unwrap();
    let (port, got) = server(0, || {}).await;
    let open = Arc::new(AtomicBool::new(true));
    let pass = Pass::new(dir.path(), Purpose::Embeddings);
    let send = |host: &str, pass: &Pass| {
        let url = format!("http://{host}:{port}/end");
        let request = pass.client(&url, WAIT).unwrap().post(&url).json(&"mine");
        let now = open.clone();
        only_while(move || now.load(Ordering::SeqCst), request.send())
    };
    send("0.0.0.0", &pass).await.unwrap();
    open.store(false, Ordering::SeqCst);
    assert_eq!(refused(send("0.0.0.0", &pass).await), CONTENT_STAYS);
    // On this computer it is read still, unless what answers there counts as elsewhere.
    send("127.0.0.1", &pass).await.unwrap();
    let relayed = pass.clone().elsewhere();
    assert_eq!(refused(send("127.0.0.1", &relayed).await), CONTENT_STAYS);
    assert_eq!(paths(&got).len(), 2);
    // Both the one around and the one inside have to hold.
    let around = only_while(
        || false,
        only_while(|| true, async { pass.check("https://x.example") }),
    );
    assert!(around.await.is_err());
}

#[tokio::test]
async fn a_pass_keeps_what_holds_for_the_work_it_was_made_in() {
    let dir = tempfile::tempdir().unwrap();
    let open = Arc::new(AtomicBool::new(true));
    let (now, config) = (open.clone(), dir.path().to_owned());
    let made = only_while(move || now.load(Ordering::SeqCst), async move {
        let pass = move || Pass::new(&config, Purpose::Packages);
        let kept = pass().for_this_work();
        let there = on_another_thread(move || pass().for_this_work());
        let there = tokio::task::spawn_blocking(there).await.unwrap();
        [kept, there]
    });
    for pass in made.await {
        open.store(true, Ordering::SeqCst);
        assert!(pass.check("https://x.example").is_ok());
        open.store(false, Ordering::SeqCst);
        let why = pass.check("https://x.example").unwrap_err();
        assert_eq!(why.to_string(), CONTENT_STAYS);
        assert!(pass.check("http://127.0.0.1:9").is_ok());
    }
}

#[tokio::test]
async fn a_server_of_this_computer_is_the_only_one_without_a_folder() {
    assert!(only_here().check("http://127.0.0.1:9/x").is_ok());
    assert!(only_here().check("https://example.org").is_err());
}

/// A WebSocket server, and the texts it got.
pub(crate) async fn listener() -> (u16, Arc<Mutex<Vec<String>>>) {
    use futures::StreamExt;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let got = Arc::new(Mutex::new(Vec::new()));
    let seen = got.clone();
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let mut socket = tokio_tungstenite::accept_async(stream).await.unwrap();
            while let Some(Ok(frame)) = socket.next().await {
                if let Ok(text) = frame.into_text() {
                    seen.lock().unwrap().push(text.to_string());
                }
            }
        }
    });
    (port, got)
}

/// Sends `text` over `socket`, and says why it could not.
pub(crate) async fn say(socket: &mut Socket, text: &str) -> Result<(), String> {
    use futures::SinkExt;
    let sent = socket.send(tokio_tungstenite::tungstenite::Message::text(text));
    let sent = sent.await.map_err(|e| super::refused(&e).unwrap());
    tokio::time::sleep(Duration::from_millis(50)).await;
    sent.map_err(|why| why.to_string())
}

pub(crate) async fn open(pass: &Pass, port: u16) -> Socket {
    use tokio_tungstenite::tungstenite::client::IntoClientRequest as _;
    let request = format!("ws://0.0.0.0:{port}/").into_client_request();
    pass.socket(request.unwrap()).await.unwrap()
}

#[tokio::test]
async fn an_open_connection_sends_nothing_once_private_is_on() {
    let dir = tempfile::tempdir().unwrap();
    let (port, got) = listener().await;
    let mut socket = open(&Pass::new(dir.path(), Purpose::Messaging), port).await;
    say(&mut socket, "before").await.unwrap();
    set_private(dir.path(), true);
    let why = say(&mut socket, "after").await.unwrap_err();
    assert!(why.starts_with("[privado-blocked:messaging]"), "{why}");
    // What was refused is not sent when Private is off again either.
    set_private(dir.path(), false);
    assert!(say(&mut socket, "later").await.is_err());
    assert_eq!(*got.lock().unwrap(), ["before"]);
}

#[tokio::test]
async fn an_open_connection_sends_nothing_that_became_confidential() {
    let dir = tempfile::tempdir().unwrap();
    let (port, got) = listener().await;
    let may = Arc::new(AtomicBool::new(true));
    let now = may.clone();
    let talking = async {
        let mut socket = open(&Pass::new(dir.path(), Purpose::Speech), port).await;
        say(&mut socket, "open").await.unwrap();
        may.store(false, Ordering::SeqCst);
        say(&mut socket, "secret").await
    };
    let ended = only_while(move || now.load(Ordering::SeqCst), talking).await;
    assert_eq!(ended, Err(CONTENT_STAYS.into()));
    assert_eq!(*got.lock().unwrap(), ["open"]);
}

/// A pass keeps what it read of the settings while their file is the same, and no longer.
#[test]
fn a_pass_follows_the_settings_file() {
    let dir = tempfile::tempdir().unwrap();
    let pass = Pass::new(dir.path(), Purpose::Connector);
    let open = || pass.check("https://example.org").is_ok();
    assert!(open());
    for on in [true, false, true, false] {
        set_private(dir.path(), on);
        assert!(open() != on && open() != on);
    }
    let file = dir.path().join("chat/providers.json");
    let whole = std::fs::read(&file).unwrap();
    std::fs::write(&file, "{ damaged").unwrap();
    assert!(!open() && !open());
    std::fs::write(&file, whole).unwrap();
    assert!(open());
}
