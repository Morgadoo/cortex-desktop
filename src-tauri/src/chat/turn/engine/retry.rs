//! Making a failed model call again: the wait, and what the person waiting is told of it. The
//! long wait of a turn with work done is [`super::outage`]'s.

use super::finish::Retries;
use super::limits::TurnBudget;
use super::outage::{self, Ended, Outage};
use super::*;
use crate::chat::events::RetryReason;
use cortex_kernel::provider_error::Here;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;

/// How often one step starts a reply again that had begun and broke off, whatever the model. The
/// service answered, so it may charge for every start.
const RESTARTS: u32 = 2;

/// The failed calls of one step.
#[derive(Default)]
pub(super) struct FailedCalls {
    /// Those nobody answered since the last that was, which cost nothing.
    pub(super) unanswered: u32,
    /// Those whose reply began and broke off.
    broken: u32,
}

/// What follows a failed call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Next {
    /// The same call in a moment, as this attempt's successor, of so many.
    Again { attempt: u32, attempts: u32 },
    /// The backup model.
    Backup,
    /// The long wait, where the turn and the failure allow one.
    Wait,
    /// The turn ends with the error.
    End,
}

impl FailedCalls {
    /// Counts the call that failed with `error` after `read`, and says what follows it.
    pub(super) fn next(
        &mut self,
        error: &rig_core::ProviderError,
        read: &StreamRead,
        retries: &Retries,
        backup: bool,
    ) -> Next {
        let worth = retries.worth_a_try(error);
        if !read.begun {
            self.unanswered += 1;
            return match self.unanswered {
                attempt if worth && attempt < retries.attempts() => Next::Again {
                    attempt,
                    attempts: retries.attempts(),
                },
                _ if backup => Next::Backup,
                _ => Next::Wait,
            };
        }
        self.unanswered = 0;
        self.broken += 1;
        if self.broken > RESTARTS || (read.anything && !retries.restarts()) {
            Next::End
        } else if backup && (!worth || self.broken == RESTARTS) {
            // The last start is the backup's.
            Next::Backup
        } else if worth {
            Next::Again {
                attempt: self.broken,
                attempts: RESTARTS + 1,
            }
        } else {
            Next::End
        }
    }

    /// How often the reply broke off, once that is why it is not started again.
    pub(super) fn breaks(&self) -> Option<u32> {
        (self.broken > RESTARTS).then_some(self.broken)
    }
}

/// How a turn that failed gave up, for its error event.
#[derive(Default)]
pub(super) struct GaveUp {
    /// The models it called: the page marks them when it offers another, and a profile's name
    /// does not say which model that was.
    pub(super) models: Vec<String>,
    /// [`FailedCalls::breaks`] of its last step.
    pub(super) breaks: Option<u32>,
}

/// How each running turn gave up.
#[derive(Default)]
pub(super) struct FailedModels(Mutex<HashMap<String, GaveUp>>);

impl FailedModels {
    fn add(&self, conversation: &str, model: &str, breaks: Option<u32>) {
        let mut all = self.0.lock().unwrap_or_else(|p| p.into_inner());
        let failed = all.entry(conversation.into()).or_default();
        // A model is tried again when the backup cannot be connected.
        if !failed.models.iter().any(|known| known == model) {
            failed.models.push(model.into());
        }
        failed.breaks = breaks;
    }

    /// The turn's record, which is then forgotten.
    pub(super) fn take(&self, conversation: &str) -> GaveUp {
        let mut all = self.0.lock().unwrap_or_else(|p| p.into_inner());
        all.remove(conversation).unwrap_or_default()
    }
}

/// Records that the turn of `conversation` gave up on `model` after `calls`, and passes the
/// error on.
pub(super) fn gave_up(
    host: &Arc<dyn Host>,
    conversation: &str,
    model: &str,
    calls: &FailedCalls,
    error: &rig_core::ProviderError,
) -> String {
    host.chat_state()
        .part::<FailedModels>()
        .add(conversation, model, calls.breaks());
    error.to_string()
}

/// How long the service asked to be left alone (`Retry-After`, in seconds or as a date), or no
/// time when it did not. Each wait holds it to its own longest.
pub(super) fn asked_wait(error: &rig_core::ProviderError) -> Duration {
    let asked = error.report().retry_after(std::time::SystemTime::now());
    asked.unwrap_or_default()
}

/// Tells the window of the retries of one model call, and takes the notice back.
pub(super) struct RetryNotice<'a> {
    pub(super) host: &'a Arc<dyn Host>,
    pub(super) id: &'a str,
    /// The model that is asked.
    model: String,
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
    pub(super) fn new(host: &'a Arc<dyn Host>, id: &'a str, model: &str) -> Self {
        Self {
            host,
            id,
            model: model.into(),
            told: false,
            away: None,
            shown: Shown::default(),
        }
    }

    /// The backup model `model` is asked from now on.
    pub(super) fn moved_to(&mut self, model: &str) {
        self.end();
        self.model = model.into();
    }

    /// The service answered and then broke off: if it is silent from now on, that is news.
    pub(super) fn broke_off(&mut self) {
        self.away = None;
    }

    /// Waits before the call that follows attempt number `attempt` of `attempts`, which failed
    /// with `error`. True when the user stopped the turn meanwhile.
    pub(super) async fn wait(
        &mut self,
        error: &rig_core::ProviderError,
        attempt: u32,
        attempts: u32,
        cancel: &mut watch::Receiver<bool>,
    ) -> bool {
        self.away.get_or_insert_with(Outage::began);
        let backoff = Duration::from_secs(2u64.pow(attempt));
        let wait = backoff.max(asked_wait(error)).min(Duration::from_secs(60));
        self.tell(error, attempt, attempts, wait, None);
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
            "model call failed: {}; retrying in {}s",
            cleaned(error),
            wait.as_secs()
        );
        self.told = true;
        // The notice first: the words must not go from the screen with nothing said about it.
        self.forget_saved();
        self.next_at(error, attempt, attempts, wait, since);
        self.withdraw();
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
        let dir = self.host.config_dir().ok();
        let here = dir.and_then(|dir| runs_here(&dir, &self.model));
        self.host.emit(ChatEvent::Retrying {
            conversation_id: self.id.into(),
            reason: match here {
                Some(here) => reason_here(error, here),
                None => retry_reason(error),
            },
            attempt: attempt + 1,
            attempts,
            until: Utc::now().timestamp_millis() + wait.as_millis() as i64,
            since,
        });
    }

    /// Has the window drop the words of a call that broke off: the next one starts over.
    pub(super) fn withdraw(&mut self) {
        self.forget_saved();
        let Shown { text, reasoning } = std::mem::take(&mut self.shown);
        if text + reasoning > 0 {
            self.host.emit(ChatEvent::Withdrawn {
                conversation_id: self.id.into(),
                text,
                reasoning,
            });
        }
    }

    /// Takes those words off the disk, so that a chat closed now does not go on from them.
    fn forget_saved(&self) {
        if self.shown.text > 0 {
            if let Ok(dir) = self.host.config_dir() {
                crate::chat::partials::clear(&dir, self.id);
            }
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

/// [`retry_reason`] for a model on this computer, where there is no service. A server the person
/// connected may be a gateway to one: what it says of being busy, or of getting no answer from
/// behind it, stays as it is.
pub(super) fn reason_here(error: &rig_core::ProviderError, here: Here) -> RetryReason {
    let of_a_service = match retry_reason(error) {
        RetryReason::Busy => true,
        RetryReason::Unreachable => error.report().http_status.is_some(),
        _ => false,
    };
    match here {
        Here::OwnServer if of_a_service => retry_reason(error),
        _ => RetryReason::OnThisComputer,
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
