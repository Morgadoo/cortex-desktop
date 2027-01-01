//! `fetch_verified` against a small server on 127.0.0.1 that serves one file, with or without
//! ranges.

use super::*;

/// The file served, and whether the server honours `Range`.
#[derive(Clone)]
struct Served {
    body: std::sync::Arc<Vec<u8>>,
    ranges: bool,
    /// The `Range` headers received, in order.
    seen: std::sync::Arc<Mutex<Vec<Option<String>>>>,
}

async fn serve(served: Served) -> String {
    async fn file(
        axum::extract::State(s): axum::extract::State<Served>,
        headers: axum::http::HeaderMap,
    ) -> axum::response::Response {
        let range = headers
            .get("range")
            .and_then(|v| v.to_str().ok())
            .map(str::to_string);
        s.seen.lock().unwrap().push(range.clone());
        let start = range
            .as_deref()
            .filter(|_| s.ranges)
            .and_then(|r| r.strip_prefix("bytes="))
            .and_then(|r| r.trim_end_matches('-').parse::<usize>().ok());
        let builder = axum::response::Response::builder();
        match start {
            Some(at) if at >= s.body.len() => {
                builder.status(416).body(axum::body::Body::empty()).unwrap()
            }
            Some(at) => builder
                .status(206)
                .header(
                    "content-range",
                    format!("bytes {at}-{}/{}", s.body.len() - 1, s.body.len()),
                )
                .body(axum::body::Body::from(s.body[at..].to_vec()))
                .unwrap(),
            None => builder
                .status(200)
                .body(axum::body::Body::from(s.body.to_vec()))
                .unwrap(),
        }
    }
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let app = axum::Router::new()
        .route("/file", axum::routing::get(file))
        .with_state(served);
    tokio::spawn(async move { axum::serve(listener, app).await });
    format!("http://127.0.0.1:{port}/file")
}

fn served(ranges: bool) -> Served {
    Served {
        body: std::sync::Arc::new((0..200_000u32).map(|i| (i % 251) as u8).collect()),
        ranges,
        seen: Default::default(),
    }
}

fn client() -> crate::chat::egress::Client {
    let pass = crate::chat::egress::only_here();
    pass.client("", std::time::Duration::from_secs(10)).unwrap()
}

fn sha(bytes: &[u8]) -> String {
    format!("{:x}", sha2::Sha256::digest(bytes))
}

#[tokio::test]
async fn a_file_with_the_right_checksum_is_kept() {
    let s = served(true);
    let url = serve(s.clone()).await;
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("model.gguf");
    let mut counted = 0;
    let client = client();
    fetch_verified(
        &client,
        &url,
        &dest,
        Some(&sha(&s.body)),
        |n| counted += n,
        || false,
    )
    .await
    .unwrap();
    assert_eq!(std::fs::read(&dest).unwrap(), *s.body);
    assert_eq!(counted, s.body.len() as u64);
    assert!(!part_of(&dest).exists());
}

#[tokio::test]
async fn a_bad_checksum_is_refused_and_nothing_is_left() {
    let s = served(true);
    let url = serve(s.clone()).await;
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("model.gguf");
    let wrong = sha(b"something else");
    let client = client();
    let err = fetch_verified(&client, &url, &dest, Some(&wrong), |_| {}, || false)
        .await
        .unwrap_err();
    assert!(
        err.to_string().contains("did not match its checksum"),
        "{err}"
    );
    assert!(!dest.exists());
    assert!(!part_of(&dest).exists());
}

#[tokio::test]
async fn a_cut_download_resumes_where_it_stopped() {
    let s = served(true);
    let url = serve(s.clone()).await;
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("model.gguf");
    // An earlier attempt stopped after 70 000 bytes.
    std::fs::write(part_of(&dest), &s.body[..70_000]).unwrap();
    let mut counted = 0;
    let client = client();
    fetch_verified(
        &client,
        &url,
        &dest,
        Some(&sha(&s.body)),
        |n| counted += n,
        || false,
    )
    .await
    .unwrap();
    assert_eq!(
        s.seen.lock().unwrap().as_slice(),
        [Some("bytes=70000-".to_string())]
    );
    assert_eq!(std::fs::read(&dest).unwrap(), *s.body);
    assert_eq!(counted, s.body.len() as u64, "the resumed bytes count too");
}

#[tokio::test]
async fn a_server_without_ranges_sends_it_all_again() {
    let s = served(false);
    let url = serve(s.clone()).await;
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("model.gguf");
    std::fs::write(part_of(&dest), b"stale bytes from somewhere").unwrap();
    let client = client();
    fetch_verified(&client, &url, &dest, Some(&sha(&s.body)), |_| {}, || false)
        .await
        .unwrap();
    assert_eq!(std::fs::read(&dest).unwrap(), *s.body);
}

#[tokio::test]
async fn a_part_as_long_as_the_file_starts_over() {
    let s = served(true);
    let url = serve(s.clone()).await;
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("model.gguf");
    std::fs::write(part_of(&dest), vec![0u8; s.body.len()]).unwrap();
    let client = client();
    fetch_verified(&client, &url, &dest, Some(&sha(&s.body)), |_| {}, || false)
        .await
        .unwrap();
    assert_eq!(std::fs::read(&dest).unwrap(), *s.body);
    assert_eq!(s.seen.lock().unwrap().len(), 2, "416, then the whole file");
}

#[tokio::test]
async fn cancelling_keeps_the_part_for_next_time() {
    let s = served(true);
    let url = serve(s.clone()).await;
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("model.gguf");
    let client = client();
    let err = fetch_verified(&client, &url, &dest, None, |_| {}, || true)
        .await
        .unwrap_err();
    assert!(err.to_string().contains("cancelled"));
    assert!(!dest.exists());
    assert!(part_of(&dest).exists());
}
