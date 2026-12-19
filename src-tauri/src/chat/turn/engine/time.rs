//! Telling the model how much of its run's time is left (change `harness-uplift-1`).
//!
//! Only a run that was given a limit (`--time-limit` of a headless code run) has a clock; a
//! turn in the app has a person to stop it. The marks are the kernel's
//! ([`cortex_kernel::clock`]); the wording is here.

use std::time::Duration;

use cortex_kernel::clock::{self, Mark};
use log::info;

use super::steps::TurnSteps;

/// Minutes, rounded down but never zero while time is left.
fn minutes(time: Duration) -> u64 {
    (time.as_secs() / 60).max(1)
}

/// What the model is told at `mark`, with `left` of `limit`.
fn time_note(mark: Mark, left: Duration, limit: Duration) -> String {
    let (left, limit) = (minutes(left), minutes(limit));
    let what = match mark {
        Mark::Half => {
            "If the main path does not work yet, take the simplest way that meets the task, \
             and leave refinements for the time that remains."
        }
        Mark::Late => {
            "Bring the work now to a state that counts as it is: what the task asks for in \
             place, saved, and committed or left running if the task asks for that. Then \
             improve only what the time allows, and give no command more time than is left."
        }
        Mark::Closing => {
            "Finish now: no new approach and no long command. Leave the files, the running \
             processes and the commits as the task asks, and give the final summary."
        }
    };
    format!(
        "[Note from the app, not from the user] About {left} of this run's {limit} minutes are \
         left; it is stopped when they end, and what is on disk and running then is the \
         result. {what}"
    )
}

impl TurnSteps<'_> {
    /// After a step: when the run passed a mark of its time, the next request says how much
    /// is left, after any note already waiting.
    pub(super) fn remind_of_time(&mut self) {
        let Some((elapsed, limit)) = self.budget.run_time() else {
            return;
        };
        let Some(mark) = self.clock.due(elapsed, limit) else {
            return;
        };
        info!("chat turn: told of the time ({mark:?})");
        let note = time_note(mark, limit.saturating_sub(elapsed), limit);
        self.note = Some(match self.note.take() {
            Some(waiting) => format!("{waiting}\n\n{note}"),
            None => note,
        });
    }

    /// Whether the run has time only to finish.
    pub(super) fn closing(&self) -> bool {
        self.budget
            .run_time()
            .is_some_and(|(elapsed, limit)| clock::closing(elapsed, limit))
    }

    /// Whether the run is past the point where a second reading of its work helps.
    pub(super) fn late(&self) -> bool {
        self.budget
            .run_time()
            .is_some_and(|(elapsed, limit)| clock::late(elapsed, limit))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_mark_says_the_time_left_and_what_it_asks() {
        let limit = Duration::from_secs(1800);
        let half = time_note(Mark::Half, Duration::from_secs(900), limit);
        assert!(half.contains("About 15 of this run's 30 minutes"), "{half}");
        assert!(half.contains("simplest way"));
        let late = time_note(Mark::Late, Duration::from_secs(450), limit);
        assert!(late.contains("About 7 of") && late.contains("counts as it is"));
        let closing = time_note(Mark::Closing, Duration::from_secs(40), limit);
        assert!(closing.contains("About 1 of") && closing.contains("Finish now"));
    }

    #[test]
    fn a_run_with_a_time_limit_is_told_it_from_the_start() {
        use super::super::prompt::unwatched_rules;
        use crate::chat::engine::Unwatched;
        let told = unwatched_rules(Unwatched::Container, Some(Duration::from_secs(1800)));
        assert!(told.contains("This run has 30 minutes and is stopped when they end"));
        assert!(!unwatched_rules(Unwatched::Container, None).contains("minutes"));
    }
}
