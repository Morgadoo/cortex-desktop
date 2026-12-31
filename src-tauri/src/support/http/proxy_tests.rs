//! What is on this computer is never asked through the system's proxy. The proxy comes from the
//! environment, so the requests are made by a program of their own.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

const WAIT: Duration = Duration::from_secs(5);

async fn counting() -> (u16, Arc<AtomicUsize>) {
    let asked = Arc::new(AtomicUsize::new(0));
    let seen = asked.clone();
    let app = axum::Router::new().fallback(move || async move {
        seen.fetch_add(1, Ordering::SeqCst);
        "ok"
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (port, asked)
}

#[tokio::test(flavor = "multi_thread")]
async fn this_computer_is_never_asked_through_the_systems_proxy() {
    let (server, direct) = counting().await;
    let (proxy, through) = counting().await;
    let name = format!("{}::asks_each", module_path!().split_once("::").unwrap().1);
    let run = tokio::task::spawn_blocking(move || {
        std::process::Command::new(std::env::current_exe().unwrap())
            .args([name.as_str(), "--exact", "--ignored", "--test-threads=1"])
            .env("CORTEX_TEST_SERVER", server.to_string())
            .env("HTTP_PROXY", format!("http://127.0.0.1:{proxy}"))
            .env("http_proxy", format!("http://127.0.0.1:{proxy}"))
            .env_remove("NO_PROXY")
            .env_remove("no_proxy")
            .output()
            .unwrap()
    })
    .await
    .unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stdout)
    );
    // The one address that is not on this computer shows that the proxy was in use.
    assert_eq!(through.load(Ordering::SeqCst), 1);
    assert_eq!(direct.load(Ordering::SeqCst), 10);
}

#[tokio::test]
#[ignore = "run by this_computer_is_never_asked_through_the_systems_proxy"]
async fn asks_each() {
    let port = std::env::var("CORTEX_TEST_SERVER").unwrap();
    for host in ["127.0.0.1", "localhost"] {
        let url = format!("http://{host}:{port}/");
        for client in [
            super::client(&url, WAIT),
            super::direct_client(&url, WAIT),
            super::loopback_client(WAIT),
            super::browser_client(&url, WAIT, super::same_origin()),
            super::model_client(&url),
        ] {
            assert!(client.unwrap().get(&url).send().await.is_ok());
        }
    }
    let url = format!("http://0.0.0.0:{port}/");
    assert!(super::client(&url, WAIT)
        .unwrap()
        .get(&url)
        .send()
        .await
        .is_ok());
}
