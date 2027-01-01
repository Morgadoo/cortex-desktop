//! Where the store takes what a registry says of a package from (design D5 of `trusted-packages`):
//! chosen from plain facts, without asking or reading anything.

use std::time::Duration;

use chrono::TimeDelta;

/// For so long a registry's answer is used again before it is asked once more.
const FRESH: TimeDelta = TimeDelta::minutes(10);
/// For so long a registry is not asked again for a version that its answer does not have, nor tried
/// again when it could not be reached.
pub(super) const LATELY: Duration = Duration::from_secs(60);

pub(super) const AWAY: &str = "its registry could not be reached";

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Facts {
    /// Why no request may leave: Private, or a chat with confidential content.
    pub(super) stays: Option<&'static str>,
    /// Since its registry could not be reached.
    pub(super) away: Option<Duration>,
    /// Since the kept answer came: less than nothing when the clock was wrong.
    pub(super) age: Option<TimeDelta>,
    /// The kept answer does not have the version that a tool asked for.
    pub(super) lacks: bool,
    /// Since the registry was last asked about this package for such a version.
    pub(super) again: Option<Duration>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Source {
    Registry,
    /// Answered a short time ago.
    Kept,
    /// Of any age, for the files that are stored: the registry cannot be asked, and why.
    Stored(&'static str),
    Nowhere(&'static str),
}

pub(super) fn choose(facts: &Facts) -> Source {
    let lately = |since: Option<Duration>| since.is_some_and(|since| since < LATELY);
    let cannot = facts.stays.or(lately(facts.away).then_some(AWAY));
    match (cannot, facts.age) {
        (Some(why), Some(_)) => Source::Stored(why),
        (Some(why), None) => Source::Nowhere(why),
        (None, Some(age)) if (TimeDelta::zero()..FRESH).contains(&age) => {
            match facts.lacks && !lately(age.to_std().ok()) && !lately(facts.again) {
                true => Source::Registry,
                false => Source::Kept,
            }
        }
        (None, _) => Source::Registry,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Source::{Kept, Nowhere, Registry, Stored};

    const PRIVATE: &str = "Private is on";

    #[test]
    fn each_case_has_its_source() {
        // Seconds: why it stays, unreached since, age of the answer, lacks the version, asked again.
        type Case = (
            Option<&'static str>,
            Option<u64>,
            Option<i64>,
            bool,
            Option<u64>,
        );
        let cases: [(Case, Source); 24] = [
            // Nothing is kept.
            ((None, None, None, false, None), Registry),
            ((None, None, None, true, Some(1)), Registry),
            // Ten minutes.
            ((None, None, Some(0), false, None), Kept),
            ((None, None, Some(599), false, None), Kept),
            ((None, None, Some(600), false, None), Registry),
            ((None, None, Some(40_000_000), false, None), Registry),
            // It came at a time that is still to come.
            ((None, None, Some(-1), false, None), Registry),
            ((None, None, Some(-90_000), true, Some(1)), Registry),
            // It lacks the version: again at once, and once a minute.
            ((None, None, Some(60), true, None), Registry),
            ((None, None, Some(59), true, None), Kept),
            ((None, None, Some(300), true, Some(59)), Kept),
            ((None, None, Some(300), true, Some(60)), Registry),
            ((None, None, Some(700), true, Some(5)), Registry),
            // Asked again for another version says nothing of one that is there.
            ((None, None, Some(300), false, Some(300)), Kept),
            // The registry was not reached: of any age, and tried again after a minute.
            ((None, Some(0), Some(5), false, None), Stored(AWAY)),
            ((None, Some(59), Some(90_000), false, None), Stored(AWAY)),
            ((None, Some(59), Some(-90_000), true, None), Stored(AWAY)),
            ((None, Some(59), None, false, None), Nowhere(AWAY)),
            ((None, Some(60), Some(90_000), false, None), Registry),
            ((None, Some(60), Some(300), false, None), Kept),
            // Private: of any age, whatever else is so.
            ((Some(PRIVATE), None, Some(5), false, None), Stored(PRIVATE)),
            (
                (Some(PRIVATE), None, Some(90_000), true, None),
                Stored(PRIVATE),
            ),
            (
                (Some(PRIVATE), Some(1), Some(5), false, None),
                Stored(PRIVATE),
            ),
            ((Some(PRIVATE), Some(1), None, true, None), Nowhere(PRIVATE)),
        ];
        for ((stays, away, age, lacks, again), source) in cases {
            let facts = Facts {
                stays,
                away: away.map(Duration::from_secs),
                age: age.map(TimeDelta::seconds),
                lacks,
                again: again.map(Duration::from_secs),
            };
            assert_eq!(choose(&facts), source, "{facts:?}");
        }
    }

    /// Whatever the facts are, nothing is asked while something says that it stays.
    #[test]
    fn no_fact_makes_a_request_leave_that_has_to_stay() {
        for bits in 0..16 {
            let is = |bit: u32| bits & (1 << bit) != 0;
            let facts = Facts {
                stays: Some(PRIVATE),
                away: is(0).then_some(Duration::ZERO),
                age: is(1).then_some(TimeDelta::zero()),
                lacks: is(2),
                again: is(3).then_some(Duration::ZERO),
            };
            assert_eq!(
                choose(&facts),
                if is(1) {
                    Stored(PRIVATE)
                } else {
                    Nowhere(PRIVATE)
                }
            );
        }
    }
}
