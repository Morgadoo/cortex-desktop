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
) {
    crate::chat::connect::record_egress(
        config_dir,
        "turn",
        id,
        Some(run),
        model_ref,
        call,
        gate.sent(),
    );
}

/// Prices a finished call that its provider did not price, by its maker's or the person's price
/// (change `agent-computer-ux`), then traces it; what it costs at the conservative price when
/// nobody prices its model. `failure`: whether a failed call may be retried.
pub(super) fn price_and_trace(
    config_dir: &std::path::Path,
    run: &str,
    step: usize,
    model_ref: &str,
    took_ms: u64,
    usage: Option<&mut rig_core::completion::Usage>,
    failure: Option<bool>,
) -> f64 {
    let mut estimate = 0.0;
    let usage = usage.map(|usage| {
        estimate = crate::chat::pricing::settle(config_dir, model_ref, usage);
        &*usage
    });
    let outcome = failure.map(|retry| if retry { "transient" } else { "failed" });
    crate::chat::traces::model_call(config_dir, run, step, model_ref, took_ms, usage, outcome);
    estimate
}

/// Notes how the call ended, for the status of its provider in Settings.
pub(super) fn record_end(
    host: &Arc<dyn Host>,
    model_ref: &str,
    error: Option<&rig_core::ProviderError>,
) {
    let calls = host
        .chat_state()
        .part::<crate::chat::last_calls::LastCalls>();
    calls.ended(model_ref, error);
}

/// Keeps what streamed before the person stopped the turn, and saves the conversation.
pub(super) fn keep_cancelled(
    config_dir: &std::path::Path,
    id: &str,
    conversation: &mut Conversation,
    streamed_text: String,
) -> Result<(), ChatError> {
    if !streamed_text.trim().is_empty() {
        conversation
            .messages
            .push(Message::assistant(streamed_text));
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
