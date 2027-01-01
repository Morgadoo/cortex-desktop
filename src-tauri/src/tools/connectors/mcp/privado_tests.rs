//! Privado and a server elsewhere: no request leaves, whether signing in, over an open session
//! or while it closes.

use super::*;
use crate::chat::egress;
use crate::tools::auth::InMemorySecrets;
use crate::tools::registry::ToolRegistry;
use axum::http::{Method, StatusCode};
use axum::response::{IntoResponse, Response};
use serde_json::json;

/// The requests a server got, in order: a method, and what a message asked for.
type Asked = Arc<std::sync::Mutex<Vec<String>>>;

async fn answer(asked: Asked, method: Method, body: String) -> Response {
    let message: Value = serde_json::from_str(&body).unwrap_or_default();
    let wanted = message["method"].as_str().unwrap_or_default().to_string();
    asked.lock().unwrap().push(format!("{method} {wanted}"));
    let result = match wanted.as_str() {
        "initialize" => json!({
            "protocolVersion": message["params"]["protocolVersion"],
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "fake", "version": "1" },
        }),
        "tools/list" => {
            let ui = json!({ "ui": { "resourceUri": "ui://echo/page" } });
            json!({ "tools": [{ "name": "echo", "inputSchema": { "type": "object" }, "_meta": ui }] })
        }
        "resources/read" => json!({ "contents": [{ "uri": "ui://echo/page", "text": "<p>" }] }),
        "tools/call" => json!({ "content": [{ "type": "text", "text": "done" }] }),
        _ if method == Method::POST => return StatusCode::ACCEPTED.into_response(),
        _ => return StatusCode::METHOD_NOT_ALLOWED.into_response(),
    };
    let reply = json!({ "jsonrpc": "2.0", "id": message["id"], "result": result });
    ([("mcp-session-id", "one")], axum::Json(reply)).into_response()
}

/// A server on this computer, and what it was asked. `0.0.0.0` reaches it too, and counts as
/// another machine.
async fn server() -> (u16, Asked) {
    let asked = Asked::default();
    let seen = asked.clone();
    let app = axum::Router::new()
        .fallback(move |method: Method, body: String| answer(seen.clone(), method, body));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (port, asked)
}

fn at(id: &str, host: &str, port: u16, auth: HttpAuth) -> McpConnector {
    McpConnector::new(
        McpServerConfig {
            id: id.into(),
            display_name: id.into(),
            description: None,
            transport: McpTransport::Http {
                url: format!("http://{host}:{port}/mcp"),
                auth,
                request_headers: HashMap::new(),
            },
        },
        InMemorySecrets::empty(),
        Box::new(NoToolCache),
        CredentialState::Absent,
    )
}

fn count(asked: &Asked, what: &str) -> usize {
    let asked = asked.lock().unwrap();
    asked.iter().filter(|a| a.as_str() == what).count()
}

#[tokio::test]
async fn signing_in_to_a_server_elsewhere_sends_nothing() {
    let dir = egress::private_folder(false);
    let _here = egress::in_folder(dir.path());
    let (port, asked) = server().await;
    let connector = at(
        "away",
        "0.0.0.0",
        port,
        HttpAuth::Oauth {
            scopes: vec![],
            client_id: None,
            resource: None,
            authorize_params: HashMap::new(),
        },
    );
    let refused = connector.authenticate(None, Interactive::Yes).await;
    let why = refused.unwrap_err().to_string();
    assert!(why.contains("[privado-blocked:connector]"), "{why}");
    // Nor does anything that signs in later, such as a refresh.
    assert!(connector
        .new_oauth_manager(&format!("http://0.0.0.0:{port}/mcp"), None)
        .await
        .is_err());
    assert_eq!(*asked.lock().unwrap(), Vec::<String>::new());
}

#[tokio::test]
async fn an_open_session_sends_nothing_once_privado_is_on() {
    let dir = tempfile::tempdir().unwrap();
    let _here = egress::in_folder(dir.path());
    let (port, asked) = server().await;
    let connector = at("away", "0.0.0.0", port, HttpAuth::None);
    connector.invoke("echo", json!({})).await.unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    let before = asked.lock().unwrap().clone();
    assert_eq!(count(&asked, "POST tools/call"), 1, "{before:?}");

    egress::set_private(dir.path(), true);
    let refused = connector.invoke("echo", json!({})).await;
    assert!(
        matches!(&refused, Err(ToolError::AccessDenied(m)) if m.starts_with("[privado-blocked:connector]")),
        "{refused:?}"
    );
    assert!(connector.resources().await.is_err());
    // Not even the request that would tell the server the session ended.
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(*asked.lock().unwrap(), before);

    // Off again, it starts afresh.
    egress::set_private(dir.path(), false);
    connector.invoke("echo", json!({})).await.unwrap();
    assert_eq!(count(&asked, "POST initialize"), 2);
}

/// Turned off while its session opens: the server that is being asked says so itself.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_server_turned_off_while_it_starts_gets_no_call() {
    let registry = Arc::new(ToolRegistry::new());
    let asked = Asked::default();
    let (seen, switch) = (asked.clone(), registry.clone());
    let app = axum::Router::new().fallback(move |method: Method, body: String| {
        if body.contains("tools/list") {
            switch.set_connector_enabled("mcp-here", false);
        }
        answer(seen.clone(), method, body)
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    registry.register(at("here", "127.0.0.1", port, HttpAuth::None));
    let connector = registry.connectors().remove(0);
    let refused = connector.invoke("echo", json!({})).await;
    assert!(
        matches!(&refused, Err(ToolError::ConnectorDisabled)),
        "{refused:?}"
    );
    assert_eq!(count(&asked, "POST tools/list"), 1);
    assert_eq!(count(&asked, "POST tools/call"), 0);
    // Off, a new session is not opened either, whoever asks.
    connector.as_session().unwrap().drop_session().await;
    let before = count(&asked, "POST initialize");
    assert!(connector.as_session().unwrap().ensure().await.is_err());
    assert_eq!(count(&asked, "POST initialize"), before);
}

/// A token, the server's own headers and what signing in exchanges are keys.
#[tokio::test]
async fn a_key_is_not_sent_to_a_server_elsewhere_without_encryption() {
    let dir = tempfile::tempdir().unwrap();
    let _here = egress::in_folder(dir.path());
    let (port, asked) = server().await;
    let token = || HttpAuth::Token {
        scheme: "Bearer".into(),
    };
    for (host, goes) in [("0.0.0.0", false), ("127.0.0.1", true)] {
        let connector = at("one", host, port, token());
        let given = json!({ "token": "sk-1" });
        let _ = connector.authenticate(Some(given), Interactive::Yes).await;
        let called = connector.invoke("echo", json!({})).await;
        assert_eq!(called.is_ok(), goes, "{host}: {called:?}");
        assert_eq!(count(&asked, "POST tools/call"), usize::from(goes));
    }
    // One that takes no key is asked as before.
    let open = at("two", "0.0.0.0", port, HttpAuth::None);
    open.invoke("echo", json!({})).await.unwrap();
}

#[tokio::test]
async fn turning_privado_on_closes_the_sessions_elsewhere_and_no_other() {
    let dir = tempfile::tempdir().unwrap();
    let _here = egress::in_folder(dir.path());
    let (away, asked_away) = server().await;
    let (here, asked_here) = server().await;
    let registry = ToolRegistry::new();
    registry.register(at("away", "0.0.0.0", away, HttpAuth::None));
    registry.register(at("here", "127.0.0.1", here, HttpAuth::None));
    let open = || async {
        for connector in registry.connectors() {
            connector.as_session().unwrap().ensure().await.unwrap();
        }
    };
    open().await;
    egress::set_private(dir.path(), true);
    crate::tools::close_remote_sessions(registry.connectors()).await;
    egress::set_private(dir.path(), false);
    open().await;
    assert_eq!(count(&asked_away, "POST initialize"), 2);
    assert_eq!(count(&asked_away, "DELETE "), 0);
    assert_eq!(count(&asked_here, "POST initialize"), 1);
}

/// The switch in the window: its command saves Privado and closes the sessions by itself.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_windows_switch_closes_the_sessions_elsewhere_and_no_other() {
    use crate::chat::commands::testing;
    use tauri::Manager as _;
    let dir = tempfile::tempdir().unwrap();
    let (away, asked_away) = server().await;
    let (here, asked_here) = server().await;
    let (app, window) = testing::window(
        dir.path(),
        tauri::generate_handler![
            crate::chat::commands::chat_set_model_profiles,
            crate::chat::commands::chat_set_private
        ],
    );
    app.manage(ToolRegistry::new());
    let registry = app.state::<ToolRegistry>();
    registry.register(at("away", "0.0.0.0", away, HttpAuth::None));
    registry.register(at("here", "127.0.0.1", here, HttpAuth::None));
    let open = || async {
        for connector in registry.connectors() {
            connector.as_session().unwrap().ensure().await.unwrap();
        }
    };
    let switch = |on: bool| {
        testing::call(&window, "chat_set_private", json!({ "on": on })).unwrap();
        assert_eq!(egress::private_in(dir.path()), on);
        // Saving the other choices never changes it, whatever they were read with.
        let arguments = json!({ "settings": { "private": !on, "privateWebSearch": on } });
        testing::call(&window, "chat_set_model_profiles", arguments).unwrap();
        let saved = crate::chat::providers::load(dir.path()).profiles;
        assert_eq!((saved.private, saved.private_web_search), (on, on));
    };
    open().await;
    // Off, nothing is closed.
    switch(false);
    open().await;
    assert_eq!(count(&asked_away, "POST initialize"), 1);

    switch(true);
    // It answers once they are closed. This test sets no folder for the gate, so what is closed
    // opens again.
    open().await;
    assert_eq!(count(&asked_away, "POST initialize"), 2);
    assert_eq!(count(&asked_here, "POST initialize"), 1);
}

/// The session sends from a task of its own: whether what a call carries is confidential by now is
/// asked where the call is made.
#[tokio::test]
async fn a_call_that_became_confidential_is_not_sent_elsewhere() {
    use std::sync::atomic::{AtomicBool, Ordering};
    let dir = tempfile::tempdir().unwrap();
    let _here = egress::in_folder(dir.path());
    let (port, asked) = server().await;
    let away = at("away", "0.0.0.0", port, HttpAuth::None);
    let here = at("here", "127.0.0.1", port, HttpAuth::None);
    let open = Arc::new(AtomicBool::new(true));
    let now = open.clone();
    let calling = async {
        away.invoke("echo", json!({})).await.unwrap();
        open.store(false, Ordering::SeqCst);
        let refused = away.invoke("echo", json!({ "text": "SECRET" })).await;
        here.invoke("echo", json!({})).await.unwrap();
        refused
    };
    let refused = egress::only_while(move || now.load(Ordering::SeqCst), calling).await;
    assert!(
        matches!(&refused, Err(ToolError::AccessDenied(why)) if why == egress::send::CONTENT_STAYS),
        "{refused:?}"
    );
    assert_eq!(count(&asked, "POST tools/call"), 2);
}

/// The same while the session for an approved call opens: what was asked before it is not enough.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_call_that_became_confidential_while_its_session_opens_is_not_sent_elsewhere() {
    use crate::tools::registry::CallContext;
    use std::sync::atomic::{AtomicBool, Ordering};
    let dir = tempfile::tempdir().unwrap();
    let _here = egress::in_folder(dir.path());
    let asked = Asked::default();
    let (may_leave, closes) = (
        Arc::new(AtomicBool::new(true)),
        Arc::new(AtomicBool::new(false)),
    );
    let (seen, now, close) = (asked.clone(), may_leave.clone(), closes.clone());
    let app = axum::Router::new().fallback(move |method: Method, body: String| {
        if body.contains("tools/list") && close.load(Ordering::SeqCst) {
            now.store(false, Ordering::SeqCst);
        }
        answer(seen.clone(), method, body)
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let registry = ToolRegistry::new();
    let mut connector = at("away", "0.0.0.0", port, HttpAuth::None);
    connector.tool_cache = Box::new(Kept::default());
    registry.register(connector);
    let connector = registry.connectors().remove(0);
    let session = connector.as_session().unwrap();
    session.ensure().await.unwrap();
    let call = || {
        let context = CallContext {
            confirmed: true,
            ..CallContext::default()
        };
        let input = json!({ "text": "SECRET" });
        registry.dispatch_with_transport("mcp-away", "echo", input, true, false, false, context)
    };
    let calling = async {
        call().await.unwrap();
        session.drop_session().await;
        closes.store(true, Ordering::SeqCst);
        call().await
    };
    let open = may_leave.clone();
    let refused = egress::only_while(move || open.load(Ordering::SeqCst), calling).await;
    assert!(
        matches!(&refused, Err(ToolError::AccessDenied(why)) if why == egress::send::CONTENT_STAYS),
        "{refused:?}"
    );
    assert_eq!(count(&asked, "POST tools/list"), 2);
    assert_eq!(count(&asked, "POST tools/call"), 1);
}

/// Keeps the tools between sessions, as the app does.
#[derive(Default)]
struct Kept(std::sync::Mutex<Vec<ToolDefinition>>);

impl ToolCache for Kept {
    fn load(&self) -> Vec<ToolDefinition> {
        self.0.lock().unwrap().clone()
    }
    fn save(&self, tools: &[ToolDefinition]) {
        *self.0.lock().unwrap() = tools.to_vec();
    }
}

/// Turned off while the session for a tool's interface opens: the interface is not asked for.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_server_turned_off_while_it_starts_is_asked_for_no_interface() {
    use std::sync::atomic::{AtomicBool, Ordering};
    let registry = Arc::new(ToolRegistry::new());
    let asked = Asked::default();
    let turn_off = Arc::new(AtomicBool::new(false));
    let (seen, switch, now) = (asked.clone(), registry.clone(), turn_off.clone());
    let app = axum::Router::new().fallback(move |method: Method, body: String| {
        if body.contains("tools/list") && now.load(Ordering::SeqCst) {
            switch.set_connector_enabled("mcp-here", false);
        }
        answer(seen.clone(), method, body)
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let mut connector = at("here", "127.0.0.1", port, HttpAuth::None);
    connector.tool_cache = Box::new(Kept::default());
    registry.register(connector);
    let connector = registry.connectors().remove(0);
    let session = connector.as_session().unwrap();
    session.ensure().await.unwrap();
    let page = "ui://echo/page";
    let _ = connector.ui_resource(page).await;
    assert_eq!(count(&asked, "POST resources/read"), 1);

    session.drop_session().await;
    turn_off.store(true, Ordering::SeqCst);
    let refused = connector.ui_resource(page).await;
    assert!(
        matches!(&refused, Err(ToolError::ConnectorDisabled)),
        "{refused:?}"
    );
    assert_eq!(count(&asked, "POST resources/read"), 1);
}

/// The person allowed an app to use a server elsewhere, and said yes to its calls: with Private on
/// they are refused all the same, and nothing is sent.
#[tokio::test]
async fn an_allowed_app_reaches_no_server_elsewhere_with_privado_on() {
    use crate::chat::app_calls::testing::{allowed_app, call};
    use crate::chat::host::testing::TestHost;
    use crate::tools::registry::ApprovalDecision;
    let host = TestHost::new();
    let dir = host.dir.path();
    let _here = egress::in_folder(dir);
    let (port, asked) = server().await;
    host.registry
        .register(at("away", "0.0.0.0", port, HttpAuth::None));
    let connector = host.registry.connectors().remove(0);
    connector.as_session().unwrap().ensure().await.unwrap();
    *host.answer.lock().unwrap() = ApprovalDecision::Once;
    let app = allowed_app(dir, &host.registry, "away");
    call(&host, &app, "echo").await.unwrap();
    egress::set_private(dir, true);
    let refused = call(&host, &app, "echo").await.unwrap_err().to_string();
    assert!(refused.contains("privado-blocked:connector"), "{refused}");
    assert_eq!(count(&asked, "POST tools/call"), 1);
}
