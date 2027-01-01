//! What leaves for a registry and what is taken from one, over HTTPS on this computer.

use std::path::Path;
use std::sync::Arc;

use cortex_packages::Ecosystem::{self, CratesIo, Npm, PyPi};

use super::super::stand_in::web_tests::{about, answer, gzip, Step, Web, NPM_KIND, PYPI_KIND};
use super::*;
use crate::chat::egress::{only_while, set_private};

const LEFT: &str = "registry.npmjs.org/left";

fn visit(config: &Path) -> Visit {
    Visit::new(config, "a project".into(), config)
}

async fn all(got: Result<Got, No>) -> Result<Vec<u8>, String> {
    let mut parts = match got.map_err(|no| format!("{no:?}"))? {
        Got::Parts(parts) => parts,
        Got::GoOn(address) => return Err(format!("on to {address}")),
    };
    let mut all = Vec::new();
    while let Some(part) = parts.next().await {
        all.extend_from_slice(&part.map_err(|why| why.to_string())?);
    }
    Ok(all)
}

async fn get(web: &Web, ecosystem: Ecosystem) -> Result<Vec<u8>, String> {
    let config = tempfile::tempdir().unwrap();
    let fetch = Fetch::metadata(ecosystem, "left");
    let visit = visit(config.path());
    all(web.registries().get(&fetch, &visit).await).await
}

fn file() -> Fetch {
    Fetch {
        address: format!("https://{LEFT}/-/left-1.0.0.tgz"),
        accept: "*/*",
        most: 1 << 30,
    }
}

#[tokio::test]
async fn a_request_has_the_same_few_lines_whatever_it_is_for() {
    let web = Web::new().await;
    web.has_left();
    let config = tempfile::tempdir().unwrap();
    let visit = visit(config.path());
    let mut asked = Vec::new();
    for fetch in [
        Fetch::metadata(Npm, "left"),
        Fetch::metadata(PyPi, "left"),
        Fetch::metadata(CratesIo, "left"),
        file(),
    ] {
        let got = all(web.registries().get(&fetch, &visit).await).await;
        assert!(!got.unwrap().is_empty());
        let heads = web.heard();
        let [head] = &heads[..] else {
            panic!("{heads:?}")
        };
        let mut lines: Vec<&str> = head.trim_end().split("\r\n").collect();
        let first = lines.remove(0);
        lines.sort_unstable();
        let host = fetch.address.split('/').nth(2).unwrap();
        let packed = if fetch.is_file() { "identity" } else { "gzip" };
        let agent = crate::support::http::USER_AGENT;
        // The app's own name too: the client of this test does not add it.
        let expected = [
            format!("accept-encoding: {packed}"),
            format!("accept: {}", fetch.accept),
            format!("host: {host}"),
        ];
        lines.retain(|line| *line != format!("user-agent: {agent}"));
        assert_eq!(lines, expected);
        asked.push(first.to_owned());
    }
    assert_eq!(
        asked,
        [
            "GET /left HTTP/1.1",
            "GET /simple/left/ HTTP/1.1",
            "GET /le/ft/left HTTP/1.1",
            "GET /left/-/left-1.0.0.tgz HTTP/1.1",
        ]
    );
}

#[tokio::test]
async fn only_an_answer_of_the_right_kind_is_one_and_only_404_says_there_is_none() {
    let web = Web::new().await;
    let kind = |kind: &str| format!("Content-Type: {kind}\r\n");
    let json = kind("application/json");
    for (status, lines, found) in [
        ("200 OK", json.clone(), "{}"),
        ("200 OK", kind("Application/JSON; charset=utf-8"), "{}"),
        ("200 OK", kind("text/html"), "another kind"),
        ("200 OK", String::new(), "another kind"),
        (
            "200 OK",
            json.clone() + "Content-Encoding: br\r\n",
            "another kind",
        ),
        ("404 Not Found", json.clone(), "NotThere"),
        ("410 Gone", json.clone(), "NotThere"),
        ("204 No Content", json.clone(), "with an error"),
        ("206 Partial Content", json.clone(), "with an error"),
        ("400 Bad Request", json.clone(), "with an error"),
        ("401 Unauthorized", json.clone(), "with an error"),
        ("403 Forbidden", json.clone(), "with an error"),
        ("429 Too Many Requests", json.clone(), "with an error"),
        ("500 Internal Server Error", json.clone(), "with an error"),
        ("503 Service Unavailable", json.clone(), "with an error"),
        ("302 Found", json.clone(), "on to nowhere"),
    ] {
        web.put(LEFT, answer(status, &lines, b"{}"));
        let got = get(&web, Npm).await;
        let got = got.map(|bytes| String::from_utf8(bytes).unwrap());
        let got = got.unwrap_or_else(|why| why);
        assert!(got.contains(found), "{status}, {lines}: {got}");
    }
    web.put("pypi.org/simple/left/", about(NPM_KIND, "{}"));
    assert!(get(&web, PyPi).await.unwrap_err().contains("another kind"));
    web.put("pypi.org/simple/left/", about(PYPI_KIND, "{}"));
    assert_eq!(get(&web, PyPi).await.unwrap(), b"{}");
}

/// The store decides where it goes on ([`Fetch::gone_on_to`]).
#[tokio::test]
async fn a_redirect_is_handed_over_and_never_followed() {
    let web = Web::new().await;
    for (to, whole) in [
        ("https://example.com/a?b=c", "https://example.com/a?b=c"),
        ("/other", "https://registry.npmjs.org/other"),
    ] {
        for status in ["301 Moved", "302 Found", "307 Temporary", "308 Permanent"] {
            web.put(LEFT, answer(status, &format!("Location: {to}\r\n"), b""));
            assert_eq!(get(&web, Npm).await, Err(format!("on to {whole}")));
            assert_eq!(web.heard().len(), 1);
        }
    }
}

#[tokio::test]
async fn a_compressed_answer_is_unpacked_and_one_cut_off_is_none() {
    let web = Web::new().await;
    let text = "words ".repeat(200_000);
    web.put(LEFT, about(NPM_KIND, &text));
    assert_eq!(get(&web, Npm).await.unwrap(), text.as_bytes());
    let lines = "Content-Type: application/json\r\nContent-Encoding: gzip\r\n";
    let whole = gzip(text.as_bytes());
    for bytes in [&whole[..whole.len() / 2], b"no gzip at all", b""] {
        web.put(LEFT, answer("200 OK", lines, bytes));
        assert!(get(&web, Npm).await.is_err(), "{} bytes", bytes.len());
    }
    // Fewer bytes than it said there would be.
    let mut short = answer("200 OK", "Content-Type: application/json\r\n", b"{}xx");
    let Step::Send(bytes) = &mut short[0] else {
        unreachable!()
    };
    bytes.truncate(bytes.len() - 2);
    web.put(LEFT, short);
    assert!(get(&web, Npm).await.is_err());
}

/// A little that unpacks to much is given in parts, so that the store can stop.
#[tokio::test]
async fn what_unpacks_to_much_comes_in_small_parts() {
    let web = Web::new().await;
    web.put(LEFT, about(NPM_KIND, &" ".repeat(200 << 20)));
    let config = tempfile::tempdir().unwrap();
    let (fetch, visit) = (Fetch::metadata(Npm, "left"), visit(config.path()));
    let Ok(Got::Parts(mut parts)) = web.registries().get(&fetch, &visit).await else {
        panic!("no answer")
    };
    let mut most = 0;
    for _ in 0..10 {
        most = most.max(parts.next().await.unwrap().unwrap().len());
    }
    assert!(most > 10 * PACKED && most < 2000 * PACKED, "{most}");
}

fn head(kind: &str) -> Step {
    let lines = format!("HTTP/1.1 200 OK\r\nContent-Type: {kind}\r\n");
    Step::Send((lines + "Content-Length: 1000000000\r\n\r\n").into_bytes())
}

/// Time is the test's own: it goes on when nobody has anything to do.
#[tokio::test(start_paused = true)]
async fn a_registry_that_is_slow_is_left() {
    let web = Web::new().await;
    let long = Step::Wait(FILE * 2);
    let letters = |every| Step::Forever(b" ".to_vec(), Duration::from_secs(every));
    for (steps, limit) in [
        // Nothing at all, and nothing after the start.
        (vec![long.clone()], SILENCE),
        (vec![head(NPM_KIND), long.clone()], SILENCE),
        (vec![head(NPM_KIND), letters(29), long.clone()], ANSWER),
        (vec![head(NPM_KIND), letters(31), long.clone()], SILENCE * 2),
    ] {
        web.put(LEFT, steps);
        let since = Instant::now();
        assert!(get(&web, Npm).await.is_err());
        let took = since.elapsed();
        assert!(
            took >= limit - SILENCE && took <= limit + SILENCE,
            "{took:?}, {limit:?}"
        );
    }
    // A file has longer.
    web.put(
        &format!("{LEFT}/-/left-1.0.0.tgz"),
        vec![head("x/y"), letters(29)],
    );
    let config = tempfile::tempdir().unwrap();
    let since = Instant::now();
    let got = web.registries().get(&file(), &visit(config.path())).await;
    assert!(all(got).await.is_err());
    let took = since.elapsed();
    assert!(took > FILE - SILENCE && took <= FILE, "{took:?}");
}

#[tokio::test]
async fn a_registry_that_cannot_be_reached_is_told_from_one_that_fails() {
    let web = Web::new().await;
    let config = tempfile::tempdir().unwrap();
    let (fetch, visit) = (Fetch::metadata(Npm, "left"), visit(config.path()));
    let away = Registries(web.nowhere.clone()).get(&fetch, &visit).await;
    assert_eq!(away.err(), Some(No::CannotAsk(AWAY)));
    web.put(LEFT, vec![Step::Send(b"no HTTP".to_vec())]);
    assert!(get(&web, Npm).await.unwrap_err().contains("Failed"));
}

/// An address without encryption is not even tried, as nothing makes one.
#[tokio::test]
async fn every_address_that_is_asked_is_encrypted() {
    for ecosystem in [Npm, PyPi, CratesIo] {
        let fetch = Fetch::metadata(ecosystem, "left");
        assert!(fetch.address.starts_with("https://"));
        let plain = fetch.address.replace("https://", "http://");
        assert!(fetch.clone().gone_on_to(plain).is_none());
        assert!(fetch.clone().gone_on_to(fetch.address.clone()).is_some());
    }
}

#[tokio::test]
async fn the_pass_of_the_command_is_asked_when_it_is_sent() {
    let web = Web::new().await;
    web.has_left();
    let config = tempfile::tempdir().unwrap();
    let fetch = Fetch::metadata(Npm, "left");
    let command = Arc::new(visit(config.path()));
    set_private(config.path(), true);
    let got = web.registries().get(&fetch, &command).await;
    assert_eq!(got.err(), Some(No::CannotAsk("Private is on")));
    set_private(config.path(), false);
    let made = async { visit(config.path()) };
    let confidential = only_while(|| false, made).await;
    let got = web.registries().get(&fetch, &confidential).await;
    let why = "this chat has confidential content";
    assert_eq!(got.err(), Some(No::CannotAsk(why)));
    assert_eq!(web.heard(), [""; 0]);
    assert!(web.registries().get(&fetch, &command).await.is_ok());
}

/// A body whose next part is always there, so that whoever reads it never waits. It ends by itself
/// after three seconds: without a limit a test fails and does not hang.
struct Ready(Bytes, std::time::Instant);

impl hyper::body::Body for Ready {
    type Data = Bytes;
    type Error = std::convert::Infallible;

    fn poll_frame(
        self: std::pin::Pin<&mut Self>,
        _: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Option<Result<hyper::body::Frame<Bytes>, Self::Error>>> {
        let more = self.1.elapsed() < Duration::from_secs(3);
        std::task::Poll::Ready(more.then(|| Ok(hyper::body::Frame::data(self.0.clone()))))
    }
}

fn ready(part: &[u8]) -> Response {
    let body = Ready(Bytes::copy_from_slice(part), std::time::Instant::now());
    axum::http::Response::new(reqwest::Body::wrap(body)).into()
}

/// Reads all of it: how many bytes there were, and why it ended.
async fn read(mut parts: super::super::serve::Parts) -> (usize, Option<io::ErrorKind>) {
    let mut size = 0;
    while let Some(part) = parts.next().await {
        match part {
            Ok(part) => size += part.len(),
            Err(why) => return (size, Some(why.kind())),
        }
    }
    (size, None)
}

const SHORT: Duration = Duration::from_millis(300);
const LONG: Duration = Duration::from_secs(60);

/// With a real clock: [`timeout_at`] looks at the time only when it has to wait.
#[tokio::test]
async fn parts_without_end_that_are_always_there_stop_at_the_limits() {
    // Packed, and unpacking to nothing: the head of a gzip file, then empty blocks.
    let head = [0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 255];
    let unpacks = || {
        let mut unpacks = GzDecoder::new(Vec::new());
        unpacks.write_all(&head).unwrap();
        Some(unpacks)
    };
    let nothing = [0, 0, 0, 255, 255];
    for (what, part, unpacks, limits) in [
        ("empty, all", &b""[..], None, (SHORT, LONG)),
        ("empty, silence", b"", None, (LONG, SHORT)),
        ("one byte, all", b" ", None, (SHORT, LONG)),
        (
            "unpacks to nothing, all",
            &nothing,
            unpacks(),
            (SHORT, LONG),
        ),
    ] {
        let since = std::time::Instant::now();
        let limits = (Instant::now() + limits.0, limits.1);
        let (size, why) = read(parts(ready(part), limits, unpacks)).await;
        let took = since.elapsed();
        eprintln!("{what}: {size} bytes, {why:?} after {took:?}");
        assert_eq!(why, Some(io::ErrorKind::TimedOut), "{what}: {took:?}");
        assert!(took >= SHORT && took < SHORT * 5, "{what}: {took:?}");
    }
}

/// So that a closed way ends it, and the limit of a whole connection holds.
#[tokio::test]
async fn parts_that_are_always_there_let_others_go_on() {
    for part in [&b""[..], b" "] {
        let since = std::time::Instant::now();
        let limits = (Instant::now() + LONG, LONG);
        let all = read(parts(ready(part), limits, None));
        assert!(tokio::time::timeout(SHORT, all).await.is_err());
        let took = since.elapsed();
        assert!(took < SHORT * 5, "{took:?}");
    }
}

/// The same from a server that never stops sending, over TLS.
#[tokio::test(flavor = "multi_thread")]
async fn a_server_that_sends_without_end_is_left_at_the_limit() {
    let web = Web::new().await;
    for part in [1, 16 << 10] {
        let more = Step::Forever(vec![b' '; part], Duration::ZERO);
        web.put(LEFT, vec![head(NPM_KIND), more]);
        let address = format!("https://{LEFT}");
        let answer = web.registries().0.get(address).send().await.unwrap();
        let since = std::time::Instant::now();
        let limits = (Instant::now() + SHORT, LONG);
        let (size, why) = read(parts(answer, limits, None)).await;
        let took = since.elapsed();
        assert!(
            size > 0 && why == Some(io::ErrorKind::TimedOut),
            "{size}, {why:?}"
        );
        assert!(took >= SHORT && took < SHORT * 5, "{took:?}");
    }
}
