//! Handlers for running code and commands, the browser, and making images, animations and video.

use super::*;

#[allow(unused_variables, unused_mut)]
pub(super) fn on_run_code<'a>(
    r: &'a Runner<'a>,
    call: &'a ToolCall,
    arguments: Value,
    asked: bool,
) -> BoxFuture<'a, tools::Outcome> {
    Box::pin(async move {
        let name = call.function.name.as_str();
        return r.run_code(&arguments, asked).await;
    })
}

#[allow(unused_variables, unused_mut)]
pub(super) fn on_terminal<'a>(
    r: &'a Runner<'a>,
    call: &'a ToolCall,
    arguments: Value,
    asked: bool,
) -> BoxFuture<'a, tools::Outcome> {
    Box::pin(async move {
        let name = call.function.name.as_str();
        return r.terminal(name, &arguments).await;
    })
}

#[allow(unused_variables, unused_mut)]
pub(super) fn on_browser_act<'a>(
    r: &'a Runner<'a>,
    call: &'a ToolCall,
    arguments: Value,
    asked: bool,
) -> BoxFuture<'a, tools::Outcome> {
    Box::pin(async move {
        let name = call.function.name.as_str();
        // Using a page can change things (submit, sign up, post), so it asks unless the
        // chat runs on its own by choice.
        if !asked
            && !matches!(
                r.request.approval,
                ApprovalMode::Auto | ApprovalMode::Autonomous
            )
        {
            if r.request.approval.unattended() {
                return tools::Outcome::err(
                    "Using web pages needs the user's approval, and nobody is watching this run.",
                );
            }
            let gate = ChatTool {
                name: name.into(),
                description: String::new(),
                parameters: Value::Null,
                connector_id: Some("browser".into()),
                tool_name: name.into(),
                read_only: false,
            };
            if matches!(
                r.host.approve(&gate, &arguments, None).await,
                ApprovalDecision::Deny
            ) {
                return tools::Outcome {
                    text:
                        "The user declined this. Do not retry it; ask what they would like instead."
                            .into(),
                    is_error: true,
                };
            }
        }
        return crate::chat::webpage::act(
            r.config_dir,
            r.id,
            r.agent.map(|a| a.id.as_str()),
            &arguments,
        )
        .await;
    })
}

#[allow(unused_variables, unused_mut)]
pub(super) fn on_browser_view<'a>(
    r: &'a Runner<'a>,
    call: &'a ToolCall,
    arguments: Value,
    asked: bool,
) -> BoxFuture<'a, tools::Outcome> {
    Box::pin(async move {
        let name = call.function.name.as_str();
        let outcome = crate::chat::webpage::view(
            r.config_dir,
            r.id,
            r.agent.map(|a| a.id.as_str()),
            &arguments,
        )
        .await;
        record_view(r, &outcome);
        outcome
    })
}

/// Records the page `browser_view` rendered in the page-read log (not in a temporary chat).
fn record_view(r: &Runner<'_>, outcome: &tools::Outcome) {
    let Some(session) = r.reads.as_ref().filter(|_| !outcome.is_error) else {
        return;
    };
    let read = serde_json::from_str::<Value>(&outcome.text)
        .ok()
        .and_then(|v| tools::page_read(crate::chat::page_reads::Via::BrowserView, &v));
    if let Some(read) = read {
        crate::chat::page_reads::record(r.config_dir, read.for_session(session));
    }
}

#[allow(unused_variables, unused_mut)]
pub(super) fn on_generate_image<'a>(
    r: &'a Runner<'a>,
    call: &'a ToolCall,
    arguments: Value,
    asked: bool,
) -> BoxFuture<'a, tools::Outcome> {
    Box::pin(async move {
        let name = call.function.name.as_str();
        let outcome = r.images.generate(r.config_dir, r.id, &arguments).await;
        keep_images(r, &arguments, outcome)
    })
}

/// Saves each image `generate_image` made as an image artifact of the chat, and names their ids
/// in the outcome (`artifacts`), so the image opens in the artifact panel. An image that cannot be
/// saved there is logged and still shown from the workspace.
fn keep_images(r: &Runner<'_>, arguments: &Value, outcome: tools::Outcome) -> tools::Outcome {
    if outcome.is_error {
        return outcome;
    }
    let Ok(mut out) = serde_json::from_str::<Value>(&outcome.text) else {
        return outcome;
    };
    let Ok(workspace) = crate::chat::sandbox::workspace(r.config_dir, r.id) else {
        return outcome;
    };
    let title = arguments
        .get("prompt")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let files: Vec<String> = out
        .get("files")
        .and_then(Value::as_array)
        .map(|f| {
            f.iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    let ids: Vec<String> = files
        .iter()
        .filter_map(|file| {
            // Names come from `generate_image` itself (images/<name>.<ext>), inside the workspace.
            let extension = file
                .rsplit('.')
                .next()
                .unwrap_or_default()
                .to_ascii_lowercase();
            let bytes = crate::chat::at_rest::read(workspace.join(file)).ok()?;
            crate::chat::canvas::create_image(r.config_dir, r.id, title, &extension, bytes)
                .map_err(|e| log::warn!("an image could not be kept as an artifact: {e}"))
                .ok()
                .map(|c| c.id)
        })
        .collect();
    out["artifacts"] = serde_json::json!(ids);
    tools::Outcome {
        text: out.to_string(),
        is_error: false,
    }
}

#[cfg(feature = "media-extra")]
#[allow(unused_variables, unused_mut)]
pub(super) fn on_make_animation<'a>(
    r: &'a Runner<'a>,
    call: &'a ToolCall,
    arguments: Value,
    asked: bool,
) -> BoxFuture<'a, tools::Outcome> {
    Box::pin(async move {
        let name = call.function.name.as_str();
        // What cannot be made is said before the user is asked about it.
        let job = match crate::chat::animation::job(r.config_dir, &arguments) {
            Ok(job) => job,
            Err(e) => return tools::Outcome::err(e),
        };
        // The page or scene is code: the same gate as `run_code`'s.
        if let Err(refused) = r.confirm_code(name, &arguments, asked, job.isolated).await {
            return refused;
        }
        return crate::chat::animation::make(r.config_dir, r.id, &job).await;
    })
}

#[cfg(feature = "media-extra")]
#[allow(unused_variables, unused_mut)]
pub(super) fn on_generate_video<'a>(
    r: &'a Runner<'a>,
    call: &'a ToolCall,
    arguments: Value,
    asked: bool,
) -> BoxFuture<'a, tools::Outcome> {
    Box::pin(async move {
        let name = call.function.name.as_str();
        return crate::chat::videogen::generate(r.config_dir, r.id, &arguments).await;
    })
}
