//! What a turn on a built-in model will send before the person's message, built while they
//! write it so that the server can read it (R5.20, `models/local_models/ahead.rs`). The turn's
//! own functions build it: were a byte of it different, the server would read it all again.
//!
//! Nothing is saved, shown or counted: the chat is a copy in memory.

use super::steps::{carried, remind, with_summary};
use super::*;

/// Stands for the message being written. Nothing before it depends on what it says.
const PLACEHOLDER: &str = ".";

/// Has the built-in model of `request` read ahead, when this is a good moment. Never fails: the
/// message is answered all the same.
pub(in crate::chat) async fn read_ahead(host: Arc<dyn Host>, request: TurnRequest) {
    if let Err(e) = try_read_ahead(&host, request).await {
        debug!("not read ahead: {e}");
    }
}

async fn try_read_ahead(host: &Arc<dyn Host>, request: TurnRequest) -> Result<(), ChatError> {
    use crate::chat::local_models;
    // A profile stands for its model; Automático chooses when it has the message.
    let request = profile_route(host.as_ref(), request).await?;
    if !local_models::may_read_ahead(&request.model) {
        return Ok(());
    }
    let saving = tokio::task::spawn_blocking(crate::support::power::saving);
    if saving.await.unwrap_or(false) {
        return Ok(());
    }
    if let Some(call) = opening(host, &request)? {
        local_models::read_ahead(&request.model, call.max_tokens(1)).await?;
    }
    Ok(())
}

/// The request of the turn that `request` would start, with a placeholder for the message.
/// `None` when that turn would start differently: the chat is answering, waits for a summary or
/// for the rest of an answer, or an agent or a task is yet to be chosen for it.
pub(super) fn opening(
    host: &Arc<dyn Host>,
    request: &TurnRequest,
) -> Result<Option<CompletionRequest>, ChatError> {
    let dir = host.config_dir()?;
    let id = request.conversation_id.as_str();
    let request = &TurnRequest {
        text: PLACEHOLDER.into(),
        images: Vec::new(),
        ..request.clone()
    };
    if host.chat_state().is_running(id) || crate::chat::partials::get(&dir, id).is_some() {
        return Ok(None);
    }
    let fresh = store::find_conversation(&dir, id)?.is_none();
    // The first message of a chat in a worktree joins it to its task.
    let task = fresh
        && request
            .workdir
            .as_deref()
            .is_some_and(|d| !d.trim().is_empty());
    if task || !routing::teams(&dir, request).is_empty() {
        return Ok(None);
    }
    let mut conversation = open_conversation(&dir, request)?;
    conversation.model = Some(request.model.clone());
    let agent = turn_agent(&dir, &mut conversation, request);
    apply_request(&mut conversation, request, PLACEHOLDER)?;
    let gate = Gate::for_turn(&dir, &request.model, &conversation)?;

    let cache = host.chat_state().part::<TurnStateCache>();
    let state = cache.at(&dir);
    let scope = turn_scope(host, &state, &conversation, agent.as_ref());
    let (mut offered, defer, _) = tools_for_turn(
        host.registry(),
        host,
        &state,
        request,
        &conversation,
        agent.as_ref(),
        &scope,
    );
    let (system, window) = system_prompt(
        &state,
        None,
        request,
        &mut conversation,
        &agent,
        &mut offered,
        defer,
        &gate,
    );
    if compaction::due(&conversation, window, request, 0).is_some() {
        return Ok(None);
    }
    let programs = attached::reach_programs(&offered, request, &scope, &dir);
    let mut messages = carried(
        &mut conversation,
        request,
        window,
        &dir,
        &gate,
        &[],
        programs,
    );
    stopped::close(&mut messages, host.registry());
    let Some((prompt, history)) = messages.split_last() else {
        return Ok(None);
    };
    let mut prompt = prompt.clone();
    remind(&mut prompt, agent.as_ref());
    let call = completion_request(
        prompt,
        history,
        with_summary(&system, &conversation),
        false,
        &offered,
        defer,
        &conversation,
        &dir,
        request,
        providers::supports_reasoning(&request.model),
    );
    let strict = host.chat_state().part::<roles::Strict>();
    Ok(Some(strict.ordered(call, &request.model)))
}
