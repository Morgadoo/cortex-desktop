//! Handlers for working with others and with the chat: delegating to workers, messaging and managing agents, finding tools, the notebook and canvases (written whole or changed by targeted edits).

use super::*;

#[allow(unused_variables, unused_mut)]
pub(super) fn on_delegate<'a>(
    r: &'a Runner<'a>,
    call: &'a ToolCall,
    arguments: Value,
) -> BoxFuture<'a, tools::Outcome> {
    Box::pin(async move {
        let name = call.function.name.as_str();
        match subagents::parse_tasks(&arguments) {
            Ok(tasks) => {
                let reports = subagents::run_all(
                    &r.worker_usage,
                    &r.shared,
                    r.host,
                    r.config_dir,
                    &r.request.model,
                    r.offered,
                    r.request.approval,
                    r.scope,
                    r.agent,
                    r.id,
                    &call.id.to_string(),
                    tasks,
                    subagents::Mode::parse(&arguments),
                    r.gate,
                )
                .await;
                tools::Outcome {
                    text: subagents::render(&reports),
                    is_error: reports
                        .iter()
                        .all(|r| r.status != crate::chat::events::RunStatus::Done),
                }
            }
            Err(e) => tools::Outcome::err(e),
        }
    })
}

#[allow(unused_variables, unused_mut)]
pub(super) fn on_message_agent<'a>(
    r: &'a Runner<'a>,
    call: &'a ToolCall,
    arguments: Value,
) -> BoxFuture<'a, tools::Outcome> {
    Box::pin(async move {
        let name = call.function.name.as_str();
        return message_agent(
            r.host,
            r.config_dir,
            r.id,
            r.agent,
            &arguments,
            r.scope,
            r.request.approval,
            r.gate,
        )
        .await;
    })
}

#[allow(unused_variables, unused_mut)]
pub(super) fn on_manage_agents<'a>(
    r: &'a Runner<'a>,
    call: &'a ToolCall,
    arguments: Value,
) -> BoxFuture<'a, tools::Outcome> {
    Box::pin(async move {
        let name = call.function.name.as_str();
        return r.manage_agents(&arguments).await;
    })
}

#[allow(unused_variables, unused_mut)]
pub(super) fn on_find_tools<'a>(
    r: &'a Runner<'a>,
    call: &'a ToolCall,
    arguments: Value,
) -> BoxFuture<'a, tools::Outcome> {
    Box::pin(async move {
        let name = call.function.name.as_str();
        let query = arguments
            .get("query")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let semantic = semantic_tool_ranking(
            r.host.chat_state().tool_vectors(),
            r.config_dir,
            r.offered,
            query,
            r.gate.keeps_question(),
        )
        .await;
        tools::Outcome::ok(deferred::find_with(r.offered, &arguments, semantic).0)
    })
}

#[allow(unused_variables, unused_mut)]
pub(super) fn on_notebook<'a>(
    r: &'a Runner<'a>,
    call: &'a ToolCall,
    arguments: Value,
) -> BoxFuture<'a, tools::Outcome> {
    Box::pin(async move {
        let name = call.function.name.as_str();
        let Some(agent_id) = store::load_conversation(r.config_dir, r.id)
            .ok()
            .and_then(|c| c.agent_id)
        else {
            return tools::Outcome::err("Only agents keep a notebook.");
        };
        let content = arguments
            .get("content")
            .and_then(Value::as_str)
            .unwrap_or_default();
        match agents::save_notebook(r.config_dir, &agent_id, content) {
            Ok(()) => tools::Outcome::ok("Notebook saved."),
            Err(e) => tools::Outcome::err(e),
        }
    })
}

fn canvas_failure(error: ChatError) -> tools::Outcome {
    match error {
        ChatError::Store(e) if e.is_locked() => {
            tools::Outcome::err(super::super::canvas_guard::LOCKED)
        }
        ChatError::Store(_) => {
            tools::Outcome::err("Canvas storage failed. Check local storage before retrying.")
        }
        other => tools::Outcome::err(other),
    }
}

pub(super) fn on_canvas<'a>(
    r: &'a Runner<'a>,
    call: &'a ToolCall,
    arguments: Value,
) -> BoxFuture<'a, tools::Outcome> {
    Box::pin(async move {
        let steps = arguments.as_object().and_then(canvas::trial::asked_after);
        let steps = steps.cloned();
        let made = change_canvas(r, call, arguments).await;
        match steps {
            Some(steps) if !made.is_error => tried_after(r, call, made, &steps).await,
            _ => made,
        }
    })
}

/// The result of a call that saved an app and sent `steps` for it: with what they showed.
async fn tried_after(
    r: &Runner<'_>,
    call: &ToolCall,
    made: tools::Outcome,
    steps: &Value,
) -> tools::Outcome {
    let Ok(mut saved) = serde_json::from_str::<Value>(&made.text) else {
        return made;
    };
    if saved["kind"] != "app" {
        return made;
    }
    let id = saved["id"].as_str().map(str::to_string);
    // The app is saved whatever becomes of the trial.
    let tried = try_app(r, call, id, steps).await;
    saved[canvas::trial::TRIED] = tried.text.into();
    tools::Outcome::ok(saved.to_string())
}

/// The canvas that a call without an `id` can only mean: the chat's one app to try, or its one
/// canvas to read or edit. One the model may not read counts too.
fn only_canvas(r: &Runner<'_>, arguments: &Value) -> Option<String> {
    let asked = arguments.as_object()?;
    let tries = canvas::trial::asked(asked).is_some();
    let edits = || matches!(edits_of(arguments), Ok(Some(_)));
    if !tries && canvas::reading::asked(asked).is_none() && !edits() {
        return None;
    }
    let mut of_chat = canvas::list_for(r.config_dir, r.id);
    of_chat.retain(|c| !tries || c.kind == "app");
    (of_chat.len() == 1).then(|| of_chat.remove(0).id)
}

#[allow(unused_variables, unused_mut)]
fn change_canvas<'a>(
    r: &'a Runner<'a>,
    call: &'a ToolCall,
    arguments: Value,
) -> BoxFuture<'a, tools::Outcome> {
    Box::pin(async move {
        let name = call.function.name.as_str();
        let text = |k: &str| arguments.get(k).and_then(Value::as_str).map(str::to_string);
        let id = text("id").filter(|i| !i.trim().is_empty());
        let id = id.or_else(|| only_canvas(r, &arguments));
        if crate::chat::at_rest::lock_reason(r.config_dir).is_some() {
            return tools::Outcome::err(super::super::canvas_guard::LOCKED);
        }
        // A model that may not read a canvas may not change it either: an edit's "found 0
        // times" would let it probe the text, and a sheet's error names its sheets (R5.10).
        if let Some(envelope) = id.as_deref().and_then(|i| i.parse().ok()).and_then(|i| {
            crate::chat::artifacts::ArtifactStore::local(r.config_dir)
                .load(&i)
                .ok()
        }) {
            if r.gate
                .pass(&envelope.title, envelope.classification, ())
                .is_none()
            {
                return tools::Outcome::err(format!(
                    "\u{201c}{}\u{201d} is confidential and stays on this computer; it cannot be read or changed from this chat's model.",
                    envelope.title
                ));
            }
            let id = envelope.id.to_string();
            r.gate.gave(crate::chat::artifact_gate::Given::Artifact(id));
        }
        if let Some(ask) = arguments.as_object().and_then(canvas::reading::asked) {
            let ask = match serde_json::from_value(ask.clone()) {
                Ok(ask) => ask,
                Err(e) => return tools::Outcome::err(format!("`read` could not be read: {e}. Send {{\"find\": \"some text\"}} or {{\"from_line\": 1, \"lines\": 200}}.")),
            };
            let Some(id) = id else {
                return tools::Outcome::err("To read a canvas, give its `id`.");
            };
            let file = text("file");
            return match canvas::reading::part_of(r.config_dir, r.id, &id, file.as_deref(), &ask) {
                Ok(part) => tools::Outcome::ok(part),
                Err(e) => canvas_failure(e),
            };
        }
        if let Some(steps) = arguments.as_object().and_then(canvas::trial::asked) {
            return try_app(r, call, id, steps).await;
        }
        // Targeted edits change part of an existing canvas instead of rewriting it.
        match edits_of(&arguments) {
            Ok(None) => {}
            Ok(Some(_))
                if arguments
                    .get("content")
                    .and_then(Value::as_str)
                    .is_some_and(|c| !c.trim().is_empty())
                    || arguments.get("files").is_some() =>
            {
                return tools::Outcome::err("Send either `edits` or the full `content`, not both.");
            }
            Ok(Some(edits)) => {
                let Some(id) = id else {
                    return tools::Outcome::err("Edits change an existing canvas: give its `id`.");
                };
                return match canvas::edit(r.config_dir, r.id, &id, text("file").as_deref(), &edits)
                {
                    Ok(c) => saved(c, Some(edits.len())).await,
                    Err(e) => canvas_failure(e),
                };
            }
            Err(e) => return tools::Outcome::err(e),
        }
        // A bigger app comes as several files.
        let files: Option<Vec<canvas::AppFile>> = arguments
            .get("files")
            .and_then(|f| serde_json::from_value(f.clone()).ok())
            .filter(|f: &Vec<canvas::AppFile>| !f.is_empty());
        let content = match files {
            Some(files) => match canvas::bundle(&files) {
                Ok(c) => Some(c),
                Err(e) => return tools::Outcome::err(e),
            },
            None => match text("page").filter(|p| !p.trim().is_empty()) {
                Some(page) => match canvas::folder_page::app_of(r.config_dir, r.id, &page) {
                    Ok(c) => Some(c),
                    Err(e) => return tools::Outcome::err(e),
                },
                None => text("content").filter(|c| !c.trim().is_empty()),
            },
        };
        let Some(content) = content else {
            return tools::Outcome::err(super::super::canvas_guard::MISSING);
        };
        let kind = if arguments.get("files").is_some() || text("page").is_some() {
            Some("app".to_string())
        } else {
            text("kind")
        };
        let written = canvas::write_code(
            r.config_dir,
            r.id,
            id.as_deref(),
            text("title").as_deref(),
            &content,
            "assistant",
            kind.as_deref(),
            text("language").as_deref(),
        );
        // What an app may ask the host for: `model` (R5.10) and `connection:<server>` (R6.10).
        let written = written.and_then(|c| match arguments.get("capabilities") {
            Some(Value::Array(asked)) if c.kind == "app" => {
                let asked: Vec<String> = asked
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect();
                crate::chat::canvas::app_model::request(r.config_dir, &c.id, &asked).map(|()| c)
            }
            _ => Ok(c),
        });
        match written {
            Ok(c) => saved(c, None).await,
            Err(e) => canvas_failure(e),
        }
    })
}

/// Opens an app this turn made or changed, out of sight, and says what happened in it.
async fn try_app(
    r: &Runner<'_>,
    call: &ToolCall,
    id: Option<String>,
    steps: &Value,
) -> tools::Outcome {
    let Some(id) = id else {
        return tools::Outcome::err("To try an app, give its `id`.");
    };
    let steps = match canvas::trial::steps_of(steps) {
        Ok(steps) => steps,
        Err(e) => return tools::Outcome::err(e),
    };
    let app = match canvas::load(r.config_dir, &id) {
        Ok(app) => app,
        Err(e) => return canvas_failure(e),
    };
    if app.kind != "app" {
        return tools::Outcome::err("Only an app can be tried.");
    }
    let began = chrono::DateTime::<Utc>::from(r.began);
    let of_this_turn = app.versions.last().is_some_and(|v| v.at >= began);
    if app.conversation_id != r.id || !of_this_turn {
        return tools::Outcome::err("Only an app made or changed in this turn can be tried.");
    }
    let call_id = call.id.to_string();
    let shown = (r.id, call_id.as_str());
    let Some(mut look) = r.host.try_app(shown, r.config_dir, &id, &steps).await else {
        return tools::Outcome::err("Apps cannot be tried on this computer.");
    };
    let report = canvas::trial::report(&look, &steps);
    let pictures = r.host.chat_state().part::<canvas::trial::Pictures>();
    pictures.put(r.id, &call_id, std::mem::take(&mut look.pictures));
    tools::Outcome::ok(report)
}

/// The result of a call that saved `c`. An app that loads code from the internet is told that it
/// will not work here, and a sheet which of its cells give an error, while the model can still
/// change it.
async fn saved(c: canvas::Canvas, edits: Option<usize>) -> tools::Outcome {
    let mut result = serde_json::json!({ "id": c.id, "title": c.title, "kind": c.kind, "version": c.versions.len() });
    if let Some(edits) = edits {
        result["edits"] = edits.into();
    }
    // A code file's card highlights by it, and a rewrite may not send it again.
    if !c.language.is_empty() {
        result["language"] = c.language.clone().into();
    }
    let remote = match c.kind.as_str() {
        "app" => canvas::folder_page::from_the_internet(c.content()),
        _ => Vec::new(),
    };
    if !remote.is_empty() {
        result["note"] = "Apps run here without internet, so what `needsInternet` lists does not load and what depends on it does not work. Change the app with `edits` to do without it.".into();
        result["needsInternet"] = remote.into();
    }
    if c.kind == "sheet" {
        let wrong = move || crate::chat::sheets::errors(c.content());
        let wrong = tokio::task::spawn_blocking(wrong).await.unwrap_or_default();
        if !wrong.is_empty() {
            result["errors"] = wrong.into();
        }
    }
    tools::Outcome::ok(result.to_string())
}

/// The call's `edits`, if it has any: `None` when absent or empty. Some models send the list as a
/// JSON string, which is read the same way.
fn edits_of(arguments: &Value) -> Result<Option<Vec<crate::chat::canvas_edits::Edit>>, ChatError> {
    let value = match arguments.get("edits") {
        None | Some(Value::Null) => return Ok(None),
        Some(Value::String(s)) if s.trim().is_empty() => return Ok(None),
        Some(Value::String(s)) => serde_json::from_str::<Value>(s)
            .map_err(|e| ChatError::Invalid(format!("`edits` is not a JSON list: {e}")))?,
        Some(v) => v.clone(),
    };
    let edits: Vec<crate::chat::canvas_edits::Edit> = serde_json::from_value(value).map_err(|e| {
        ChatError::Invalid(format!("`edits` could not be read: {e}. Each edit is {{\"op\": \"replace\", \"find\", \"with\"}}, {{\"op\": \"insert\", \"text\", \"before\" or \"after\"}}, {{\"op\": \"delete\", \"find\"}} or {{\"op\": \"set_cells\", \"sheet\", \"range\", \"values\"}}."))
    })?;
    Ok(Some(edits).filter(|e| !e.is_empty()))
}
