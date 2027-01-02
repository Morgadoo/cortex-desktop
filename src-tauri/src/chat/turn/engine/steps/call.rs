//! What one model call of a step leaves behind: its record before it goes out, its price and
//! trace, the reply read back, and what is kept when the person stops it.

use tokio::time::Instant;

use super::super::retry::retry_reason;
use super::*;
use crate::chat::events::RetryReason;
use crate::chat::traces;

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

/// One attempt of a model call, traced once: when it ends, when Cortex gives up on it, or as stopped
/// when the person ends it and it is dropped.
pub(in crate::chat::turn::engine) struct Attempt<'a> {
    config_dir: &'a std::path::Path,
    run: &'a str,
    call: traces::ModelCall,
    began: Instant,
    open: bool,
}

impl<'a> Attempt<'a> {
    /// `after`: when the attempt before it ended.
    pub(in crate::chat::turn::engine) fn begin(
        config_dir: &'a std::path::Path,
        (run, step): (&'a str, usize),
        model_ref: &str,
        after: Option<Instant>,
    ) -> Self {
        let began = Instant::now();
        let waited = after.map_or(0, |after| (began - after).as_millis() as u64);
        let call = traces::ModelCall {
            step,
            model: model_ref.into(),
            wait_before_ms: Some(waited),
            outcome: "stopped",
            ..Default::default()
        };
        Self {
            config_dir,
            run,
            call,
            began,
            open: true,
        }
    }

    /// The first piece of the reply came `at`.
    pub(in crate::chat::turn::engine) fn piece(&mut self, at: Instant) {
        let ms = (at - self.began).as_millis() as u64;
        self.call.first_ms.get_or_insert(ms);
    }

    /// Nothing was sent: there is nothing to trace.
    pub(super) fn not_sent(&mut self) {
        self.open = false;
    }

    /// Prices a finished call that its provider did not price, by its maker's or the person's price
    /// (change `agent-computer-ux`), then traces it; what it costs at the conservative price when
    /// nobody prices its model.
    pub(in crate::chat::turn::engine) fn end(
        &mut self,
        finished: &mut Result<rig_core::completion::CompletionResponse, rig_core::ProviderError>,
    ) -> f64 {
        let response = match finished {
            Ok(response) => response,
            Err(e) => {
                self.failed(match retry_reason(e) {
                    RetryReason::Busy => "busy",
                    RetryReason::Unreachable => "unreachable",
                    _ => "failed",
                });
                return 0.0;
            }
        };
        let (dir, usage) = (self.config_dir, &mut response.usage);
        let estimate = crate::chat::pricing::settle(dir, &self.call.model, usage);
        self.call = traces::spending(std::mem::take(&mut self.call), usage, estimate, false);
        self.call.outcome = "ok";
        self.trace();
        estimate
    }

    /// Cortex waited as long as it waits, and lets go of it.
    pub(in crate::chat::turn::engine) fn gave_up(&mut self) {
        self.failed("timeout");
    }

    fn failed(&mut self, kind: &'static str) {
        (self.call.outcome, self.call.error) = ("failed", Some(kind));
        self.trace();
    }

    fn trace(&mut self) {
        if std::mem::take(&mut self.open) {
            self.call.millis = self.began.elapsed().as_millis() as u64;
            traces::model_call(self.config_dir, self.run, &self.call);
        }
    }
}

impl Drop for Attempt<'_> {
    fn drop(&mut self) {
        self.trace();
    }
}

/// Counts what a call that broke off cost: its service charges for it all the same. What the
/// service itself counted is dropped with the failed reply (rig), so the tokens are estimated from
/// what was `sent` and what had `arrived`, in bytes. Saved at once, since a long wait may follow.
pub(super) fn count_broken(
    host: &Arc<dyn Host>,
    attempt: &mut Attempt<'_>,
    conversation: &mut Conversation,
    context_window: u64,
    (sent, arrived): (&rig_core::completion::CompletionRequest, u64),
) -> Result<(), ChatError> {
    let mut usage = rig_core::completion::Usage::new();
    usage.input_tokens = Some(context::request_tokens(sent));
    usage.output_tokens = Some(arrived / 4);
    let config_dir = attempt.config_dir;
    let unpriced = crate::chat::pricing::settle(config_dir, &attempt.call.model, &mut usage);
    let priced = usage.cost.map_or(0.0, |cost| cost.total);
    attempt.call = traces::spending(std::mem::take(&mut attempt.call), &usage, unpriced, true);
    attempt.failed("broke_off");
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

/// Puts `call` through the personal-data filter when it was turned on after the call was made.
pub(super) fn filter_from_now(
    config_dir: &std::path::Path,
    model_ref: &str,
    call: &mut CompletionRequest,
    redactions: &mut privacy::Redactions,
    filter: &mut bool,
) {
    if !*filter && privacy::applies(config_dir, model_ref, None) {
        *redactions = privacy::filter(config_dir, model_ref, call, true);
        *filter = true;
    }
}

/// The tool calls in an assistant message; `None` for any other message.
pub(super) fn calls_in(message: &Message) -> Option<Vec<ToolCall>> {
    let Message::Assistant(a) = message else {
        return None;
    };
    Some(
        a.content
            .iter()
            .filter_map(|c| match c {
                rig_core::completion::message::AssistantContent::ToolCall(call) => {
                    Some(call.clone())
                }
                _ => None,
            })
            .collect(),
    )
}
