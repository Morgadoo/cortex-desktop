//! The MCP endpoint (`/mcp`): the assistant as tools for other MCP clients.

use super::*;

/// The MCP protocol version this server speaks when a client names none it knows.
pub(super) const MCP_VERSION: &str = "2025-06-18";

/// The tools Cortex offers MCP clients.
pub(in crate::chat::integrations) fn mcp_tools() -> Value {
    json!([
        {
            "name": "search_libraries",
            "description": "Search the user's document libraries in Cortex and get the most relevant passages with their document names.",
            "inputSchema": { "type": "object", "properties": { "query": { "type": "string" }, "library": { "type": "string", "description": "A library name, to search only that one." } }, "required": ["query"] }
        },
        {
            "name": "ask",
            "description": "Ask one of the user's models or agents in Cortex and get its answer. `model` is an id from list_models (`vendor/model` or `agent/<id>`); the default model when left out.",
            "inputSchema": { "type": "object", "properties": { "prompt": { "type": "string" }, "model": { "type": "string" } }, "required": ["prompt"] }
        },
        {
            "name": "list_models",
            "description": "The models and agents Cortex can answer with.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "list_tasks",
            "description": "The user's scheduled tasks in Cortex.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "run_task",
            "description": "Start one of the user's scheduled tasks now, with optional input added to its prompt; its result arrives in Cortex as a conversation.",
            "inputSchema": { "type": "object", "properties": { "id": { "type": "string" }, "input": { "type": "string" } }, "required": ["id"] }
        }
    ])
}

pub(super) fn rpc_result(id: &Value, result: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

pub(super) fn rpc_error(id: &Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

pub(super) fn tool_text(text: impl Into<String>, is_error: bool) -> Value {
    json!({ "content": [{ "type": "text", "text": text.into() }], "isError": is_error })
}

pub(super) async fn mcp_no_stream(State(ctx): State<Ctx>, headers: HeaderMap) -> Response {
    if !authorized(&headers, &ctx.token) {
        return error(StatusCode::UNAUTHORIZED, "Missing or wrong bearer token.");
    }
    // No server-initiated messages: every answer comes back on its POST.
    (
        StatusCode::METHOD_NOT_ALLOWED,
        "This MCP server answers each POST directly; it opens no event stream.",
    )
        .into_response()
}

pub(super) async fn mcp(
    State(ctx): State<Ctx>,
    headers: HeaderMap,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Response {
    let started = std::time::Instant::now();
    if !authorized(&headers, &ctx.token) {
        record(&ctx.log, "mcp", "", StatusCode::UNAUTHORIZED, started);
        return error(StatusCode::UNAUTHORIZED, "Missing or wrong bearer token.");
    }
    let Ok(Json(message)) = body else {
        return (
            StatusCode::BAD_REQUEST,
            Json(rpc_error(&Value::Null, -32700, "Parse error")),
        )
            .into_response();
    };
    let method = message
        .get("method")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let response = match mcp_answer(&ctx, &message).await {
        Some(answer) => Json(answer).into_response(),
        // Notifications get no answer.
        None => StatusCode::ACCEPTED.into_response(),
    };
    record(
        &ctx.log,
        &format!("mcp {method}"),
        message
            .pointer("/params/arguments/model")
            .and_then(Value::as_str)
            .unwrap_or_default(),
        response.status(),
        started,
    );
    response
}

/// The answer to one JSON-RPC message, or `None` for a notification.
pub(super) async fn mcp_answer(ctx: &Ctx, message: &Value) -> Option<Value> {
    let id = message.get("id").cloned()?;
    let method = message
        .get("method")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let params = message.get("params").cloned().unwrap_or(Value::Null);
    Some(match method {
        "initialize" => {
            let asked = params
                .get("protocolVersion")
                .and_then(Value::as_str)
                .unwrap_or(MCP_VERSION);
            let version = if ["2025-06-18", "2025-03-26", "2024-11-05"].contains(&asked) {
                asked
            } else {
                MCP_VERSION
            };
            rpc_result(
                &id,
                json!({
                    "protocolVersion": version,
                    "capabilities": { "tools": { "listChanged": false } },
                    "serverInfo": { "name": "cortex", "title": "Cortex", "version": env!("CARGO_PKG_VERSION") },
                    "instructions": "Cortex is the user's desktop assistant. Search their document libraries, ask their models or agents, and start their scheduled tasks."
                }),
            )
        }
        "ping" => rpc_result(&id, json!({})),
        "tools/list" => rpc_result(&id, json!({ "tools": mcp_tools() })),
        "tools/call" => {
            let name = params
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let args = params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            rpc_result(&id, mcp_call(ctx, name, &args).await)
        }
        _ => rpc_error(&id, -32601, &format!("Method not found: {method}")),
    })
}

/// Says what was left out of a library search for a client of the local API.
const CONFIDENTIAL_LEFT_OUT: &str = "Confidential libraries were left out: they stay on this computer. The person can allow them under Settings → Developer → Local API.";

/// `search_libraries`: passages of the libraries (or the one named), without confidential
/// libraries' unless the person allowed them for the local API. Its client runs on this computer
/// but may hand the text to a model in the cloud, so the default keeps R5.10's promise.
pub(super) async fn search_libraries(config_dir: &Path, query: &str, library: &str) -> Value {
    if query.is_empty() {
        return tool_text("Give a query.", true);
    }
    let libraries = crate::chat::libraries::list(config_dir);
    let only: Vec<String> = match library {
        "" => Vec::new(),
        l => libraries
            .iter()
            .filter(|x| x.name.eq_ignore_ascii_case(l))
            .map(|x| x.id.clone())
            .collect(),
    };
    // Nothing means all of them: a name that is not found must not widen the search.
    if !library.is_empty() && only.is_empty() {
        let missing = "There is no library by that name that can be read. Give another name, or none to search them all.";
        return tool_text(missing, true);
    }
    let stays = crate::chat::references::asking(config_dir, query);
    let (mut passages, note) =
        crate::chat::embeddings::search(config_dir, &only, query, 8, &stays).await;
    let before = passages.len();
    if !load(config_dir).confidential_libraries {
        passages.retain(|p| !crate::chat::libraries::stays_here(&libraries, p));
    }
    let left_out = (passages.len() < before).then_some(CONFIDENTIAL_LEFT_OUT);
    if passages.is_empty() {
        return tool_text(left_out.unwrap_or("No passage matched."), false);
    }
    let mut out: Vec<String> = passages
        .iter()
        .map(|p| {
            format!(
                "[{} — {}, passage {}]\n{}",
                p.document,
                p.library,
                p.passage + 1,
                p.text
            )
        })
        .collect();
    for note in [note.as_deref(), left_out].into_iter().flatten() {
        out.insert(0, note.to_string());
    }
    tool_text(out.join("\n\n"), false)
}

pub(super) async fn mcp_call(ctx: &Ctx, name: &str, args: &Value) -> Value {
    let text = |k: &str| {
        args.get(k)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .trim()
            .to_string()
    };
    match name {
        "search_libraries" => {
            search_libraries(&ctx.config_dir, &text("query"), &text("library")).await
        }
        "ask" => {
            let prompt = text("prompt");
            if prompt.is_empty() {
                return tool_text("Give a prompt.", true);
            }
            let model = match text("model") {
                m if m.is_empty() => match crate::chat::providers::load(&ctx.config_dir)
                    .default_model
                {
                    Some(m) => m,
                    None => {
                        return tool_text("No default model is set in Cortex; pass `model`.", true)
                    }
                },
                m => m,
            };
            let request = CompletionRequest::new(Message::user(prompt));
            let asking = match Asking::begin(&ctx.config_dir, &model, request).await {
                Ok(a) => a,
                Err(e) => return tool_text(e.message(), true),
            };
            match asking.answer().await {
                Ok(answer) => tool_text(answer.text, false),
                Err(e) => tool_text(crate::chat::context::short_error(&e), true),
            }
        }
        "list_models" => {
            let file = crate::chat::providers::load(&ctx.config_dir);
            let mut lines: Vec<String> = crate::chat::providers::models(&file)
                .await
                .into_iter()
                .map(|m| format!("{} — {}", m.reference, m.name))
                .collect();
            lines.extend(
                crate::chat::agents::load(&ctx.config_dir)
                    .into_iter()
                    .map(|a| format!("{AGENT_PREFIX}{} — agent {}", a.id, a.name)),
            );
            tool_text(lines.join("\n"), false)
        }
        "list_tasks" => {
            let lines: Vec<String> = crate::chat::tasks::load(&ctx.config_dir)
                .into_iter()
                .map(|t| {
                    format!(
                        "{} — {} ({}{})",
                        t.id,
                        t.title,
                        crate::chat::tasks::describe(&t.frequency),
                        if t.enabled { "" } else { ", paused" }
                    )
                })
                .collect();
            tool_text(
                if lines.is_empty() {
                    "No scheduled tasks.".to_string()
                } else {
                    lines.join("\n")
                },
                false,
            )
        }
        "run_task" => {
            let Some(mut task) = crate::chat::tasks::load(&ctx.config_dir)
                .into_iter()
                .find(|t| t.id == text("id"))
            else {
                return tool_text("No task with that id; see list_tasks.", true);
            };
            let input: String = text("input").chars().take(20_000).collect();
            if !input.is_empty() {
                task.add_input(&input);
            }
            crate::chat::tasks::record(
                &ctx.config_dir,
                &task.id,
                task.last_conversation.as_deref().unwrap_or_default(),
                crate::chat::tasks::TaskStatus::Running,
            );
            let title = task.title.clone();
            let app = ctx.app.clone();
            tauri::async_runtime::spawn(async move {
                crate::chat::engine::run_task(app, task, cortex_artifacts::RunTrigger::Api).await
            });
            tool_text(
                format!("Started “{title}”. Its result will be a new conversation in Cortex."),
                false,
            )
        }
        other => tool_text(format!("Unknown tool {other}."), true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn confidential_libraries_stay_out_of_the_local_api_unless_allowed() {
        let dir = tempfile::tempdir().unwrap();
        let open = crate::chat::libraries::create(dir.path(), "Handbook", "").unwrap();
        crate::chat::libraries::add_text(
            dir.path(),
            &open.id,
            "rota.txt",
            "The rota changes on Monday.",
        )
        .unwrap();
        let closed = crate::chat::libraries::create(dir.path(), "Salaries", "").unwrap();
        crate::chat::libraries::add_text(
            dir.path(),
            &closed.id,
            "pay.txt",
            "Marta's rota bonus is secret.",
        )
        .unwrap();
        crate::chat::libraries::set_classification(
            dir.path(),
            &closed.id,
            cortex_artifacts::Classification::Confidential,
        )
        .unwrap();
        let text = |v: Value| v.to_string();
        let found = text(search_libraries(dir.path(), "rota", "").await);
        assert!(
            found.contains("Monday") && !found.contains("Marta"),
            "{found}"
        );
        assert!(
            found.contains("Confidential libraries were left out"),
            "{found}"
        );
        let named = text(search_libraries(dir.path(), "rota", "Salaries").await);
        assert!(
            !named.contains("Marta") && named.contains("left out"),
            "{named}"
        );
        // A name that is not found, or whose library cannot be read, never means all of them.
        let file = |id: &str| {
            let libraries = crate::chat::libraries::root(dir.path());
            libraries.join(id).join("library.json")
        };
        let whole = std::fs::read(file(&closed.id)).unwrap();
        std::fs::write(file(&closed.id), "{ broken").unwrap();
        for name in ["Salaries", "Nothing"] {
            let refused = search_libraries(dir.path(), "rota", name).await;
            assert_eq!(refused["isError"], true, "{refused}");
            assert!(!text(refused).contains("Monday"));
        }
        std::fs::write(file(&closed.id), whole).unwrap();
        save(
            dir.path(),
            &ApiServerSettings {
                confidential_libraries: true,
                ..Default::default()
            },
        )
        .unwrap();
        let allowed = text(search_libraries(dir.path(), "rota", "").await);
        assert!(
            allowed.contains("Marta") && !allowed.contains("left out"),
            "{allowed}"
        );
    }

    /// A program that searches by the local API may ask about something confidential too.
    #[tokio::test]
    async fn a_program_s_search_that_refers_to_what_stays_is_not_asked_elsewhere() {
        use crate::chat::embeddings::reach_tests::far_embeddings;
        let name = "a_program_s_search_that_refers_to_what_stays_is_not_asked_elsewhere";
        if !crate::chat::audit::isolated(name) {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let given = far_embeddings(dir.path()).await;
        let mut chat = crate::chat::store::Conversation::new("c-1".into(), None, None);
        chat.confidential = true;
        crate::chat::store::save_conversation(dir.path(), &chat).unwrap();
        let asked = r#"acordo de <chat id="c-1" title="Pay"/>"#;
        let found = search_libraries(dir.path(), asked, "").await.to_string();
        assert!(found.contains("denunciar") && given.lock().unwrap().is_empty());
        search_libraries(dir.path(), "acordo", "").await;
        assert!(!given.lock().unwrap().is_empty());
    }
}
