//! The cloud tier: Claude Haiku 5.5 (best on the Decision Index v2 and made for classification
//! and routing; report 05 §4.3, §8.2), asked for a probability per option in JSON, the way the
//! Decision Index asks language models. Cloud APIs do not give first-token probabilities.
//!
//! The model comes from the caller, connected through a provider the user set up; with none,
//! there is no cloud tier and nothing leaves the computer. No larger model is ever used here.

use std::time::Duration;

use async_trait::async_trait;
use rig_core::completion::message::Message;
use rig_core::completion::CompletionRequest;
use rig_core::operation::Completion;
use rig_core::DynModel;

use crate::chat::error::ChatError;

use super::{normalise, prompt_body, Guess, Question, State, PREAMBLE};

/// The one cloud model the Decisor uses.
pub(crate) const CLOUD_MODEL: &str = "claude-haiku-5-5";
const TIMEOUT: Duration = Duration::from_secs(20);
/// Room for the JSON of a few options.
const MAX_TOKENS: u64 = 300;

/// `vendor/claude-haiku-5-5`: Anthropic directly, or a gateway that serves it.
pub(crate) fn model_reference(vendor: &str) -> String {
    format!("{vendor}/{CLOUD_MODEL}")
}

/// A model that answers a prompt with text.
#[async_trait]
pub(crate) trait CloudModel: Send + Sync {
    async fn ask(&self, prompt: String) -> Result<String, ChatError>;
}

#[async_trait]
impl CloudModel for DynModel<Completion> {
    async fn ask(&self, prompt: String) -> Result<String, ChatError> {
        self.call(request(prompt))
            .await
            .map(|r| r.text())
            .map_err(ChatError::internal)
    }
}

fn request(prompt: String) -> CompletionRequest {
    CompletionRequest::new(Message::user(prompt)).max_tokens(MAX_TOKENS)
}

/// The cloud tier as the app uses it: each question it sends out is recorded in the activity log
/// (R6.11), for chat `conversation`.
pub(crate) struct Recorded {
    pub model: DynModel<Completion>,
    pub reference: String,
    pub config_dir: std::path::PathBuf,
    pub conversation: String,
}

#[async_trait]
impl CloudModel for Recorded {
    async fn ask(&self, prompt: String) -> Result<String, ChatError> {
        let request = request(prompt);
        // The local tier was asked first, and Private may be on since.
        if !crate::chat::connect::may_take_over(&self.config_dir, &self.reference) {
            return Err(ChatError::Invalid(
                crate::chat::connect::PRIVATE_CHAT.into(),
            ));
        }
        crate::chat::connect::record_egress(
            &self.config_dir,
            "decisor",
            &self.conversation,
            None,
            &self.reference,
            &request,
            Vec::new(),
        );
        self.model
            .call(request)
            .await
            .map(|r| r.text())
            .map_err(ChatError::internal)
    }
}

/// The prompt: the shared preamble and body, and the JSON reply asked for.
pub(crate) fn prompt(state: &State, question: &Question) -> String {
    format!(
        "{PREAMBLE} Reply with only a JSON object that maps each option number to the \
         probability that it is the right answer, summing to 1, for example \
         {{\"0\": 0.8, \"1\": 0.2}}.\n\n{}",
        prompt_body(state, question)
    )
}

/// The model's answer, or `None` when it fails, is late, or its reply cannot be read.
pub(crate) async fn guess(
    model: &dyn CloudModel,
    state: &State,
    question: &Question,
) -> Option<Guess> {
    let reply = match tokio::time::timeout(TIMEOUT, model.ask(prompt(state, question))).await {
        Ok(Ok(reply)) => reply,
        Ok(Err(e)) => {
            log::debug!(
                "the cloud Decisor tier failed: {}",
                cortex_kernel::provider_error::cleaned(&e)
            );
            return None;
        }
        Err(_) => {
            log::debug!("the cloud Decisor tier did not answer in time");
            return None;
        }
    };
    let probabilities = parse(&reply, question.options.len())?;
    let top = probabilities.iter().copied().fold(0.0, f64::max);
    Some(Guess {
        probabilities,
        reason: format!("{CLOUD_MODEL} is {:.0}% sure", top * 100.0),
    })
}

/// The first JSON object in `reply`, as probabilities over `n` options (keys are option numbers;
/// a missing one is 0), renormalised.
pub(crate) fn parse(reply: &str, n: usize) -> Option<Vec<f64>> {
    let start = reply.find('{')?;
    let end = reply.rfind('}')?;
    let object: serde_json::Map<String, serde_json::Value> =
        serde_json::from_str(reply.get(start..=end)?).ok()?;
    let mut values = vec![0.0; n];
    for (key, value) in object {
        let Ok(i) = key.trim().parse::<usize>() else {
            continue;
        };
        if let (Some(slot), Some(v)) = (values.get_mut(i), value.as_f64()) {
            *slot = v;
        }
    }
    normalise(&values, n)
}
