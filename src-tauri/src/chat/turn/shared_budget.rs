//! What a turn has left, shared with the `delegate` workers it starts (change
//! `shared-turn-budget`, R13.4c).
//!
//! Each worker used to run under a cap of its own, and the parent counted what they spent only
//! when the whole batch had ended: three workers under a USD 0.30 cap spent USD 1.69. Now the
//! workers of a batch draw on what the parent had left when the batch began, in money and in
//! time. Each worker's model call adds to one running sum as it completes, so the window shows
//! the parent's total live, and once the sum reaches what was left no worker starts another
//! call. What the calls already in flight cost is the only overshoot: one call per worker.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::Mutex;
use std::time::Duration;

use tokio::time::Instant;

use crate::chat::context::UsageTotals;

/// The budget a batch of workers shares with its parent turn.
#[derive(Debug)]
pub struct SharedBudget {
    /// What the parent had left, in US dollars, when the batch began; `None`: no money cap.
    left: Option<f64>,
    /// When the parent's time runs out; `None`: no time cap.
    deadline: Option<Instant>,
    /// The parent's usage when the batch began.
    base: UsageTotals,
    /// The parent's context window, for the usage the window is shown.
    pub(crate) window: u64,
    /// Each worker's usage so far, by its conversation.
    workers: Mutex<HashMap<String, UsageTotals>>,
    /// The time spent waiting for a model's service, which is not working time.
    idle: Mutex<IdleTime>,
    /// Whether the time runs out even while they wait: a headless run's limit.
    firm: bool,
}

/// Workers wait at the same time, so only the time with at least one waiting counts, once.
#[derive(Debug, Default)]
struct IdleTime {
    waiting: usize,
    since: Option<Instant>,
    before: Duration,
}

/// A worker's wait, until dropped.
#[derive(Debug)]
pub(crate) struct Idle(Arc<SharedBudget>);

impl Drop for Idle {
    fn drop(&mut self) {
        let mut idle = self.0.idle_time();
        idle.waiting -= 1;
        if idle.waiting == 0 {
            let waited = idle.since.take().map_or(Duration::ZERO, |s| s.elapsed());
            idle.before += waited;
        }
    }
}

impl SharedBudget {
    pub(crate) fn new(
        left: Option<f64>,
        deadline: Option<Instant>,
        base: UsageTotals,
        window: u64,
    ) -> Self {
        Self {
            left,
            deadline,
            base,
            window,
            workers: Mutex::new(HashMap::new()),
            idle: Mutex::default(),
            firm: false,
        }
    }

    /// The same budget, with a deadline that waiting does not move.
    pub(crate) fn firm(mut self, firm: bool) -> Self {
        self.firm = firm;
        self
    }

    /// No cap, for tests that start workers outside a turn.
    #[cfg(test)]
    pub(crate) fn unlimited() -> Self {
        Self::new(None, None, UsageTotals::default(), 0)
    }

    fn workers(&self) -> std::sync::MutexGuard<'_, HashMap<String, UsageTotals>> {
        self.workers.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Records `usage`, worker `id`'s whole usage so far, and gives the parent's total with every
    /// worker's counted.
    pub(crate) fn record(&self, id: &str, usage: &UsageTotals) -> UsageTotals {
        let mut workers = self.workers();
        workers.insert(id.to_string(), usage.clone());
        let mut total = self.base.clone();
        for worker in workers.values() {
            total.add_worker(worker);
        }
        total
    }

    fn idle_time(&self) -> std::sync::MutexGuard<'_, IdleTime> {
        self.idle.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// A worker starts to wait for its model's service.
    pub(crate) fn wait(self: &Arc<Self>) -> Idle {
        let mut idle = self.idle_time();
        idle.waiting += 1;
        idle.since.get_or_insert_with(Instant::now);
        drop(idle);
        Idle(self.clone())
    }

    /// For how long at least one worker waited.
    pub(crate) fn idled(&self) -> Duration {
        let idle = self.idle_time();
        idle.before + idle.since.map_or(Duration::ZERO, |s| s.elapsed())
    }

    /// The time left before a deadline that waiting does not move.
    pub(crate) fn deadline_left(&self) -> Option<Duration> {
        self.deadline
            .filter(|_| self.firm)
            .map(|end| end.saturating_duration_since(Instant::now()))
    }

    pub(crate) fn used(&self) -> bool {
        !self.workers().is_empty()
    }

    /// What the workers have spent so far, in US dollars, estimates included.
    pub(crate) fn spent(&self) -> f64 {
        self.workers().values().map(UsageTotals::charged).sum()
    }

    /// Whether the workers spent what the parent had left: no worker starts another call.
    pub(crate) fn money_gone(&self) -> bool {
        self.left.is_some_and(|left| self.spent() >= left)
    }

    /// Whether the parent's time ran out.
    pub(crate) fn time_gone(&self) -> bool {
        let idled = if self.firm {
            Duration::ZERO
        } else {
            self.idled()
        };
        self.deadline
            .is_some_and(|end| Instant::now() >= end + idled)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spending(cost: f64) -> UsageTotals {
        UsageTotals {
            estimated_cost: cost,
            input_tokens: 10,
            ..UsageTotals::default()
        }
    }

    #[test]
    fn workers_draw_on_one_sum() {
        let base = UsageTotals {
            cost: 0.2,
            input_tokens: 5,
            ..UsageTotals::default()
        };
        let shared = SharedBudget::new(Some(0.5), None, base, 1000);
        shared.record("a", &spending(0.2));
        assert!(!shared.money_gone());
        // A worker's later usage replaces its earlier one: it is cumulative.
        shared.record("a", &spending(0.3));
        let total = shared.record("b", &spending(0.2));
        assert!((shared.spent() - 0.5).abs() < 1e-9);
        assert!(shared.money_gone(), "the two together spent what was left");
        assert!(
            (total.charged() - 0.7).abs() < 1e-9,
            "the parent's own 0.2 too"
        );
        assert_eq!(total.input_tokens, 25);
        assert!(!shared.time_gone());
        assert!(!SharedBudget::unlimited().money_gone());
        let late = SharedBudget::new(None, Some(Instant::now()), UsageTotals::default(), 0);
        assert!(late.time_gone());
    }
}
