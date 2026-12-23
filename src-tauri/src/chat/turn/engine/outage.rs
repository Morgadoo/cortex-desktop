//! Waiting for a model's service that went away while a turn had work done (change
//! `long-outage`): for how long, how often it asks, and what may end a wait early.
//!
//! Two clocks tell the time. Tokio's stops while the computer sleeps, so a night with the lid
//! closed uses up neither the limit nor the turn's time. The wall clock does not, so the moment
//! of the next try, which the person was told, is kept across a sleep.

use super::finish::Retries;
use super::limits::TurnBudget;
use super::retry::asked_wait;
use super::*;
use crate::chat::turn::shared_budget::Idle;
use chrono::DateTime;
use cortex_kernel::provider_error::{standing, Standing};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;
use tokio::sync::Notify;
use tokio::time::Instant;

/// The longest interval between two tries.
const LONGEST: Duration = Duration::from_secs(300);
/// How often a wait looks at the wall clock, so that waking is noticed.
const GLANCE: Duration = Duration::from_secs(5);
/// How far the clocks must part to call it a sleep.
const ASLEEP: Duration = Duration::from_secs(30);

/// The turns waiting for their service, so that "Try now" can reach them. A sub-agent waits
/// under the chat whose turn started it.
#[derive(Default)]
pub struct Waits(Mutex<HashMap<String, (usize, Arc<Notify>)>>);

impl Waits {
    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, (usize, Arc<Notify>)>> {
        self.0.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn enter(self: &Arc<Self>, chat: &str) -> Waiting {
        let mut all = self.lock();
        let (waiting, call) = all.entry(chat.into()).or_default();
        *waiting += 1;
        Waiting {
            waits: self.clone(),
            chat: chat.into(),
            call: call.clone(),
        }
    }

    /// Has every wait of `chat` end now; false when it waits for nothing.
    pub(crate) fn try_now(&self, chat: &str) -> bool {
        let all = self.lock();
        let waiting = all.get(chat);
        if let Some((_, call)) = waiting {
            call.notify_waiters();
        }
        waiting.is_some()
    }
}

/// One wait, listed until it is dropped.
struct Waiting {
    waits: Arc<Waits>,
    chat: String,
    call: Arc<Notify>,
}

impl Drop for Waiting {
    fn drop(&mut self) {
        let mut all = self.waits.lock();
        if let Some((waiting, _)) = all.get_mut(&self.chat) {
            *waiting -= 1;
            if *waiting == 0 {
                all.remove(&self.chat);
            }
        }
    }
}

/// How a wait ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Ended {
    /// The next try is due.
    Due,
    /// The person asked for it now.
    Asked,
    /// It is due, and the computer slept meanwhile.
    Woke,
    /// The person stopped the turn.
    Stopped,
}

/// Waits `wait`, or less when `chat`'s "Try now" is pressed or the computer slept past the
/// moment. `now` is the wall clock.
pub(super) async fn pause(
    waits: &Arc<Waits>,
    chat: &str,
    wait: Duration,
    cancel: &mut watch::Receiver<bool>,
    now: impl Fn() -> DateTime<Utc>,
) -> Ended {
    let waiting = waits.enter(chat);
    let asked = waiting.call.notified();
    tokio::pin!(asked);
    // Listening from here on, not from the first time it is polled.
    asked.as_mut().enable();
    let (clock, wall) = (Instant::now(), now());
    loop {
        let left = wait.saturating_sub(clock.elapsed());
        tokio::select! {
            biased;
            _ = cancelled(cancel) => return Ended::Stopped,
            _ = &mut asked => return Ended::Asked,
            _ = tokio::time::sleep(left.min(GLANCE)) => {}
        }
        let passed = (now() - wall).to_std().unwrap_or_default();
        if passed.saturating_sub(clock.elapsed()) >= ASLEEP && passed >= wait {
            return Ended::Woke;
        }
        if clock.elapsed() >= wait || passed >= wait {
            return Ended::Due;
        }
    }
}

/// The time a service has been away, from the first call it failed to the next it answers.
pub(super) struct Outage {
    pub(super) since: DateTime<Utc>,
    clock: Instant,
    /// The power of two of the last interval, in seconds; none before the first.
    pace: Option<u32>,
    /// For how long in all it is waited for; known once the short attempts are over.
    limit: Option<Duration>,
    /// How much of this time was already left out of the turn's working time.
    excused: Duration,
    /// Keeps it out of the shared time of a batch of workers, from the first long wait on.
    idle: Option<Idle>,
}

impl Outage {
    pub(super) fn began() -> Self {
        Self {
            since: Utc::now(),
            clock: Instant::now(),
            pace: None,
            limit: None,
            excused: Duration::ZERO,
            idle: None,
        }
    }

    /// Leaves the time it has lasted out of `budget`, the calls nobody answered included.
    pub(super) fn excuse(&mut self, budget: &mut TurnBudget) {
        self.idle = self.idle.take().or_else(|| budget.idle());
        let passed = self.clock.elapsed();
        budget.not_worked(passed - self.excused);
        self.excused = passed;
    }

    /// The service sends something: the turn works again.
    pub(super) fn answering(&mut self) {
        self.idle = None;
    }

    /// The next interval of a turn with work done, after `attempt` attempts that ended with
    /// `error`; `None` when this failure does not pass by itself, or the limit has.
    pub(super) fn next(
        &mut self,
        error: &rig_core::ProviderError,
        attempt: u32,
        retries: &Retries,
        budget: &TurnBudget,
        config_dir: &std::path::Path,
    ) -> Option<Duration> {
        if !retries.work_done
            || !retries.worth_a_try(error)
            || standing(&error.to_string()).0 != Standing::MayPass
        {
            return None;
        }
        let passed = self.clock.elapsed();
        let limit = *self.limit.get_or_insert_with(|| {
            let minutes = crate::chat::code::load_settings(config_dir)
                .turn_limits
                .outage_minutes;
            let set = Duration::from_secs(u64::from(minutes) * 60);
            // A run with a deadline of its own ends with the service's error, before it.
            budget
                .deadline_left()
                .map_or(set, |left| set.min(passed + left))
        });
        // The last try is made when the limit is reached.
        let left = limit.checked_sub(passed).filter(|left| !left.is_zero())?;
        // On from where the short attempts stopped.
        let pace = self.pace.map_or(attempt, |last| last + 1);
        self.pace = Some(pace);
        let backoff = Duration::from_secs(2u64.saturating_pow(pace));
        // Never sooner than the service asked.
        let interval = backoff.max(asked_wait(error)).min(LONGEST);
        Some(interval.min(left))
    }

    /// The network takes a moment to come back after a sleep: small intervals again.
    pub(super) fn woke(&mut self) {
        self.pace = Some(0);
    }
}
