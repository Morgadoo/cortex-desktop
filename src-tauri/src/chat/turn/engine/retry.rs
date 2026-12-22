//! Making a failed model call again: the wait, and what the person waiting is told of it.

use super::finish::Retries;
use super::*;
use crate::chat::events::RetryReason;
use std::collections::HashMap;
use std::sync::Mutex;

/// The models each running turn called and gave up on, for its error event: the page marks them
/// when it offers another, and a profile's name does not say which model that was.
#[derive(Default)]
pub(super) struct FailedModels(Mutex<HashMap<String, Vec<String>>>);

impl FailedModels {
    pub(super) fn add(&self, conversation: &str, model: &str) {
        let mut all = self.0.lock().unwrap_or_else(|p| p.into_inner());
        all.entry(conversation.into())
            .or_default()
            .push(model.into());
    }

    /// The turn's list, which is then forgotten.
    pub(super) fn take(&self, conversation: &str) -> Vec<String> {
        let mut all = self.0.lock().unwrap_or_else(|p| p.into_inner());
        all.remove(conversation).unwrap_or_default()
    }
}

/// Records that the turn of `conversation` gave up on `model`, and passes the error on.
pub(super) fn gave_up(
    host: &Arc<dyn Host>,
    conversation: &str,
    model: &str,
    error: String,
) -> String {
    host.chat_state()
        .part::<FailedModels>()
        .add(conversation, model);
    error
}

/// Tells the window of the retries of one model call, and takes the notice back.
pub(super) struct RetryNotice<'a> {
    pub(super) host: &'a Arc<dyn Host>,
    pub(super) id: &'a str,
    /// Whether the window was told of a retry that has not ended.
    told: bool,
}

impl<'a> RetryNotice<'a> {
    pub(super) fn new(host: &'a Arc<dyn Host>, id: &'a str) -> Self {
        Self {
            host,
            id,
            told: false,
        }
    }

    /// Waits before the call that follows attempt number `attempt`, which failed with `error`.
    /// True when the user stopped the turn meanwhile.
    pub(super) async fn wait(
        &mut self,
        error: &rig_core::ProviderError,
        attempt: u32,
        retries: &Retries,
        cancel: &mut watch::Receiver<bool>,
    ) -> bool {
        let wait = std::time::Duration::from_secs(2u64.pow(attempt).min(60));
        warn!(
            "model call failed ({error}); retrying in {}s",
            wait.as_secs()
        );
        self.told = true;
        self.host.emit(ChatEvent::Retrying {
            conversation_id: self.id.into(),
            reason: retry_reason(error),
            attempt: attempt + 1,
            attempts: retries.attempts(),
            until: Utc::now().timestamp_millis() + wait.as_millis() as i64,
        });
        tokio::select! {
            _ = cancelled(cancel) => true,
            _ = tokio::time::sleep(wait) => false,
        }
    }

    /// Passes `item` on. The first thing the service sends after a retry ends the notice, even
    /// before the first word: a model may think in silence for a while.
    pub(super) fn answering<T, E>(&mut self, item: Option<Result<T, E>>) -> Option<Result<T, E>> {
        if matches!(item, Some(Ok(_))) {
            self.end();
        }
        item
    }

    /// Takes the notice back, when the window was given one.
    pub(super) fn end(&mut self) {
        if std::mem::take(&mut self.told) {
            self.host.emit(ChatEvent::RetryEnded {
                conversation_id: self.id.into(),
            });
        }
    }
}

/// What to tell the person waiting about the failure `error`, which is worth another try.
pub(super) fn retry_reason(error: &rig_core::ProviderError) -> RetryReason {
    let report = error.report();
    // Some services say it inside a stream they opened with 200, by code only.
    let code = report.code.unwrap_or_default().to_ascii_lowercase();
    let busy = [
        "rate_limit",
        "overloaded",
        "throttl",
        "exhausted",
        "too_many",
    ];
    match report.http_status {
        Some(429 | 503 | 529) => RetryReason::Busy,
        // A gateway that got no answer from the service behind it.
        Some(408 | 502 | 504) => RetryReason::Unreachable,
        _ if busy.iter().any(|mark| code.contains(mark)) => RetryReason::Busy,
        Some(_) => RetryReason::Failing,
        None => match error {
            rig_core::ProviderError::Http(_)
            | rig_core::ProviderError::Truncated
            | rig_core::ProviderError::Stalled(_) => RetryReason::Unreachable,
            _ => RetryReason::Failing,
        },
    }
}
