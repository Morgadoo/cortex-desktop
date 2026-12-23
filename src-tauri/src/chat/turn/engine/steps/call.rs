//! What one model call of a step leaves behind: its record before it goes out, its price and
//! trace, the reply read back, and what is kept when the person stops it.

use super::*;

/// What leaves for a model elsewhere, recorded before each attempt (R6.11).
pub(super) fn sent_out(
    config_dir: &std::path::Path,
    id: &str,
    run: &str,
    model_ref: &str,
    call: &rig_core::completion::CompletionRequest,
    gate: &Gate,
    folder_names: bool,
) {
    crate::chat::connect::record_egress(
        config_dir,
        "turn",
        id,
        Some(run),
        model_ref,
        call,
        crate::chat::audit::Carries {
            artifacts: gate.sent(),
            folder_names,
        },
    );
}

/// Prices a finished call that its provider did not price, by its maker's or the person's price
/// (change `agent-computer-ux`), then traces it; what it costs at the conservative price when
/// nobody prices its model.
pub(super) fn price_and_trace(
    config_dir: &std::path::Path,
    run: &str,
    step: usize,
    model_ref: &str,
    took_ms: u64,
    finished: &mut Result<rig_core::completion::CompletionResponse, rig_core::ProviderError>,
) -> f64 {
    let mut estimate = 0.0;
    let (usage, outcome) = match finished {
        Ok(response) => {
            estimate = crate::chat::pricing::settle(config_dir, model_ref, &mut response.usage);
            (Some(&response.usage), None)
        }
        Err(e) if e.is_retryable() => (None, Some("transient")),
        Err(_) => (None, Some("failed")),
    };
    crate::chat::traces::model_call(config_dir, run, step, model_ref, took_ms, usage, outcome);
    estimate
}

/// Counts what a call that broke off cost: its service charges for it all the same. What the
/// service itself counted is dropped with the failed reply (rig), so the tokens are estimated from
/// what was `sent` and what had `arrived`, in bytes. Saved at once, since a long wait may follow.
pub(super) fn count_broken(
    host: &Arc<dyn Host>,
    config_dir: &std::path::Path,
    model_ref: &str,
    conversation: &mut Conversation,
    context_window: u64,
    (sent, arrived): (&rig_core::completion::CompletionRequest, u64),
) -> Result<(), ChatError> {
    let mut usage = rig_core::completion::Usage::new();
    usage.input_tokens = Some(context::request_tokens(sent));
    usage.output_tokens = Some(arrived / 4);
    let unpriced = crate::chat::pricing::settle(config_dir, model_ref, &mut usage);
    let priced = usage.cost.map_or(0.0, |cost| cost.total);
    conversation.usage.add_broken(priced, unpriced);
    store::save_conversation(config_dir, conversation)?;
    tell_usage(host, conversation, context_window);
    Ok(())
}

/// Tells the window what the chat has used, and a batch of sub-agents what this one has.
pub(super) fn tell_usage(host: &Arc<dyn Host>, conversation: &Conversation, context_window: u64) {
    host.emit(ChatEvent::Usage {
        conversation_id: conversation.id.clone(),
        usage: conversation.usage.clone(),
        context_window,
    });
}

/// The context of the model after a reply of `conversation`. A person's own server may
/// say it only now that it has loaded the model; `before` stands when nobody says better.
pub(super) async fn window_after(
    host: &Arc<dyn Host>,
    config_dir: &std::path::Path,
    model_ref: &str,
    conversation: &store::Conversation,
    before: u64,
) -> u64 {
    let cache = host.chat_state().part::<TurnStateCache>();
    let state = cache.at(config_dir);
    if conversation.usage.context_tokens > before {
        // Started again with a larger one.
        cache.doubt_window(model_ref);
    }
    state.learn_window(model_ref).await;
    state.own_window(model_ref).unwrap_or(before)
}

/// Notes how the call ended, for the status of its provider in Settings, and that the size of a
/// server that failed may have changed with a new start.
pub(super) fn record_end(
    host: &Arc<dyn Host>,
    model_ref: &str,
    error: Option<&rig_core::ProviderError>,
) {
    let calls = host
        .chat_state()
        .part::<crate::chat::last_calls::LastCalls>();
    calls.ended(model_ref, error);
    if error.is_some() {
        host.chat_state()
            .part::<TurnStateCache>()
            .doubt_window(model_ref);
    }
}

/// Keeps what streamed before the person stopped the turn or it failed, the thinking as well as
/// the words, and saves the conversation.
pub(super) fn keep_streamed(
    config_dir: &std::path::Path,
    id: &str,
    conversation: &mut Conversation,
    read: StreamRead,
) -> Result<(), ChatError> {
    if !read.thought.trim().is_empty() {
        let thought = store::CutThought {
            text: read.thought,
            ms: thought_millis(read.thinking),
        };
        let at = conversation.messages.len();
        conversation.cut_thoughts.push((at, thought));
    }
    if !read.text.trim().is_empty() {
        conversation.messages.push(Message::assistant(read.text));
        conversation
            .times
            .push((conversation.messages.len() - 1, Utc::now()));
    }
    conversation.updated_at = Utc::now();
    store::save_conversation(config_dir, conversation)?;
    // Saved: the checkpoint of what streamed is no longer needed.
    crate::chat::partials::clear(config_dir, id);
    Ok(())
}

/// Adds the reply to the chat, with how long the model thought; false when there is none.
pub(super) fn keep_reply(
    conversation: &mut Conversation,
    message: Option<Message>,
    thought_ms: Option<u32>,
) -> bool {
    conversation.updated_at = Utc::now();
    let Some(message) = message else {
        return false;
    };
    conversation.messages.push(message);
    if let Some(ms) = thought_ms {
        let at = conversation.messages.len() - 1;
        conversation.thought.push((at, ms));
    }
    true
}

/// The reply, with what the privacy filter had replaced put back, and the tools it calls.
pub(super) fn reply_of(
    response: &rig_core::completion::CompletionResponse,
    filter: bool,
    redactions: &privacy::Redactions,
) -> (Option<Message>, Vec<ToolCall>) {
    let message = response.message().map(|m| {
        if filter {
            privacy::restore_message(m, redactions)
        } else {
            m
        }
    });
    let calls = message
        .as_ref()
        .and_then(calls_in)
        .unwrap_or_else(|| response.tool_calls().cloned().collect());
    (message, calls)
}
