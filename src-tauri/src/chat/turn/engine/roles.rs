//! Whether a request may hold a message of the user's right after a tool's results.
//!
//! Most services take one, and a model follows it there; inside the result it reads it as text the
//! tool brought. Mistral's chat template refuses it, on its own service and on a server of the
//! user's, where a model can go by any name: there the first refusal says so.

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

use rig_core::completion::CompletionRequest;

/// The models that refused it since the app started.
#[derive(Default)]
pub(super) struct Strict(Mutex<BTreeSet<String>>);

impl Strict {
    fn refused_before(&self, model: &str) -> bool {
        let name = model.to_ascii_lowercase();
        // Mistral, Ministral, Magistral, Devstral, Codestral; Mixtral, Pixtral, Voxtral.
        let known = name.contains("stral") || name.contains("xtral");
        known
            || self
                .0
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .contains(model)
    }

    /// `call` in the order `model` takes.
    pub(super) fn ordered(&self, mut call: CompletionRequest, model: &str) -> CompletionRequest {
        if self.refused_before(model) {
            let history = std::mem::take(&mut call.chat_history);
            let history = history.into_iter().map(Arc::unwrap_or_clone).collect();
            let history = super::context::alternate_roles(history);
            call.chat_history = history.into_iter().map(Arc::new).collect();
        }
        call
    }

    /// Whether `error` says that `model` refuses the order of the messages, which was not known:
    /// the same request is worth sending again, in the strict order.
    pub(super) fn learned(&self, model: &str, error: &rig_core::ProviderError) -> bool {
        let report = error.report();
        let body = report.provider_response_body().unwrap_or_default();
        let said = format!("{error} {body}").to_ascii_lowercase();
        let of_the_order = said.contains("must alternate") || said.contains("after role");
        if !of_the_order || self.refused_before(model) {
            return false;
        }
        let mut models = self.0.lock().unwrap_or_else(|p| p.into_inner());
        models.insert(model.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::super::context;
    use super::*;
    use rig_core::completion::message::{CallId, Message, ToolName};

    #[test]
    fn mistral_s_models_get_the_strict_order_and_others_once_they_ask() {
        let strict = Strict::default();
        let ran = ToolName::new("run").unwrap();
        let result = Message::tool_result(CallId::from_wire("c"), ran, "ok");
        let sent = |model: &str| {
            let call = CompletionRequest::new(Message::user("and be brief")).messages([
                Message::user("go"),
                Message::assistant("look"),
                result.clone(),
            ]);
            let messages = strict.ordered(call, model).chat_history;
            let text = |m: &Arc<Message>| context::message_text(m);
            messages.iter().map(text).collect::<Vec<_>>()
        };
        for model in ["mistral/large", "llamacpp/Devstral-Small", "ollama/mixtral"] {
            assert_eq!(sent(model), ["go", "look", ""], "{model}");
        }
        let model = "llamacpp/local-model";
        assert_eq!(sent(model), ["go", "look", "", "and be brief"]);
        let error = |text: &str| rig_core::ProviderError::Provider(text.into());
        assert!(!strict.learned(model, &error("the model is overloaded")));
        assert!(strict.learned(model, &error("Unexpected role 'user' after role 'tool'")));
        assert_eq!(sent(model), ["go", "look", ""]);
        assert!(
            !strict.learned(model, &error("roles must alternate")),
            "said once"
        );
    }
}
