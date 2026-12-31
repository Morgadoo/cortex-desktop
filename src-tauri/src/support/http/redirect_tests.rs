//! Where a redirect may take a request, over two servers on this computer. `0.0.0.0` reaches it
//! too, and counts as another machine.

use crate::chat::egress::{self, Purpose};
use axum::http::{header::LOCATION, HeaderMap, StatusCode};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const WAIT: Duration = Duration::from_secs(5);

/// The keys that came with each request.
type Got = Arc<Mutex<Vec<Option<String>>>>;

async fn serve(app: axum::Router) -> u16 {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    port
}

/// A server that answers, and one that sends every request on to it (`/here` to itself).
async fn two() -> (String, Got) {
    let got = Got::default();
    let seen = got.clone();
    let record = move |headers: HeaderMap| async move {
        let key = headers.get("api-key").and_then(|k| k.to_str().ok());
        seen.lock().unwrap().push(key.map(str::to_string));
        "read"
    };
    let other = serve(axum::Router::new().fallback(record.clone())).await;
    let away = move || async move {
        let to = [(LOCATION, format!("http://0.0.0.0:{other}/x"))];
        (StatusCode::TEMPORARY_REDIRECT, to)
    };
    let here = || async { (StatusCode::TEMPORARY_REDIRECT, [(LOCATION, "/end")]) };
    let app = axum::Router::new()
        .route("/end", axum::routing::any(record))
        .route("/here", axum::routing::any(here))
        .fallback(away);
    (format!("http://127.0.0.1:{}", serve(app).await), got)
}

#[tokio::test]
async fn what_is_sent_with_a_key_stays_on_its_own_origin() {
    let (start, got) = two().await;
    for client in [
        super::client(&start, WAIT).unwrap(),
        super::model_client(&start).unwrap(),
    ] {
        got.lock().unwrap().clear();
        let send = |path: &str| {
            let request = client.post(format!("{start}{path}")).header("api-key", "k");
            request.body("mine").send()
        };
        let answer = send("/away").await.unwrap();
        assert_eq!(answer.status(), StatusCode::TEMPORARY_REDIRECT);
        assert!(got.lock().unwrap().is_empty());
        assert_eq!(send("/here").await.unwrap().text().await.unwrap(), "read");
        assert_eq!(*got.lock().unwrap(), [Some("k".to_string())]);
    }
}

#[tokio::test]
async fn the_gate_is_asked_for_each_address_a_redirect_leads_to() {
    let (start, got) = two().await;
    let dir = tempfile::tempdir().unwrap();
    let _here = egress::in_folder(dir.path());
    let read = || async {
        let policy = egress::redirects(Purpose::WebPage);
        let client = super::browser_client(&start, WAIT, policy).unwrap();
        client.get(format!("{start}/away")).send().await
    };
    assert!(read().await.is_ok());
    assert_eq!(got.lock().unwrap().len(), 1);
    egress::set_private(dir.path(), true);
    let why = egress::reason(&read().await.unwrap_err());
    assert!(why.starts_with("[privado-blocked:web-page]"), "{why}");
    assert_eq!(got.lock().unwrap().len(), 1);
}
