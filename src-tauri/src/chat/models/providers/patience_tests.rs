//! How long a model call waits: a limit on reaching the service and none on its reply, and the
//! `Retry-After` of a real answer read by those who wait (R2.43).

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::http::StatusCode;
use axum::response::IntoResponse;
use rig_core::completion::CompletionRequest;

use super::*;
use crate::support::http::CONNECT_LIMIT;

fn model(base_url: String) -> DynModel<Completion> {
    let key = Key::new("test-key", &base_url);
    let settings = ProviderSettings {
        base_url: Some(base_url),
        ..Default::default()
    };
    connect("openai/gpt-5.5", &settings, key, egress::only_here()).unwrap()
}

fn request() -> CompletionRequest {
    CompletionRequest::new("Hello")
}

/// A service that answers every call with `answer`, its address and how often it was called.
async fn service<F>(answer: F) -> (String, Arc<AtomicUsize>)
where
    F: Fn(usize) -> axum::response::Response + Clone + Send + Sync + 'static,
{
    let seen = Arc::new(AtomicUsize::new(0));
    let count = seen.clone();
    let app = axum::Router::new().fallback(move || {
        let call = count.fetch_add(1, Ordering::SeqCst);
        let answer = answer.clone();
        async move { answer(call) }
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}/v1", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (base, seen)
}

#[tokio::test]
async fn a_service_that_never_finishes_the_greeting_is_given_up_on() {
    // Takes the connection and says nothing, so the TLS greeting never ends.
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("https://{}/v1", listener.local_addr().unwrap());
    tokio::spawn(async move {
        let mut held = Vec::new();
        while let Ok((socket, _)) = listener.accept().await {
            held.push(socket);
        }
    });
    let call = model(base);
    let ended = tokio::time::timeout(CONNECT_LIMIT * 4, call.call(request())).await;
    assert!(ended.expect("the connection was waited for").is_err());
}

#[tokio::test]
async fn a_reply_slower_than_the_connection_limit_is_not_cut() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}/v1", listener.local_addr().unwrap());
    let app = axum::Router::new().fallback(|| async {
        // A model thinking, or a local server loading it.
        tokio::time::sleep(CONNECT_LIMIT * 2).await;
        (StatusCode::BAD_REQUEST, "slow but heard").into_response()
    });
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let started = Instant::now();
    let error = model(base).call(request()).await.unwrap_err();
    assert!(started.elapsed() >= CONNECT_LIMIT * 2);
    assert!(error.to_string().contains("slow but heard"), "{error}");
}

#[tokio::test]
async fn the_wait_a_refusal_asks_for_is_read_from_the_answer() {
    let (base, _) = service(|_| {
        let headers = [("retry-after", "17")];
        (StatusCode::TOO_MANY_REQUESTS, headers, "slow down").into_response()
    })
    .await;
    let mut stream = model(base).stream(request()).unwrap();
    while futures::StreamExt::next(&mut stream).await.is_some() {}
    let error = stream.finish().await.unwrap_err();
    let asked = error.report().retry_after(std::time::SystemTime::now());
    assert_eq!(asked, Some(Duration::from_secs(17)), "{error}");
}

/// Runs an errand against a service whose first answer asks for `after` seconds.
async fn errand_refused_once(after: &'static str) -> (Result<String, ChatError>, usize, Duration) {
    let (base, seen) = service(move |_| {
        let headers = [("retry-after", after)];
        (StatusCode::SERVICE_UNAVAILABLE, headers, "busy").into_response()
    })
    .await;
    let dir = tempfile::tempdir().unwrap();
    let mut file = ProvidersFile::default();
    // A server of the person's own needs no key.
    file.providers
        .entry("llamacpp".into())
        .or_default()
        .base_url = Some(base);
    save(dir.path(), &file).unwrap();
    let started = Instant::now();
    let answer =
        crate::chat::models::connect::ask_text(dir.path(), "llamacpp/test-model", request(), 30)
            .await;
    (answer, seen.load(Ordering::SeqCst), started.elapsed())
}

#[tokio::test]
async fn an_errand_tries_again_no_sooner_than_asked() {
    let (answer, calls, took) = errand_refused_once("4").await;
    assert!(answer.is_err());
    assert_eq!(calls, 2);
    assert!(took >= Duration::from_secs(4), "{took:?}");
}

#[tokio::test]
async fn an_errand_does_not_call_again_a_service_that_asks_for_too_long() {
    let (answer, calls, took) = errand_refused_once("3600").await;
    assert!(answer.is_err());
    assert_eq!(calls, 1);
    assert!(took < Duration::from_secs(4), "{took:?}");
}
