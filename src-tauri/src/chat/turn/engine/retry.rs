//! Making a failed model call again: the wait, and what the person waiting is told of it. The
//! long wait of a turn with work done is [`super::outage`]'s.

use super::finish::Retries;
use super::limits::TurnBudget;
use super::outage::{self, Ended, Outage};
use super::*;
use crate::chat::events::RetryReason;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;

/// The models each running turn called and gave up on, for its error event: the page marks them
/// when it offers another, and a profile's name does not say which model that was.
#[derive(Default)]
pub(super) struct FailedModels(Mutex<HashMap<String, Vec<String>>>);

impl FailedModels {
    pub(super) fn add(&self, conversation: &str, model: &str) {
        let mut all = self.0.lock().unwrap_or_else(|p| p.into_inner());
        let failed = all.entry(conversation.into()).or_default();
        // A model is tried again when the backup cannot be connected.
        if !failed.iter().any(|known| known == model) {
            failed.push(model.into());
        }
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
    /// Since the first failure, until the service answers or another model takes over.
    away: Option<Outage>,
    /// What the call under way has streamed, to be taken back if it breaks off.
    pub(super) shown: Shown,
}

/// The words and thoughts of one call the window was given, in its units (UTF-16).
#[derive(Default, Clone, Copy)]
pub(super) struct Shown {
    pub(super) text: u32,
    pub(super) reasoning: u32,
}

/// `text`'s length as the window counts it.
pub(super) fn units(text: &str) -> u32 {
    text.encode_utf16().count() as u32
}

impl<'a> RetryNotice<'a> {
    pub(super) fn new(host: &'a Arc<dyn Host>, id: &'a str) -> Self {
        Self {
            host,
            id,
            told: false,
            away: None,
            shown: Shown::default(),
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
        self.away.get_or_insert_with(Outage::began);
        let wait = Duration::from_secs(2u64.pow(attempt).min(60));
        self.tell(error, attempt, retries.attempts(), wait, None);
        self.pause(wait, cancel).await == Ended::Stopped
    }

    /// Once those attempts are over: how long to wait before asking again, when the turn has
    /// work done and the failure may pass by itself ([`Outage::next`]).
    pub(super) fn long_wait(
        &mut self,
        error: &rig_core::ProviderError,
        attempt: u32,
        retries: &Retries,
        budget: &TurnBudget,
        config_dir: &std::path::Path,
    ) -> Option<Duration> {
        self.away
            .get_or_insert_with(Outage::began)
            .next(error, attempt, retries, budget, config_dir)
    }

    /// Sits out a [`RetryNotice::long_wait`], which is not working time of `budget`. True when
    /// the user stopped the turn meanwhile.
    pub(super) async fn wait_long(
        &mut self,
        error: &rig_core::ProviderError,
        attempt: u32,
        wait: Duration,
        budget: &mut TurnBudget,
        cancel: &mut watch::Receiver<bool>,
    ) -> bool {
        let mut away = self.away.take().unwrap_or_else(Outage::began);
        let since = Some(away.since.timestamp_millis());
        self.tell(error, attempt, 0, wait, since);
        away.excuse(budget);
        let ended = self.pause(wait, cancel).await;
        away.excuse(budget);
        match ended {
            // The window counted to a later moment.
            Ended::Asked => self.next_at(error, attempt, 0, Duration::ZERO, since),
            Ended::Woke => away.woke(),
            Ended::Due | Ended::Stopped => {}
        }
        self.away = Some(away);
        ended == Ended::Stopped
    }

    async fn pause(&self, wait: Duration, cancel: &mut watch::Receiver<bool>) -> Ended {
        let (waits, chat) = self.host.waits(self.id);
        outage::pause(&waits, &chat, wait, cancel, Utc::now).await
    }

    fn tell(
        &mut self,
        error: &rig_core::ProviderError,
        attempt: u32,
        attempts: u32,
        wait: Duration,
        since: Option<i64>,
    ) {
        warn!(
            "model call failed ({error}); retrying in {}s",
            wait.as_secs()
        );
        self.told = true;
        self.withdraw();
        self.next_at(error, attempt, attempts, wait, since);
    }

    /// Tells the window that the call after `attempt` is made in `wait`.
    fn next_at(
        &self,
        error: &rig_core::ProviderError,
        attempt: u32,
        attempts: u32,
        wait: Duration,
        since: Option<i64>,
    ) {
        self.host.emit(ChatEvent::Retrying {
            conversation_id: self.id.into(),
            reason: retry_reason(error),
            attempt: attempt + 1,
            attempts,
            until: Utc::now().timestamp_millis() + wait.as_millis() as i64,
            since,
        });
    }

    /// Has the window drop the words of a call that broke off: the next one starts over.
    fn withdraw(&mut self) {
        let Shown { text, reasoning } = std::mem::take(&mut self.shown);
        if text > 0 {
            // Nor does a chat closed meanwhile go on from them.
            if let Ok(dir) = self.host.config_dir() {
                crate::chat::partials::clear(&dir, self.id);
            }
        }
        if text + reasoning > 0 {
            self.host.emit(ChatEvent::Withdrawn {
                conversation_id: self.id.into(),
                text,
                reasoning,
            });
        }
    }

    /// Passes `item` on. The first thing the service sends after a retry ends the notice, even
    /// before the first word: a model may think in silence for a while.
    pub(super) fn answering<T, E>(&mut self, item: Option<Result<T, E>>) -> Option<Result<T, E>> {
        if matches!(item, Some(Ok(_))) {
            if let Some(away) = &mut self.away {
                away.answering();
            }
            self.take_back();
        }
        item
    }

    /// Another model takes over: a failure of its own is news.
    pub(super) fn end(&mut self) {
        self.away = None;
        self.withdraw();
        self.take_back();
    }

    /// Takes the notice back, when the window was given one. The service may yet break off.
    fn take_back(&mut self) {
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
