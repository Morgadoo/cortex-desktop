//! The endpoint the engine talks to: OpenAI's chat completions, on 127.0.0.1 only; candle's
//! own, or the managed `llama-server` when it is on this computer.

use super::*;
use crate::chat::error::ChatError;

// The endpoint the engine talks to: OpenAI's chat completions, on 127.0.0.1 only.

pub(super) static PORT: tokio::sync::OnceCell<u16> = tokio::sync::OnceCell::const_new();

/// The port of the built-in endpoint, started on first use.
pub(in crate::chat::models) async fn endpoint() -> Result<u16, ChatError> {
    PORT.get_or_try_init(|| async {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .map_err(ChatError::internal)?;
        let port = listener.local_addr().map_err(ChatError::internal)?.port();
        let app = axum::Router::new()
            .route("/v1/chat/completions", axum::routing::post(completions))
            .route("/v1/models", axum::routing::get(list_models));
        tokio::spawn(async move {
            if let Err(e) = axum::serve(listener, app).await {
                log::warn!("the built-in model endpoint stopped: {e}");
            }
        });
        Ok::<u16, String>(port)
    })
    .await
    .copied()
    .map_err(ChatError::Invalid)
}

pub(super) async fn list_models() -> axum::Json<Value> {
    let ids: Vec<Value> = root()
        .map(|r| models(&r))
        .unwrap_or_default()
        .into_iter()
        .map(|m| json!({ "id": m.id, "object": "model", "owned_by": "cortex" }))
        .collect();
    axum::Json(json!({ "object": "list", "data": ids }))
}

pub(super) fn error_response(status: u16, message: &str) -> axum::response::Response {
    let body =
        json!({ "error": { "message": message, "type": "invalid_request_error" } }).to_string();
    axum::response::Response::builder()
        .status(status)
        .header("content-type", "application/json")
        .body(axum::body::Body::from(body))
        .unwrap_or_default()
}

/// Requests waiting for or using the processor. One model runs at a time; the rest wait in
/// arrival order (the model's lock is fair), and past `QUEUE_LIMIT` a request is told to retry.
fn queued() -> &'static std::sync::atomic::AtomicUsize {
    &super::LOCAL_MODELS.queued
}
pub const QUEUE_LIMIT: usize = 8;

/// Holds a place in the queue for as long as it lives.
pub struct Place;

impl Place {
    /// A place, or `None` when the queue is full.
    pub(crate) fn take() -> Option<Place> {
        use std::sync::atomic::Ordering;
        let mut now = queued().load(Ordering::SeqCst);
        loop {
            if now >= QUEUE_LIMIT {
                return None;
            }
            match queued().compare_exchange(now, now + 1, Ordering::SeqCst, Ordering::SeqCst) {
                Ok(_) => return Some(Place),
                Err(actual) => now = actual,
            }
        }
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        queued().fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
    }
}

pub(super) async fn completions(axum::Json(body): axum::Json<Value>) -> axum::response::Response {
    let Ok(root) = root() else {
        return error_response(500, "The model folder is not set up.");
    };
    let Some(place) = Place::take() else {
        let body = json!({ "error": { "message": format!("The built-in runtime is busy ({QUEUE_LIMIT} requests waiting); try again shortly.", ), "type": "rate_limit_error" } }).to_string();
        return axum::response::Response::builder()
            .status(429)
            .header("content-type", "application/json")
            .header("retry-after", "5")
            .body(axum::body::Body::from(body))
            .unwrap_or_default();
    };
    let id = body
        .get("model")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim_start_matches("local/")
        .to_string();
    if !installed(&root, &id) {
        return error_response(404, &format!("The model `{id}` is not downloaded."));
    }
    let messages = body
        .get("messages")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let params = Params {
        temperature: body.get("temperature").and_then(Value::as_f64),
        top_p: body.get("top_p").and_then(Value::as_f64),
        max_tokens: body
            .get("max_completion_tokens")
            .or_else(|| body.get("max_tokens"))
            .and_then(Value::as_u64)
            .map(|n| n as usize),
    };
    let stream = body.get("stream").and_then(Value::as_bool).unwrap_or(false);
    log::info!(
        "built-in model {id}: {} messages, {} characters, {} tools offered, stream {stream}",
        messages.len(),
        messages
            .iter()
            .map(|m| content_text(m.get("content").unwrap_or(&Value::Null)).len())
            .sum::<usize>(),
        body.get("tools")
            .and_then(Value::as_array)
            .map_or(0, Vec::len)
    );
    let created = chrono::Utc::now().timestamp();
    let rid = format!("chatcmpl-{}", uuid::Uuid::new_v4().simple());
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel::<Result<String, ChatError>>();
    let model_id = id.clone();
    let task = tokio::task::spawn_blocking(move || {
        let _place = place;
        let tx_text = tx.clone();
        let result = generate(&root, &model_id, &messages, &params, |piece| {
            tx_text.send(Ok(piece.to_string())).is_ok()
        });
        result.inspect_err(|e| {
            let _ = tx.send(Err(e.copy_for_another()));
        })
    });
    if !stream {
        let mut rx = rx;
        let mut text = String::new();
        while let Some(piece) = rx.recv().await {
            match piece {
                Ok(p) => text.push_str(&p),
                Err(e) => return error_response(500, &e.to_string()),
            }
        }
        let usage = match task.await {
            Ok(Ok(u)) => u,
            Ok(Err(e)) => return error_response(500, &e.to_string()),
            Err(e) => return error_response(500, &e.to_string()),
        };
        let body = json!({
            "id": rid, "object": "chat.completion", "created": created, "model": id,
            "choices": [{ "index": 0, "message": { "role": "assistant", "content": text }, "finish_reason": "stop" }],
            "usage": { "prompt_tokens": usage.prompt, "completion_tokens": usage.completion, "total_tokens": usage.prompt + usage.completion }
        });
        return axum::response::IntoResponse::into_response(axum::Json(body));
    }
    // Server-sent events, as OpenAI streams them.
    let chunk = move |delta: Value, finish: Option<&str>, usage: Option<Value>| {
        let mut c = json!({ "id": rid, "object": "chat.completion.chunk", "created": created, "model": id, "choices": [{ "index": 0, "delta": delta, "finish_reason": finish }] });
        if let Some(u) = usage {
            c["usage"] = u;
            c["choices"] = json!([]);
        }
        format!("data: {c}\n\n")
    };
    let state = (rx, Some(task), false, chunk);
    let events = futures::stream::unfold(state, |(mut rx, task, started, chunk)| async move {
        if !started {
            let first = chunk(json!({ "role": "assistant", "content": "" }), None, None);
            return Some((
                Ok::<_, std::io::Error>(axum::body::Bytes::from(first)),
                (rx, task, true, chunk),
            ));
        }
        match rx.recv().await {
            Some(Ok(piece)) => Some((
                Ok(axum::body::Bytes::from(chunk(
                    json!({ "content": piece }),
                    None,
                    None,
                ))),
                (rx, task, true, chunk),
            )),
            Some(Err(e)) => {
                let err = format!(
                    "data: {}\n\ndata: [DONE]\n\n",
                    json!({ "error": { "message": e.to_string() } })
                );
                Some((Ok(axum::body::Bytes::from(err)), (rx, None, true, chunk)))
            }
            None => {
                let task = task?;
                let usage = match task.await {
                    Ok(Ok(u)) => {
                        json!({ "prompt_tokens": u.prompt, "completion_tokens": u.completion, "total_tokens": u.prompt + u.completion })
                    }
                    _ => json!({ "prompt_tokens": 0, "completion_tokens": 0, "total_tokens": 0 }),
                };
                let end = format!(
                    "{}{}data: [DONE]\n\n",
                    chunk(json!({}), Some("stop"), None),
                    chunk(json!({}), None, Some(usage))
                );
                Some((Ok(axum::body::Bytes::from(end)), (rx, None, true, chunk)))
            }
        }
    });
    axum::response::Response::builder()
        .status(200)
        .header("content-type", "text/event-stream")
        .header("cache-control", "no-cache")
        .body(axum::body::Body::from_stream(events))
        .unwrap_or_default()
}

/// The system prompt of a built-in model: who it is, today's date, and the user's own
/// instructions; short, because a small model on a processor reads every token.
pub(in crate::chat) fn brief(
    instructions: &crate::chat::store::Instructions,
    project: Option<&str>,
    agent: Option<(&str, &str)>,
) -> String {
    let mut out = match agent {
        Some((name, text)) => format!("You are {name}, running on the user's own computer. {}", text.trim()),
        None => "You are Cortex, a helpful assistant running on the user's own computer. Answer clearly and briefly; use Markdown when it helps.".to_string(),
    };
    out.push_str(&format!(
        "\nToday is {}.",
        chrono::Local::now().format("%A, %-d %B %Y")
    ));
    if !instructions.name.trim().is_empty() {
        out.push_str(&format!(
            "\nThe user's name is {}.",
            instructions.name.trim()
        ));
    }
    if !instructions.tone.trim().is_empty() {
        out.push_str(&format!("\nTone: {}.", instructions.tone.trim()));
    }
    for extra in [
        instructions.custom.trim(),
        project.unwrap_or_default().trim(),
    ] {
        if !extra.is_empty() {
            out.push_str("\n\n");
            out.push_str(&crate::support::text::clip(extra, 2_000));
        }
    }
    out
}

/// The model a `local/<id>` reference runs on, through the built-in endpoint.
pub(in crate::chat::models) async fn connect(
    reference: &str,
) -> Result<rig_core::DynModel<rig_core::operation::Completion>, ChatError> {
    let id = reference
        .strip_prefix(VENDOR)
        .and_then(|r| r.strip_prefix('/'))
        .ok_or_else(|| ChatError::Invalid("Not a built-in model.".into()))?;
    let root = root()?;
    if !installed(&root, id) {
        return Err(ChatError::Invalid(format!(
            "Download {} first (Settings → Providers → Built-in models).",
            entry(id).map_or(id, |e| e.name)
        )));
    }
    // llama-server when its binary can be had (bundled, or downloaded now: the user is talking
    // to a built-in model), else candle. A server that fails to start is an error, not hidden.
    let (port, key) = match super::runtime::obtain(&root).await {
        Ok(binary) => {
            let served = serve(
                super::gpu(),
                &super::LOCAL_MODELS.sidecar,
                || super::LOCAL_MODELS.sidecar.shutdown(),
                &binary,
                &model_dir(&root, id)?,
                id,
                super::gpu::Wanted::InUse,
                super::chat_context(&root),
            )
            .await?
            .value;
            (served.port, Some(served.key))
        }
        Err(e) => {
            // Candle cannot load the profile models (R5.2 D8): say why instead of trying.
            if let Some(model) = entry(id).filter(|e| !super::chat_ready(e, false)) {
                return Err(ChatError::Invalid(format!(
                    "{} runs only on llama.cpp's server, which could not be had on this computer: {e}",
                    model.name
                )));
            }
            log::warn!("no llama-server here, so {id} runs on candle: {e}");
            (endpoint().await?, None)
        }
    };
    let settings = crate::chat::providers::ProviderSettings {
        enabled: true,
        base_url: Some(format!("http://127.0.0.1:{port}/v1")),
        ..Default::default()
    };
    crate::chat::providers::connect(&format!("llamacpp/{id}"), &settings, key)
}

/// The chat model's server, through the graphics card's manager (R5.5): the models it would not
/// fit beside are unloaded first, and when the card has no room it runs on the processor. On the
/// device in use (R5.3), or the one the startup test asks for, with `context` tokens (the tier's,
/// R5.4).
#[allow(clippy::too_many_arguments)]
pub(super) async fn serve(
    gpu: &super::gpu::GpuMemory,
    sidecar: &super::sidecar::Sidecar,
    unload: impl Fn() + Send + Sync + 'static,
    binary: &Path,
    dir: &Path,
    id: &str,
    wanted: super::gpu::Wanted,
    context: u32,
) -> Result<super::gpu::Loaded<super::sidecar::Endpoint>, ChatError> {
    let projector_mb = std::fs::metadata(dir.join("mmproj.gguf")).map_or(0, |m| m.len() >> 20);
    let size_mb = entry(id).map_or(0, |e| e.size_mb);
    let request = super::gpu::Request::new(
        super::gpu::Owner::Chat,
        id,
        super::gpu::chat_estimate_mb(size_mb, projector_mb),
        unload,
    )
    // The turn that connected takes its pin within milliseconds; this only covers the gap.
    .reserved_for(std::time::Duration::from_secs(30))
    .on(wanted);
    let loaded = gpu
        .load(request, |target| {
            let mode = super::sidecar::Mode {
                ctx: context,
                ..super::sidecar::Mode::CHAT
            };
            sidecar.ensure_with(binary, dir, id, target, mode)
        })
        .await?;
    log::info!("built-in model {id} runs on {:?}", loaded.placement);
    Ok(loaded)
}
