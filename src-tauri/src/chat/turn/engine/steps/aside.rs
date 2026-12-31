//! A question to the turn's model beside the chat: nothing of it joins the conversation, and what
//! it costs joins the turn.

use std::time::Duration;

use rig_core::completion::CompletionResponse;

use super::*;

impl TurnSteps<'_> {
    /// The reply to `call`; `None` when it failed, took longer than `within` or the person
    /// stopped the turn.
    pub(super) async fn ask_aside(
        &mut self,
        call: CompletionRequest,
        within: Duration,
    ) -> Option<CompletionResponse> {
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
        let model = &self.model;
        // Streamed: a connection that is silent while the model thinks is dropped on the way.
        let streamed = async {
            let mut stream = model.stream(call).ok()?;
            while stream.next().await.is_some() {}
            stream.finish().await.ok()
        };
        let reply = tokio::select! {
            _ = cancelled(&mut self.cancel) => return None,
            reply = tokio::time::timeout(within, streamed) => reply.ok().flatten(),
        };
        let Some(mut response) = reply else {
            warn!("chat turn: a question beside the chat got no answer");
            return None;
        };
        let usage = &mut self.conversation.usage;
        // This call says nothing of how full the chat's own context is.
        let context = usage.context_tokens;
        usage.estimated_cost +=
            crate::chat::pricing::settle(&self.config_dir, &self.model_ref, &mut response.usage);
        usage.add(&response.usage);
        usage.context_tokens = context;
        tell_usage(self.host, &self.conversation, self.window);
        Some(response)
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
