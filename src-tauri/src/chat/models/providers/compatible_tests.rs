use super::*;
use axum::http::{Method, StatusCode};
use axum::response::{IntoResponse, Redirect};
use tokio::net::TcpListener;
use tokio::sync::mpsc;

#[test]
fn compatible_addresses_are_explicit_and_unambiguous() {
    for base in [
        "https://models.example.org",
        "https://models.example.org:8443/team%20space/v1",
        "http://localhost:9000",
        "http://127.0.0.2/v1/",
        "http://[::1]:8080/api",
    ] {
        assert!(valid_compatible_address(base), "{base:?}");
    }
    for base in [
        "",
        "   ",
        "models.example.org",
        "https://",
        "https:example.org",
        "https:///example.org",
        "https://example.org:65536",
        "https://user:pass@example.org",
        "https://user@example.org",
        "https://@example.org",
        "https://example.org?",
        "https://example.org/v1?key=value",
        "https://example.org/#",
        "https://example.org/#fragment",
        "https://example.org\\@other.example.org",
        "https://exam\nple.org",
        "https://example.org/a b",
        "https://example.org/\u{202e}path",
        "http://example.org",
        "http://localhost.example.org",
        "http://127.0.0.1.example.org",
        "http://192.168.1.1",
        "http://[::]",
        "ftp://localhost",
        "file:///path",
    ] {
        assert!(!valid_compatible_address(base), "{base:?}");
    }
}

/// Record every request, even a redirect, a retry or a request to an unexpected path.
async fn server() -> (String, mpsc::UnboundedReceiver<String>) {
    let (sent, received) = mpsc::unbounded_channel();
    let app = axum::Router::new().fallback(move |request: axum::extract::Request| async move {
        let path = request.uri().to_string();
        sent.send(path.clone()).unwrap();
        assert_eq!(request.method(), Method::GET);
        assert_eq!(request.headers()["authorization"], "Bearer fresh");
        match path.as_str() {
            "/team/v1/models" | "/team/models" => {
                r#"{"data":[{"id":"a/b"},{"id":""},{"id":"a/b"},{"id":"c"}]}"#.into_response()
            }
            "/unauthorized/models" => (StatusCode::UNAUTHORIZED, "private").into_response(),
            "/forbidden/models" => (StatusCode::FORBIDDEN, "private").into_response(),
            "/redirect/models" => Redirect::temporary("/team/models").into_response(),
            "/malformed/models" => "private".into_response(),
            "/wrong-type/models" => r#"{"data":[{"id":42}]}"#.into_response(),
            "/empty/models" => r#"{"data":[]}"#.into_response(),
            "/unusable/models" => r#"{"data":[{"id":" "},{"id":"a\nb"}]}"#.into_response(),
            _ => (StatusCode::INTERNAL_SERVER_ERROR, "private").into_response(),
        }
    });
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (base, received)
}

#[tokio::test]
async fn compatible_check_never_borrows_a_key_or_falls_back_to_the_saved_server() {
    let dir = egress::private_folder(true);
    let (saved, prior_requests) = server().await;
    let mut file = load(dir.path());
    let provider = file.providers.entry("openai".into()).or_default();
    provider.base_url = Some(saved.clone());
    provider.has_key = true;
    save(dir.path(), &file).unwrap();
    for (base, key, code) in [
        ("", "fresh", "invalid-address"),
        (saved.as_str(), " \t", "empty"),
        (
            "https://gateway.example.org/v1",
            "fresh",
            "[privado-blocked:model]",
        ),
    ] {
        assert_eq!(
            check_compatible_server(dir.path(), base, key)
                .await
                .unwrap_err()
                .to_string(),
            code
        );
    }
    let (base, mut requests) = server().await;
    for path in ["team/v1/", "team"] {
        let offered = check_compatible_server(dir.path(), &format!("{base}/{path}"), " fresh ")
            .await
            .unwrap();
        assert_eq!(offered.models, ["a/b", "c"]);
    }
    assert_eq!(requests.try_recv().unwrap(), "/team/v1/models");
    assert_eq!(requests.try_recv().unwrap(), "/team/models");
    let refused = check_compatible_server(dir.path(), &format!("{base}/forbidden"), "fresh").await;
    assert_eq!(refused.unwrap_err().to_string(), "refused");
    assert_eq!(requests.try_recv().unwrap(), "/forbidden/models");
    assert!(requests.is_empty());
    assert!(prior_requests.is_empty());
    assert_eq!(load(dir.path()), file);
}

#[tokio::test]
async fn compatible_failures_are_safe_and_never_redirect_or_retry() {
    let dir = tempfile::tempdir().unwrap();
    let (base, mut requests) = server().await;
    for (path, code) in [
        ("unauthorized", "refused"),
        ("forbidden", "refused"),
        ("redirect", "failed"),
        ("broken", "failed"),
        ("malformed", "failed"),
        ("wrong-type", "failed"),
        ("empty", "no-models"),
        ("unusable", "no-models"),
    ] {
        let error = check_compatible_server(dir.path(), &format!("{base}/{path}"), "fresh")
            .await
            .unwrap_err()
            .to_string();
        assert_eq!(error, code, "{path}");
        assert_eq!(requests.try_recv().unwrap(), format!("/{path}/models"));
        assert!(requests.is_empty());
    }
    assert!(!file_path(dir.path()).exists());
}

#[tokio::test(start_paused = true)]
async fn compatible_check_times_out_when_the_server_never_replies() {
    let dir = tempfile::tempdir().unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let start = tokio::time::Instant::now();
    let error = check_compatible_server(dir.path(), &base, "fresh")
        .await
        .unwrap_err()
        .to_string();
    assert_eq!(error, "unreachable");
    assert!(start.elapsed() >= DISCOVERY_TIMEOUT);
}
