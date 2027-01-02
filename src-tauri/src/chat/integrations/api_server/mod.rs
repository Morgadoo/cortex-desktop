//! A local, OpenAI-compatible API, as Osaurus offers: scripts, editors and other apps on this
//! computer can use the models set up here (any provider, keys stay in the keychain) through the
//! usual `/v1/chat/completions` and `/v1/models` endpoints.
//!
//! It also starts scheduled tasks from outside, as OpenBot's webhook routines: `GET /v1/tasks`
//! lists them and `POST /v1/tasks/{id}/run` runs one now, with optional `input` added to its
//! prompt (a script, a cron job or another tool on this computer can trigger it).
//!
//! Agents answer as models too (`agent/<id>` in `/v1/models`): with their instructions, notebook
//! and model, without tools. Anthropic-style clients can use `POST /v1/messages` (plain or
//! streamed). Recent requests are listed in Settings (time, endpoint, model, status, duration).
//!
//! It is also an MCP server (`POST /mcp`, Streamable HTTP answered as JSON), as Onyx and Osaurus
//! are: an editor or a coding agent on this computer can search your libraries, ask a model or an
//! agent, and list or start scheduled tasks, with the same key.
//!
//! Clients made for other servers work too: OpenAI's Responses API (`POST /v1/responses`) and
//! Ollama's (`/api/tags`, `/api/chat`, `/api/generate`, `/api/version`; streamed as NDJSON by
//! default, as Ollama does), with the same key.
//!
//! Off by default. When on, it listens on 127.0.0.1 only and every request needs the bearer
//! token shown in Settings (kept in the keychain as `api-server`). It sends no CORS headers, so
//! web pages cannot call it.

use crate::support::settings_file::SettingsFile;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use axum::body::{to_bytes, Body};
use axum::extract::{Path as UrlPath, Request, State};
use axum::http::{HeaderMap, StatusCode};
use axum::middleware::{from_fn_with_state, Next};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use rig_core::completion::message::Message;
use rig_core::completion::CompletionRequest;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::{AppHandle, Manager};

use crate::chat::store::write_json;

pub const SECRET: &str = "api-server";
pub const DEFAULT_PORT: u16 = 8484;
/// The largest body of a request, as axum's extractors have it.
const MAX_BODY: usize = 2 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", default)]
pub struct ApiServerSettings {
    pub enabled: bool,
    pub port: u16,
    /// Whether `search_libraries` returns confidential libraries' passages. Off: a client on this
    /// computer may hand them on to a model in the cloud, which R5.10 forbids (design D8 of
    /// vector-store-privacy).
    pub confidential_libraries: bool,
}

impl Default for ApiServerSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            port: DEFAULT_PORT,
            confidential_libraries: false,
        }
    }
}

const API_SERVER_FILE: SettingsFile<ApiServerSettings> =
    SettingsFile::sealed("chat/api-server.json");

fn settings_path(config_dir: &Path) -> PathBuf {
    API_SERVER_FILE.path(config_dir)
}

pub(crate) fn load(config_dir: &Path) -> ApiServerSettings {
    API_SERVER_FILE.load(config_dir)
}

pub(crate) fn save(config_dir: &Path, settings: &ApiServerSettings) -> Result<(), String> {
    if settings.port < 1024 {
        return Err("Choose a port from 1024 up.".into());
    }
    write_json(&settings_path(config_dir), settings).map_err(String::from)
}

fn secrets() -> Result<crate::tools::auth::Secrets, String> {
    crate::chat::secrets::local().map_err(String::from)
}

/// The token requests must carry, created on first use.
pub async fn token(regenerate: bool) -> Result<String, String> {
    let secrets = secrets()?;
    if !regenerate {
        if let Some(existing) = secrets.load(SECRET).await?.filter(|t| !t.is_empty()) {
            return Ok(existing);
        }
    }
    let fresh = format!(
        "cortex-{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    );
    secrets.store(SECRET, &fresh).await?;
    Ok(fresh)
}

/// The running server, if any: stopping it is sending on this channel.
#[derive(Default)]
pub struct ApiServer {
    stop: Mutex<Option<tokio::sync::oneshot::Sender<()>>>,
    status: Mutex<Status>,
    /// The latest requests, newest first, for the log in Settings.
    log: RequestLog,
}

/// The latest requests, newest first.
type RequestLog = Arc<Mutex<std::collections::VecDeque<LogEntry>>>;

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub running: bool,
    pub address: Option<String>,
    pub error: Option<String>,
}

impl ApiServer {
    pub(crate) fn status(&self) -> Status {
        self.status.lock().map(|s| s.clone()).unwrap_or_default()
    }

    fn set(&self, status: Status) {
        if let Ok(mut s) = self.status.lock() {
            *s = status;
        }
    }

    fn stop(&self) {
        if let Some(stop) = self.stop.lock().ok().and_then(|mut s| s.take()) {
            let _ = stop.send(());
        }
    }
}

/// Starts, restarts or stops the server to match the saved settings.
pub(crate) async fn apply(app: &AppHandle) -> Status {
    let Some(server) = app.try_state::<ApiServer>() else {
        return Status::default();
    };
    server.stop();
    let Ok(config_dir) = crate::settings::get_config_dir(app) else {
        return Status::default();
    };
    let settings = load(&config_dir);
    if !settings.enabled {
        server.set(Status::default());
        return server.status();
    }
    let token = match token(false).await {
        Ok(t) => t,
        Err(e) => {
            server.set(Status {
                running: false,
                address: None,
                error: Some(e),
            });
            return server.status();
        }
    };
    let address = format!("127.0.0.1:{}", settings.port);
    let listener = match tokio::net::TcpListener::bind(&address).await {
        Ok(l) => l,
        Err(e) => {
            server.set(Status {
                running: false,
                address: None,
                error: Some(format!("Port {} is not free ({e}).", settings.port)),
            });
            return server.status();
        }
    };
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    if let Ok(mut s) = server.stop.lock() {
        *s = Some(stop);
    }
    let router = router(Ctx {
        config_dir,
        token: Arc::new(token),
        app: app.clone(),
        log: server.log.clone(),
    });
    tauri::async_runtime::spawn(async move {
        let _ = axum::serve(listener, router)
            .with_graceful_shutdown(async move {
                let _ = stopped.await;
            })
            .await;
    });
    server.set(Status {
        running: true,
        address: Some(format!("http://{address}/v1")),
        error: None,
    });
    log::info!("local API listening on {address}");
    server.status()
}

#[derive(Clone)]
struct Ctx {
    config_dir: PathBuf,
    token: Arc<String>,
    app: AppHandle,
    log: RequestLog,
}

/// One request, for the log in Settings.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogEntry {
    pub at: chrono::DateTime<chrono::Utc>,
    pub endpoint: String,
    pub model: String,
    pub status: u16,
    pub ms: u64,
}

/// Requests kept in the log.
const LOG_SIZE: usize = 100;

fn record(
    log: &RequestLog,
    endpoint: &str,
    model: &str,
    status: StatusCode,
    started: std::time::Instant,
) {
    if let Ok(mut log) = log.lock() {
        log.push_front(LogEntry {
            at: chrono::Utc::now(),
            endpoint: endpoint.into(),
            model: model.into(),
            status: status.as_u16(),
            ms: started.elapsed().as_millis() as u64,
        });
        log.truncate(LOG_SIZE);
    }
}

/// The latest requests, newest first.
pub(crate) fn recent(server: &ApiServer) -> Vec<LogEntry> {
    server
        .log
        .lock()
        .map(|l| l.iter().cloned().collect())
        .unwrap_or_default()
}

/// Lets a request through to `routes` only with the token, which is asked for before anything of
/// the body is read, and with a body that is not too large.
fn guarded<S: Clone + Send + Sync + 'static>(
    routes: Router<S>,
    token: Arc<String>,
    log: RequestLog,
) -> Router<S> {
    routes.route_layer(from_fn_with_state((token, log), admit))
}

async fn admit(
    State((token, log)): State<(Arc<String>, RequestLog)>,
    request: Request,
    next: Next,
) -> Response {
    let started = std::time::Instant::now();
    let path = request.uri().path();
    let endpoint = path.strip_prefix("/v1").unwrap_or(path);
    let endpoint = crate::support::text::clip(endpoint.trim_start_matches('/'), 60);
    let (status, why) = if authorized(request.headers(), &token) {
        let (head, body) = request.into_parts();
        match to_bytes(body, MAX_BODY).await {
            Ok(body) => return next.run(Request::from_parts(head, Body::from(body))).await,
            Err(e) if e.to_string() == "length limit exceeded" => {
                let why = "The body is larger than 2 MB.";
                (StatusCode::PAYLOAD_TOO_LARGE, why)
            }
            Err(_) => (StatusCode::BAD_REQUEST, "The body did not arrive whole."),
        }
    } else {
        let why = "Missing or wrong key (a bearer token or x-api-key).";
        (StatusCode::UNAUTHORIZED, why)
    };
    record(&log, &endpoint, "", status, started);
    match &*endpoint {
        "messages" => anthropic_error(status, why),
        ollama if ollama.starts_with("api/") => ollama_error(status, why),
        _ => error(status, why),
    }
}

fn router(ctx: Ctx) -> Router {
    let (token, log) = (ctx.token.clone(), ctx.log.clone());
    let routes = Router::new()
        .route("/v1/models", get(models))
        .route("/v1/chat/completions", post(chat))
        .route("/v1/messages", post(messages))
        .route("/mcp", post(mcp).get(mcp_no_stream))
        .route("/v1/tasks", get(list_tasks))
        .route("/v1/tasks/{id}/run", post(run_task))
        .route("/v1/responses", post(responses))
        .route("/api/version", get(ollama_version))
        .route("/api/tags", get(ollama_tags))
        .route("/api/chat", post(ollama_chat))
        .route("/api/generate", post(ollama_generate));
    guarded(routes, token, log).with_state(ctx)
}

fn error(status: StatusCode, message: &str) -> Response {
    (
        status,
        Json(json!({ "error": { "message": message, "type": "invalid_request_error" } })),
    )
        .into_response()
}

/// Compares in time that does not depend on where the strings differ.
fn same(a: &str, b: &str) -> bool {
    a.len() == b.len()
        && a.bytes()
            .zip(b.bytes())
            .fold(0u8, |acc, (x, y)| acc | (x ^ y))
            == 0
}

/// The bearer token, or (as Anthropic clients send it) the `x-api-key` header.
fn authorized(headers: &HeaderMap, token: &str) -> bool {
    let bearer = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "));
    let api_key = headers.get("x-api-key").and_then(|v| v.to_str().ok());
    bearer
        .or(api_key)
        .is_some_and(|given| same(given.trim(), token))
}

/// An agent called as a model: `agent/<id>`.
const AGENT_PREFIX: &str = "agent/";

/// The status to answer with when the model behind a request failed: a busy or rate-limited
/// model is 429 (so clients wait and retry), anything else 502.
fn upstream_status(error: &str) -> StatusCode {
    if error.contains("429") || error.contains("rate limit") || error.contains("is busy") {
        StatusCode::TOO_MANY_REQUESTS
    } else {
        StatusCode::BAD_GATEWAY
    }
}

async fn models(State(ctx): State<Ctx>) -> Response {
    let file = crate::chat::providers::load(&ctx.config_dir);
    let data: Vec<Value> = crate::chat::providers::models(&file)
        .await
        .into_iter()
        .map(|m| json!({ "id": m.reference, "object": "model", "owned_by": m.vendor, "name": m.name }))
        .chain(crate::chat::local_models::root().map(|r| crate::chat::local_models::models(&r)).unwrap_or_default().into_iter().map(|m| json!({ "id": m.reference, "object": "model", "owned_by": "cortex-built-in", "name": m.name })))
        .chain(crate::chat::agents::load(&ctx.config_dir).into_iter().map(|a| json!({ "id": format!("{AGENT_PREFIX}{}", a.id), "object": "model", "owned_by": "cortex-agent", "name": a.name })))
        .collect();
    Json(json!({ "object": "list", "data": data })).into_response()
}

async fn list_tasks(State(ctx): State<Ctx>) -> Response {
    let data: Vec<Value> = crate::chat::tasks::load(&ctx.config_dir)
        .into_iter()
        .map(|t| json!({ "id": t.id, "title": t.title, "enabled": t.enabled, "schedule": crate::chat::tasks::describe(&t.frequency), "lastRun": t.last_run, "lastStatus": t.last_status }))
        .collect();
    Json(json!({ "object": "list", "data": data })).into_response()
}

#[derive(Debug, Default, Deserialize)]
struct RunBody {
    /// Added to the task's prompt for this run (what the event was about).
    #[serde(default)]
    input: String,
}

/// Runs a scheduled task now, like a webhook routine; its result arrives as a new conversation.
async fn run_task(
    State(ctx): State<Ctx>,
    UrlPath(id): UrlPath<String>,
    body: Option<Json<RunBody>>,
) -> Response {
    let Some(mut task) = crate::chat::tasks::load(&ctx.config_dir)
        .into_iter()
        .find(|t| t.id == id)
    else {
        return error(
            StatusCode::NOT_FOUND,
            "No task with that id; list them at /v1/tasks.",
        );
    };
    let input: String = body
        .map(|b| b.0.input)
        .unwrap_or_default()
        .chars()
        .take(20_000)
        .collect();
    if !input.trim().is_empty() {
        task.add_input(input.trim());
    }
    crate::chat::tasks::record(
        &ctx.config_dir,
        &task.id,
        task.last_conversation.as_deref().unwrap_or_default(),
        crate::chat::tasks::TaskStatus::Running,
    );
    let app = ctx.app.clone();
    let title = task.title.clone();
    tauri::async_runtime::spawn(async move {
        crate::chat::engine::run_task(app, task, cortex_artifacts::RunTrigger::Api).await
    });
    (
        StatusCode::ACCEPTED,
        Json(json!({ "started": true, "task": title })),
    )
        .into_response()
}

#[derive(Debug, Deserialize)]
pub struct ChatBody {
    pub model: String,
    pub messages: Vec<Value>,
    #[serde(default)]
    pub temperature: Option<f64>,
    #[serde(default, alias = "max_completion_tokens")]
    pub max_tokens: Option<u64>,
    #[serde(default)]
    pub stream: bool,
}

/// The text of a message's `content`: a string, or an array of `{type: "text", text}` parts.
fn content_text(content: &Value) -> String {
    match content {
        Value::String(s) => s.clone(),
        Value::Array(parts) => parts
            .iter()
            .filter_map(|p| p.get("text").and_then(Value::as_str))
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    }
}

/// The request for an OpenAI-style body: system messages become the preamble, the last user
/// message the prompt, the rest the history.
pub(in crate::chat::integrations) fn request_of(
    body: &ChatBody,
) -> Result<CompletionRequest, String> {
    let mut system: Vec<String> = Vec::new();
    let mut turns: Vec<Message> = Vec::new();
    for m in &body.messages {
        let text = content_text(m.get("content").unwrap_or(&Value::Null));
        match m.get("role").and_then(Value::as_str).unwrap_or_default() {
            "system" | "developer" => system.push(text),
            "user" => turns.push(Message::user(text)),
            "assistant" => turns.push(Message::assistant(text)),
            other => return Err(format!("Messages with role `{other}` are not supported.")),
        }
    }
    let Some(prompt) = turns.pop() else {
        return Err("Send at least one user message.".into());
    };
    if !matches!(prompt, Message::User { .. }) {
        return Err("The last message must be from the user.".into());
    }
    let mut request = CompletionRequest::new(prompt).messages(turns);
    if !system.is_empty() {
        request = request.preamble(system.join("\n\n"));
    }
    if let Some(t) = body.temperature {
        request = request.temperature(t.clamp(0.0, 2.0));
    }
    if let Some(n) = body.max_tokens {
        request = request.max_tokens(n);
    }
    Ok(request)
}

async fn chat(
    State(ctx): State<Ctx>,
    body: Result<Json<ChatBody>, axum::extract::rejection::JsonRejection>,
) -> Response {
    let started = std::time::Instant::now();
    let model = body.as_ref().map(|b| b.model.clone()).unwrap_or_default();
    let log = ctx.log.clone();
    let response = chat_inner(ctx, body).await;
    record(&log, "chat/completions", &model, response.status(), started);
    response
}

async fn chat_inner(
    ctx: Ctx,
    body: Result<Json<ChatBody>, axum::extract::rejection::JsonRejection>,
) -> Response {
    let Ok(Json(body)) = body else {
        return error(
            StatusCode::BAD_REQUEST,
            "The body must be JSON with `model` and `messages`.",
        );
    };
    complete(&ctx, body).await
}

/// Answers a chat request (already allowed), plain or streamed.
async fn complete(ctx: &Ctx, body: ChatBody) -> Response {
    let request = match request_of(&body) {
        Ok(r) => r,
        Err(e) => return error(StatusCode::BAD_REQUEST, &e),
    };
    let asking = match Asking::begin(&ctx.config_dir, &body.model, request).await {
        Ok(a) => a,
        Err(e) => {
            let (status, why) = e.said(StatusCode::BAD_REQUEST, "Use an id from /v1/models.");
            return error(status, &why);
        }
    };
    let id = format!("chatcmpl-{}", uuid::Uuid::new_v4().simple());
    let created = chrono::Utc::now().timestamp();
    if !body.stream {
        return match asking.answer().await {
            Ok(answer) => Json(json!({
                "id": id,
                "object": "chat.completion",
                "created": created,
                "model": body.model,
                "choices": [{ "index": 0, "message": { "role": "assistant", "content": answer.text }, "finish_reason": "stop" }],
                "usage": {
                    "prompt_tokens": answer.input,
                    "completion_tokens": answer.output,
                    "total_tokens": answer.input + answer.output,
                },
            }))
            .into_response(),
            Err(e) => error(upstream_status(&e), &crate::chat::context::short_error(&e)),
        };
    }
    let mut reply = match asking.stream() {
        Ok(r) => r,
        Err(e) => return error(StatusCode::BAD_GATEWAY, &e),
    };
    let (tx, rx) = tokio::sync::mpsc::channel::<Event>(64);
    let model_name = body.model.clone();
    tauri::async_runtime::spawn(async move {
        let chunk = |delta: Value, finish: Option<&str>| {
            Event::default().data(
                json!({ "id": id, "object": "chat.completion.chunk", "created": created, "model": model_name, "choices": [{ "index": 0, "delta": delta, "finish_reason": finish }] })
                    .to_string(),
            )
        };
        let _ = tx.send(chunk(json!({ "role": "assistant" }), None)).await;
        while let Some(text) = reply.next().await {
            if tx
                .send(chunk(json!({ "content": text }), None))
                .await
                .is_err()
            {
                return;
            }
        }
        let _ = tx.send(chunk(json!({}), Some("stop"))).await;
        let _ = tx.send(Event::default().data("[DONE]")).await;
    });
    let events = futures::stream::unfold(rx, |mut rx| async move {
        rx.recv()
            .await
            .map(|e| (Ok::<_, std::convert::Infallible>(e), rx))
    });
    Sse::new(events)
        .keep_alive(KeepAlive::default())
        .into_response()
}

mod anthropic;
mod asking;
#[cfg(test)]
mod asking_tests;
mod mcp;
mod ollama;
mod responses;
use anthropic::*;
use asking::*;
use mcp::*;
use ollama::*;
use responses::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn openai_bodies_become_requests() {
        let body: ChatBody = serde_json::from_value(json!({
            "model": "xai/grok-4",
            "messages": [
                { "role": "system", "content": "Be brief." },
                { "role": "user", "content": "Hi" },
                { "role": "assistant", "content": "Hello!" },
                { "role": "user", "content": [{ "type": "text", "text": "Two plus two?" }] }
            ],
            "temperature": 5.0,
            "max_completion_tokens": 50
        }))
        .unwrap();
        let request = request_of(&body).unwrap();
        assert_eq!(request.system_instructions(), Some("Be brief."));
        assert_eq!(request.temperature, Some(2.0), "temperature is clamped");
        assert_eq!(request.max_tokens, Some(50));
        let bad: ChatBody = serde_json::from_value(
            json!({ "model": "x/y", "messages": [{ "role": "assistant", "content": "hi" }] }),
        )
        .unwrap();
        assert!(request_of(&bad).is_err());
        let tool: ChatBody = serde_json::from_value(
            json!({ "model": "x/y", "messages": [{ "role": "tool", "content": "{}" }] }),
        )
        .unwrap();
        assert!(request_of(&tool).is_err());
    }

    #[test]
    fn busy_models_answer_429() {
        assert_eq!(
            super::upstream_status("HTTP 429: The built-in runtime is busy"),
            StatusCode::TOO_MANY_REQUESTS
        );
        assert_eq!(
            super::upstream_status("connection refused"),
            StatusCode::BAD_GATEWAY
        );
    }

    #[test]
    fn tokens_are_checked_exactly() {
        let mut headers = HeaderMap::new();
        assert!(!authorized(&headers, "cortex-abc"));
        headers.insert("authorization", "Bearer cortex-abc".parse().unwrap());
        assert!(authorized(&headers, "cortex-abc"));
        assert!(!authorized(&headers, "cortex-abd"));
        assert!(!authorized(&headers, "cortex-ab"));
        assert!(same("", "") && !same("a", "b"));
        let mut anthropic = HeaderMap::new();
        anthropic.insert("x-api-key", "cortex-abc".parse().unwrap());
        assert!(
            authorized(&anthropic, "cortex-abc"),
            "Anthropic clients send x-api-key"
        );
    }

    /// Sends the head of a request, then `body`: the status, or `None` while it waits for more.
    async fn status(port: u16, head: &str, body: &str) -> Option<u16> {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let stream = tokio::net::TcpStream::connect(("127.0.0.1", port)).await;
        let mut stream = stream.unwrap();
        let sent = format!("POST /v1/messages HTTP/1.1\r\nhost: x\r\n{head}\r\n\r\n{body}");
        stream.write_all(sent.as_bytes()).await.unwrap();
        let mut got = [0; 12];
        let waits = std::time::Duration::from_secs(3);
        let answer = tokio::time::timeout(waits, stream.read_exact(&mut got)).await;
        answer.ok()?.unwrap();
        std::str::from_utf8(&got[9..]).unwrap().parse().ok()
    }

    #[tokio::test]
    async fn the_token_is_asked_for_before_a_body_is_read_and_a_body_has_a_limit() {
        let log = RequestLog::default();
        let routes = Router::new().route("/v1/messages", post(|body: String| async { body }));
        let app = guarded(routes, Arc::new("cortex-abc".into()), log.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let own = |n: usize| format!("x-api-key: cortex-abc\r\ncontent-length: {n}");
        // The body never comes.
        assert_eq!(status(port, "content-length: 2", "").await, Some(401));
        assert_eq!(status(port, &own(2), "").await, None);
        assert_eq!(status(port, &own(2), "hi").await, Some(200));
        let largest = "x".repeat(MAX_BODY);
        assert_eq!(status(port, &own(MAX_BODY), &largest).await, Some(200));
        let larger = format!("{largest}x");
        assert_eq!(status(port, &own(MAX_BODY + 1), &larger).await, Some(413));
        // One that does not say its length.
        let head = "x-api-key: cortex-abc\r\ntransfer-encoding: chunked";
        let parts = format!("{:x}\r\n{larger}\r\n", MAX_BODY + 1);
        assert_eq!(status(port, head, &parts).await, Some(413));
        let log = log.lock().unwrap();
        // The one that left before its body came is noted whenever the server sees it.
        let seen = log.iter().filter(|e| e.status != 400);
        let seen: Vec<_> = seen.map(|e| (&*e.endpoint, e.status)).collect();
        assert_eq!(
            seen,
            [("messages", 413), ("messages", 413), ("messages", 401)]
        );
    }

    #[test]
    fn anthropic_bodies_become_the_same_requests() {
        let body: MessagesBody = serde_json::from_value(json!({
            "model": "xai/grok-4",
            "system": [{ "type": "text", "text": "Be brief." }],
            "messages": [{ "role": "user", "content": [{ "type": "text", "text": "Hi" }] }],
            "max_tokens": 64
        }))
        .unwrap();
        let request = request_of(&chat_body_of(&body)).unwrap();
        assert_eq!(request.system_instructions(), Some("Be brief."));
        assert_eq!(request.max_tokens, Some(64));
        // An agent's instructions come before the caller's own.
        let with = with_agent(request, Some("You are Researcher.".into()));
        assert_eq!(
            with.system_instructions(),
            Some("You are Researcher.\n\nBe brief.")
        );
    }

    #[test]
    fn mcp_tools_are_valid_schemas() {
        let tools = mcp_tools();
        let names: Vec<&str> = tools
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["name"].as_str().unwrap())
            .collect();
        assert_eq!(
            names,
            [
                "search_libraries",
                "ask",
                "list_models",
                "list_tasks",
                "run_task"
            ]
        );
        for t in tools.as_array().unwrap() {
            assert_eq!(t["inputSchema"]["type"], "object");
            assert!(!t["description"].as_str().unwrap().is_empty());
        }
        assert_eq!(rpc_error(&json!(3), -32601, "x")["error"]["code"], -32601);
        assert_eq!(tool_text("hi", true)["isError"], true);
    }

    #[test]
    fn requests_are_logged_newest_first() {
        let started = std::time::Instant::now();
        let server = ApiServer::default();
        record(
            &server.log,
            "chat/completions",
            "xai/grok-4",
            StatusCode::OK,
            started,
        );
        record(
            &server.log,
            "messages",
            "agent/a1",
            StatusCode::UNAUTHORIZED,
            started,
        );
        let log = recent(&server);
        assert_eq!((log[0].endpoint.as_str(), log[0].status), ("messages", 401));
        assert_eq!(log[1].model, "xai/grok-4");
    }

    #[test]
    fn settings_default_off() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(load(dir.path()), ApiServerSettings::default());
        assert!(save(
            dir.path(),
            &ApiServerSettings {
                enabled: true,
                port: 80,
                ..Default::default()
            }
        )
        .is_err());
    }

    #[test]
    fn responses_and_ollama_bodies_become_chat_requests() {
        let r: ResponsesBody = serde_json::from_value(json!({ "model": "m", "instructions": "Be brief.", "input": [{ "role": "user", "content": [{ "type": "input_text", "text": "Hi" }] }] })).unwrap();
        let c = chat_body_of_responses(&r);
        assert_eq!(
            c.messages,
            vec![
                json!({ "role": "system", "content": "Be brief." }),
                json!({ "role": "user", "content": "Hi" })
            ]
        );
        assert!(request_of(&c).is_ok());
        let r: ResponsesBody = serde_json::from_value(
            json!({ "model": "m", "input": "Hello", "max_output_tokens": 50 }),
        )
        .unwrap();
        assert_eq!(chat_body_of_responses(&r).max_tokens, Some(50));

        let o: OllamaBody = serde_json::from_value(json!({ "model": "m", "messages": [{ "role": "user", "content": "Hi" }], "options": { "temperature": 0.2, "num_predict": 64 } })).unwrap();
        assert!(o.stream, "Ollama streams unless asked not to");
        let c = chat_body_of_ollama(&o);
        assert_eq!((c.temperature, c.max_tokens), (Some(0.2), Some(64)));
        let g: OllamaBody = serde_json::from_value(json!({ "model": "m", "prompt": "Why is the sky blue?", "system": "Short.", "stream": false })).unwrap();
        let c = chat_body_of_ollama(&g);
        assert_eq!(c.messages.len(), 2);
        assert!(!c.stream && request_of(&c).is_ok());
    }
}
