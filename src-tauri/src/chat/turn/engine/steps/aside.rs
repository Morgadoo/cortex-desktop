//! A question to the turn's model beside the chat: nothing of it joins the conversation, and what
//! it costs joins the turn.

use std::time::Duration;

use rig_core::completion::message::AssistantContent;
use rig_core::completion::CompletionResponse;

use super::*;

impl TurnSteps<'_> {
    /// The reply to `call`; `None` when it failed, took longer than `within`, the person stopped
    /// the turn or Private keeps the model out. The filter and Private count as they are now, so
    /// `call` comes as the chat has it.
    pub(in crate::chat::turn::engine) async fn ask_aside(
        &mut self,
        mut call: CompletionRequest,
        within: Duration,
    ) -> Option<CompletionResponse> {
        if !crate::chat::connect::may_take_over(&self.config_dir, &self.model_ref) {
            return None;
        }
        self.filter |= privacy::applies(&self.config_dir, &self.model_ref, None);
        if self.filter {
            privacy::redact_request(&mut call, &mut self.redactions);
            for message in &mut call.chat_history {
                hide_programs(Arc::make_mut(message), &mut self.redactions);
            }
        }
        crate::chat::connect::record_egress(
            &self.config_dir,
            "review",
            self.id,
            Some(self.run),
            &self.model_ref,
            &call,
            self.gate.sent(),
        );
        let call = prompt_cache(call, &self.model_ref);
        let began = std::time::Instant::now();
        let model = &self.model;
        // Streamed: a connection that is silent while the model thinks is dropped on the way.
        let streamed = async {
            let mut stream = model.stream(call)?;
            while stream.next().await.is_some() {}
            stream.finish().await
        };
        let reply = tokio::select! {
            _ = cancelled(&mut self.cancel) => return None,
            reply = tokio::time::timeout(within, streamed) => reply,
        };
        let Ok(mut finished) = reply else {
            warn!("chat turn: a question beside the chat took too long");
            return None;
        };
        // Traced as the step it belongs to, so that what a turn cost can be read in full.
        let step = store::last_prompt(&self.conversation).unwrap_or_default();
        let step = self.conversation.messages.iter().skip(step);
        let step = step.filter(|m| matches!(m, Message::Assistant(_))).count();
        let took = began.elapsed().as_millis() as u64;
        let (dir, model_ref) = (&self.config_dir, &self.model_ref);
        let estimate = price_and_trace(dir, self.run, step, model_ref, took, &mut finished);
        let response = match finished {
            Ok(response) => response,
            Err(e) => {
                warn!("chat turn: a question beside the chat got no answer: {e}");
                return None;
            }
        };
        let usage = &mut self.conversation.usage;
        // This call says nothing of how full the chat's own context is.
        let context = usage.context_tokens;
        usage.estimated_cost += estimate;
        usage.add(&response.usage);
        usage.context_tokens = context;
        tell_usage(self.host, &self.conversation, self.window);
        Some(response)
    }
}

/// Hides what is personal in the programs the model wrote and in what they printed.
fn hide_programs(message: &mut Message, hidden: &mut privacy::Redactions) {
    privacy::redact_results(std::slice::from_mut(message), &[sandbox::RUN_CODE], hidden);
    let Message::Assistant(reply) = message else {
        return;
    };
    let calls = reply.content.iter_mut().filter_map(|part| match part {
        AssistantContent::ToolCall(call) => Some(call),
        _ => None,
    });
    for value in calls.flat_map(|call| call.function.arguments.values_mut()) {
        if let Value::String(text) = value {
            *text = hidden.redact(text);
        }
    }
}

/// The places of a question, each filled once: what fills one may hold the name of another.
pub(super) fn filled(question: &str, places: &[(&str, &str)]) -> String {
    let mut text = String::new();
    let mut rest = question;
    for (place, with) in places {
        if let Some((before, after)) = rest.split_once(place) {
            text.push_str(before);
            text.push_str(with);
            rest = after;
        }
    }
    text + rest
}
