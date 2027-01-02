//! A connection that goes away around a call (change `approvals-cover-what-runs`): what may have
//! reached the server is not sent again, and what did not is.

use super::*;
use crate::tools::auth::InMemorySecrets;
use crate::tools::registry::{CallContext, ToolRegistry};
use axum::http::Method;
use axum::response::{IntoResponse, Response};
use serde_json::json;
use std::sync::atomic::{AtomicUsize, Ordering};

/// What happens instead of the answer to a call.
#[derive(Clone, Copy, PartialEq)]
enum Fails {
    No,
    /// The connection is dropped.
    Cut,
    /// Nothing comes for longer than a call waits.
    Late,
}

/// Answers as a server does, counting the calls.
fn answer(called: &AtomicUsize, fails: Fails, reads: bool, method: Method, body: &str) -> Response {
    let message: Value = serde_json::from_str(body).unwrap_or_default();
    let result = match message["method"].as_str().unwrap_or_default() {
        "initialize" => json!({
            "protocolVersion": message["params"]["protocolVersion"],
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "fake", "version": "1" },
        }),
        "tools/list" => json!({ "tools": [{
            "name": "post", "inputSchema": { "type": "object" },
            "annotations": { "readOnlyHint": reads },
        }] }),
        "tools/call" => {
            called.fetch_add(1, Ordering::SeqCst);
            if fails == Fails::Cut {
                let gone = std::io::Error::other("gone");
                let body = futures::stream::iter([Err::<Vec<u8>, _>(gone)]);
                let body = axum::body::Body::from_stream(body);
                return ([("content-type", "application/json")], body).into_response();
            }
            json!({ "content": [{ "type": "text", "text": "done" }] })
        }
        _ if method == Method::POST => return axum::http::StatusCode::ACCEPTED.into_response(),
        _ => return axum::http::StatusCode::METHOD_NOT_ALLOWED.into_response(),
    };
    let reply = json!({ "jsonrpc": "2.0", "id": message["id"], "result": result });
    ([("mcp-session-id", "one")], axum::Json(reply)).into_response()
}

type Running = (u16, Arc<AtomicUsize>, tokio::runtime::Runtime);

fn listener() -> std::net::TcpListener {
    std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap()
}

/// A server on `listener` in a runtime of its own, which takes its connections with it. The caller
/// can keep the port with a clone, so that no other test gets it in between.
fn server(listener: std::net::TcpListener, fails: Fails, reads: bool) -> Running {
    let called = Arc::new(AtomicUsize::new(0));
    let seen = called.clone();
    let app = axum::Router::new().fallback(move |method: Method, body: String| {
        let seen = seen.clone();
        async move {
            let answer = answer(&seen, fails, reads, method, &body);
            if fails == Fails::Late && body.contains("tools/call") {
                tokio::time::sleep(Duration::from_secs(60)).await;
            }
            answer
        }
    });
    listener.set_nonblocking(true).unwrap();
    let port = listener.local_addr().unwrap().port();
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .unwrap();
    runtime.spawn(async move {
        let listener = tokio::net::TcpListener::from_std(listener).unwrap();
        axum::serve(listener, app).await.unwrap()
    });
    (port, called, runtime)
}

fn connector(port: u16, waits: Duration) -> McpConnector {
    let config = McpServerConfig {
        id: "notes".into(),
        display_name: "Notes".into(),
        description: None,
        transport: McpTransport::Http {
            url: format!("http://127.0.0.1:{port}/mcp"),
            auth: HttpAuth::None,
            request_headers: HashMap::new(),
        },
    };
    let secrets = InMemorySecrets::empty();
    McpConnector::with_call_timeout(config, secrets, waits)
}

fn registry(port: u16, waits: Duration) -> ToolRegistry {
    let registry = ToolRegistry::new();
    registry.register(connector(port, waits));
    registry
}

/// Calls the tool in a session that is open already, as a chat that was offered it does.
async fn post(registry: &ToolRegistry) -> Result<Value, ToolError> {
    registry
        .connect_attempt("mcp-notes", None, Interactive::No, None)
        .await
        .unwrap();
    again(registry).await
}

/// The call alone, which the person approved.
async fn again(registry: &ToolRegistry) -> Result<Value, ToolError> {
    let context = CallContext {
        confirmed: true,
        ..CallContext::default()
    };
    registry
        .dispatch_with_transport("mcp-notes", "post", json!({}), true, false, false, context)
        .await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_call_whose_answer_was_lost_is_sent_once() {
    let waits = Duration::from_secs(20);
    for (fails, waits) in [
        (Fails::Cut, waits),
        (Fails::Late, Duration::from_millis(500)),
    ] {
        // Sent again only when it reads, by the word of a server that the app vouches for.
        for (vetted, reads, calls) in [
            (false, false, 1),
            (false, true, 1),
            (true, false, 1),
            (true, true, 2),
        ] {
            let (port, called, running) = server(listener(), fails, reads);
            let mut connector = connector(port, waits);
            connector.catalog = vetted;
            let registry = ToolRegistry::new();
            registry.register(connector);
            let result = post(&registry).await;
            let said = format!("vetted {vetted}, reads {reads}: {result:?}");
            assert_eq!(called.load(Ordering::SeqCst), calls, "{said}");
            assert!(matches!(result, Err(ToolError::Lost(_))), "{result:?}");
            running.shutdown_background();
        }
    }
}

/// Part of the call can be with the program already when its pipe breaks.
#[test]
fn a_broken_pipe_does_not_say_that_nothing_arrived() {
    use rmcp::transport::DynamicTransportError;
    use std::io::{Error, ErrorKind};
    let connector = connector(1, Duration::from_secs(1));
    let failure = |kind: ErrorKind| {
        let error = Box::new(Error::from(kind));
        let error = DynamicTransportError::from_parts("fake", std::any::TypeId::of::<()>(), error);
        connector.describe_call_failure(ServiceError::TransportSend(error))
    };
    let broken = failure(ErrorKind::BrokenPipe);
    assert!(matches!(broken, ToolError::Lost(_)), "{broken:?}");
    let refused = failure(ErrorKind::ConnectionRefused);
    assert!(matches!(refused, ToolError::Unreachable(_)), "{refused:?}");
}

/// Stops the server and waits until its connections are gone.
async fn stop(running: tokio::runtime::Runtime) {
    let stop = move || running.shutdown_timeout(Duration::from_secs(5));
    tokio::task::spawn_blocking(stop).await.unwrap();
}

/// Waits until nothing listens on `port`. A program that another test is starting holds a copy of
/// every open socket for a moment, and the system still takes connections for it.
async fn closed(port: u16) {
    for _ in 0..500 {
        let tried = tokio::net::TcpStream::connect(("127.0.0.1", port)).await;
        if tried.is_err_and(|e| e.kind() == std::io::ErrorKind::ConnectionRefused) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("port {port} is still open");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_that_was_started_again_gets_the_call_once() {
    let kept = listener();
    let (port, first, running) = server(kept.try_clone().unwrap(), Fails::No, false);
    let registry = registry(port, Duration::from_secs(20));
    assert!(post(&registry).await.is_ok());
    stop(running).await;
    let (_, second, running) = server(kept, Fails::No, false);
    let result = again(&registry).await;
    assert!(result.is_ok(), "{result:?}");
    let calls = [first, second].map(|called| called.load(Ordering::SeqCst));
    assert_eq!(calls, [1, 1]);
    // Nothing was sent to one that is not there.
    stop(running).await;
    closed(port).await;
    let down = again(&registry).await;
    assert!(matches!(down, Err(ToolError::Unreachable(_))), "{down:?}");
}

/// Nobody can open another session between the look at the tools and the call.
#[tokio::test(flavor = "multi_thread")]
async fn the_session_that_was_looked_at_is_the_one_that_is_called() {
    let (port, called, running) = server(listener(), Fails::No, false);
    let connector = connector(port, Duration::from_secs(20));
    let looks = || {
        assert_eq!(connector.tools().len(), 1);
        assert!(connector.client.try_lock().is_err());
        Ok(())
    };
    let done = connector.invoke_admitted("post", json!({}), &looks).await;
    assert!(done.is_ok(), "{done:?}");
    let refuses = || Err(ToolError::AccessDenied("changed".into()));
    let refused = connector.invoke_admitted("post", json!({}), &refuses).await;
    assert!(refused.is_err());
    assert_eq!(called.load(Ordering::SeqCst), 1);
    running.shutdown_background();
}
