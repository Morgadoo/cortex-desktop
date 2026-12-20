//! The time a run has, as something the model is told while it passes (change
//! `harness-uplift-1`).
//!
//! A person with a deadline looks at the clock and plans by it. In the benchmark runs a model
//! that thinks at length did not know it had one: five of thirty fresh tasks were stopped by
//! the task's time limit in the middle of the work, one after six model calls in fifteen
//! minutes, one inside a single command that ran for nineteen. [`Clock`] says when a share of
//! the time has passed, each share once, so the turn can tell the model how much is left and
//! what that asks of it; [`closing`] says when no time is left for anything but the end.
//!
//! It speaks late, at three quarters and near the end. A first version also named the limit
//! in the prompt and at the half: runs told they had ninety minutes for a task that takes
//! fifteen thought twice as much for the same result. A deadline is said when it matters.
//!
//! The wording is the app's (`chat/turn/engine/time.rs`).

use std::time::Duration;

/// The shares of a run's time at which the model is told.
const LATE: f64 = 0.75;
const CLOSING: f64 = 0.88;

/// The share at which the turn takes the model's next step for its last, so the run ends with
/// an answer and not by being stopped.
pub const WRAP_UP: f64 = 0.94;

/// How far through its time a run is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Mark {
    /// Three quarters: time to hold a state that counts as it is.
    Late,
    /// Almost all: time to finish.
    Closing,
}

fn mark(elapsed: Duration, limit: Duration) -> Option<Mark> {
    let share = elapsed.as_secs_f64() / limit.as_secs_f64().max(1e-9);
    if share >= CLOSING {
        Some(Mark::Closing)
    } else if share >= LATE {
        Some(Mark::Late)
    } else {
        None
    }
}

/// Whether a run `elapsed` into its `limit` has time only to finish: no further check of the
/// work is worth what is left.
pub fn closing(elapsed: Duration, limit: Duration) -> bool {
    mark(elapsed, limit) == Some(Mark::Closing)
}

/// Whether a run `elapsed` into its `limit` is past the point where a second reading of its
/// work could still be acted on.
pub fn late(elapsed: Duration, limit: Duration) -> bool {
    mark(elapsed, limit) >= Some(Mark::Late)
}

/// The marks of a run's time already said to the model.
#[derive(Debug, Default)]
pub struct Clock {
    told: Option<Mark>,
}

impl Clock {
    /// The mark a run `elapsed` into its `limit` has reached, if the model was not told of it
    /// or of a later one. A run that jumps two marks in one step is told the later one only.
    pub fn due(&mut self, elapsed: Duration, limit: Duration) -> Option<Mark> {
        let reached = mark(elapsed, limit)?;
        if self.told >= Some(reached) {
            return None;
        }
        self.told = Some(reached);
        Some(reached)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn minutes(n: u64) -> Duration {
        Duration::from_secs(n * 60)
    }

    #[test]
    fn each_mark_is_said_once_as_the_time_passes() {
        let mut clock = Clock::default();
        let limit = minutes(20);
        assert_eq!(clock.due(minutes(3), limit), None);
        assert_eq!(
            clock.due(minutes(12), limit),
            None,
            "nothing is said while time is plenty"
        );
        assert_eq!(clock.due(minutes(15), limit), Some(Mark::Late));
        assert_eq!(clock.due(minutes(16), limit), None, "said already");
        assert_eq!(clock.due(minutes(18), limit), Some(Mark::Closing));
        assert_eq!(clock.due(minutes(19), limit), None);
    }

    #[test]
    fn a_step_that_jumps_two_marks_says_the_later_one() {
        let mut clock = Clock::default();
        assert_eq!(clock.due(minutes(19), minutes(20)), Some(Mark::Closing));
        assert_eq!(clock.due(minutes(19), minutes(20)), None);
    }

    #[test]
    fn late_and_closing_follow_the_shares() {
        let limit = minutes(100);
        assert!(!late(minutes(74), limit));
        assert!(late(minutes(75), limit));
        assert!(!closing(minutes(87), limit));
        assert!(closing(minutes(88), limit));
        assert!(late(minutes(95), limit), "closing is late too");
    }
}
