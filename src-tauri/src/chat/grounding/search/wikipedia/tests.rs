use std::cell::RefCell;

use super::*;

fn sites(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| (*s).to_string()).collect()
}

fn page(index: u32, title: &str, extract: &str) -> serde_json::Value {
    serde_json::json!({ "index": index, "title": title, "extract": extract,
        "fullurl": format!("https://pt.wikipedia.org/wiki/{index}") })
}

fn answer(pages: Vec<serde_json::Value>) -> Reply {
    Reply {
        status: 200,
        retry_after: None,
        body: serde_json::json!({ "query": { "pages": pages } }).to_string(),
    }
}

/// Runs a search whose requests are answered from `replies`; also gives the addresses asked.
async fn run(
    dir: &Path,
    query: &str,
    replies: Vec<Reply>,
) -> (Option<Result<Vec<Hit>, ChatError>>, Vec<String>) {
    let asked = RefCell::new(Vec::new());
    let replies = RefCell::new(replies.into_iter());
    let found = ask(dir, query, 6, "pt", |url, _| {
        asked.borrow_mut().push(url);
        let reply = replies.borrow_mut().next();
        async move { reply.ok_or_else(|| ChatError::Invalid("no network".into())) }
    })
    .await;
    (found, asked.into_inner())
}

const QUESTION: &str = "qual é a montanha mais alta da Europa";

#[test]
fn pages_are_read_in_order_as_plain_text() {
    let body = serde_json::json!({ "query": { "pages": [
        page(2, "Etna", "O <span>Etna</span> é um vulcão &amp; fica na Sicília.\n\nA &lt; B"),
        page(1, "Monte Elbrus", "a < b"),
        { "index": 3, "title": "No address" },
    ] } });
    let hits = parse(&body);
    assert_eq!(hits.len(), 2);
    assert_eq!(
        (hits[0].title.as_str(), hits[0].snippet.as_str()),
        ("Monte Elbrus", "a < b")
    );
    assert_eq!(
        hits[1].snippet,
        "O Etna é um vulcão & fica na Sicília. A < B"
    );
    assert!(parse(&serde_json::json!({ "batchcomplete": true })).is_empty());
}

#[test]
fn the_edition_follows_the_query_then_the_interface() {
    let of = |query: &str, only: &[&str], ui: &str| editions(query, &sites(only), ui);
    assert_eq!(of(QUESTION, &[], "en"), ["pt", "en"]);
    assert_eq!(of("who wrote the Lusiads", &[], "pt"), ["en", "pt"]);
    assert_eq!(of("who wrote the Lusiads", &[], "en"), ["en"]);
    assert_eq!(of("Camões biografia", &[], "pt"), ["pt", "en"]);
    assert_eq!(of("Everest", &[], ""), ["en"]);
    assert_eq!(of("أعلى جبل في أوروبا", &[], "fr"), ["ar", "en"]);
    assert_eq!(of("¿cuál es la montaña más alta?", &[], "pt"), ["es", "en"]);
    assert_eq!(of("Everest", &["wikipedia.org"], "fr"), ["fr", "en"]);
    assert_eq!(
        of("Everest", &["docs.rs", "de.wikipedia.org"], "fr"),
        ["de"]
    );
    assert!(of("Everest", &["docs.rs", "notwikipedia.org"], "fr").is_empty());
    assert!(of("Everest", &["www.wikipedia.org"], "fr").is_empty());
    assert!(of("Everest", &["commons.m.wikipedia.org"], "fr").is_empty());
}

#[tokio::test]
async fn at_most_two_editions_are_asked_and_only_useful_pages_kept() {
    let dir = tempfile::tempdir().unwrap();
    let stray = page(1, "Chaminé", "Limpeza de chaminés.");
    let good = page(2, "Monte Elbrus", "É a montanha mais alta da Europa.");
    let (found, asked) = run(
        dir.path(),
        QUESTION,
        vec![
            answer(vec![stray.clone()]),
            answer(vec![stray.clone(), good]),
        ],
    )
    .await;
    assert_eq!(
        asked,
        [
            "https://pt.wikipedia.org/w/api.php",
            "https://en.wikipedia.org/w/api.php"
        ]
    );
    let hits = found.unwrap().unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].title, "Monte Elbrus");

    let none = vec![
        answer(vec![stray.clone()]),
        answer(vec![]),
        answer(vec![stray]),
    ];
    let (found, asked) = run(dir.path(), QUESTION, none).await;
    assert_eq!(asked.len(), 2);
    assert!(found
        .unwrap()
        .unwrap_err()
        .to_string()
        .contains("nothing about it"));
}

/// A short title among long ones is kept: one result is enough from an encyclopedia.
#[test]
fn a_short_title_in_the_question_is_kept() {
    let hit = |title: &str, snippet: &str| Hit {
        title: title.into(),
        url: "https://pt.wikipedia.org/wiki/x".into(),
        snippet: snippet.into(),
    };
    let kept = relevance::about(
        "Camões biografia",
        vec![
            hit("Luís de Camões", "Foi um poeta."),
            hit("Etna", "Um vulcão."),
        ],
    );
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].title, "Luís de Camões");
}

#[tokio::test]
async fn an_answer_to_wait_ends_the_search_and_silences_the_next() {
    let dir = tempfile::tempdir().unwrap();
    let refused = Reply {
        status: 429,
        retry_after: Some("120".into()),
        body: String::new(),
    };
    assert_eq!(read(&refused), Err(Stop::Wait(Duration::from_secs(120))));
    let (found, asked) = run(dir.path(), QUESTION, vec![refused]).await;
    assert_eq!(asked.len(), 1);
    assert!(found
        .unwrap()
        .unwrap_err()
        .to_string()
        .contains("asked to wait"));
    let (found, asked) = run(dir.path(), QUESTION, vec![]).await;
    assert!(asked.is_empty());
    assert!(found
        .unwrap()
        .unwrap_err()
        .to_string()
        .contains("asked to wait"));
}

#[test]
fn errors_in_the_body_are_told_apart() {
    let reply = |code: &str| Reply {
        status: 200,
        retry_after: None,
        body: serde_json::json!({ "error": { "code": code } }).to_string(),
    };
    assert_eq!(read(&reply("ratelimited")), Err(Stop::Wait(DEFAULT_WAIT)));
    assert!(matches!(read(&reply("badvalue")), Err(Stop::Failed(_))));
}

#[tokio::test]
async fn private_never_asks_and_neither_does_a_search_of_other_sites() {
    for allowed in [false, true] {
        let dir = egress::private_folder(allowed);
        let (found, asked) = run(dir.path(), QUESTION, vec![]).await;
        assert!(found.is_none() && asked.is_empty(), "allowed: {allowed}");
    }
    let dir = tempfile::tempdir().unwrap();
    for query in [
        "tokio site:docs.rs",
        "tokio (site:docs.rs OR site:github.com)",
    ] {
        let (found, asked) = run(dir.path(), query, vec![]).await;
        assert!(found.is_none() && asked.is_empty(), "{query}");
    }
}

/// What Wikipedia is sent about the app: its name and version, no address and no person.
#[tokio::test]
async fn the_request_names_only_the_app_and_its_version() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/w/api.php", listener.local_addr().unwrap());
    let server = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut request = vec![0; 4096];
        let read = socket.read(&mut request).await.unwrap();
        socket
            .write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 2\r\nconnection: close\r\n\r\n{}")
            .await
            .unwrap();
        String::from_utf8_lossy(&request[..read]).into_owned()
    });
    let dir = tempfile::tempdir().unwrap();
    let pass = egress::Pass::new(dir.path(), egress::Purpose::WebSearch);
    send(pass, url, vec![]).await.unwrap();
    let request = server.await.unwrap();
    let agent = request
        .lines()
        .find_map(|line| line.strip_prefix("user-agent: "))
        .unwrap();
    assert_eq!(agent, crate::support::http::USER_AGENT);
    assert!(!agent.contains("http") && !agent.contains('@'), "{agent}");
}

/// Turned on while the first edition answered, with web search allowed: no other one is asked.
#[tokio::test]
async fn no_other_edition_is_asked_once_private_is_on() {
    let dir = tempfile::tempdir().unwrap();
    let mut asked = 0;
    let found = ask(dir.path(), QUESTION, 6, "en", |_, _| {
        asked += 1;
        let mut file = crate::chat::providers::load(dir.path());
        file.profiles.private = true;
        file.profiles.private_web_search = true;
        crate::chat::providers::save(dir.path(), &file).unwrap();
        async { Ok(answer(vec![])) }
    });
    assert!(found.await.is_none());
    assert_eq!(asked, 1);
}

#[test]
fn the_wait_holds_after_a_start_with_encryption_on() {
    use crate::chat::at_rest;
    if !crate::chat::audit::isolated("the_wait_holds_after_a_start_with_encryption_on") {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let key = at_rest::new_key();
    at_rest::enable_with(dir.path(), key).unwrap();
    // As an earlier Cortex wrote it.
    let path = QUIET.path(dir.path());
    std::fs::write(&path, r#"{"until":41}"#).unwrap();
    at_rest::unlock(dir.path().to_owned(), Some(key));
    assert_eq!(QUIET.load(dir.path()).until, 41);
    QUIET.save(dir.path(), &Quiet { until: 42 }).unwrap();
    assert!(std::fs::read(&path).unwrap().starts_with(at_rest::MAGIC));
    at_rest::unlock(dir.path().to_owned(), Some(key));
    assert_eq!(QUIET.load(dir.path()).until, 42);
}
