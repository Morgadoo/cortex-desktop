//! Who holds an agent's machine (roadmap R6.6, canonical vision §5, report 07 §6.5), without
//! sockets or clocks: the states, the only transition function, what each state allows, and the
//! timings. The app keeps the state per agent (`toolkit/machines/control.rs`), the bridge asks
//! [`forwards_input`] for every viewer message, and the agent's actions ask [`agent_may_act`].
//!
//! The rules come from the Skydive lessons the vision adopts: the person's input has priority,
//! Esc twice stops the agent, irreversible actions wait a short review pause, and the agent's
//! clicks are marked before they happen.

use std::time::Duration;

use serde::{Deserialize, Serialize};

/// Who holds the machine.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum Control {
    /// The agent acts; the person watches.
    #[default]
    Agent,
    /// The person's keys and pointer reach the machine; the agent waits.
    Person,
    /// Nobody acts: the agent waits and the person's input is still dropped.
    Paused,
}

/// What happened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    /// "Take control".
    Take,
    /// "Give back".
    GiveBack,
    /// "Pause".
    Pause,
    /// "Resume".
    Resume,
    /// A click, scroll or key on the live screen while the person does not hold the machine.
    PersonInput,
    /// Esc pressed twice in the app.
    EscTwice,
    /// The live screen's stream ended.
    StreamEnded,
    /// The person asked to stop or destroy the machine, which may still run.
    Stopping,
    /// The machine was stopped or destroyed.
    MachineStopped,
}

/// The state after `change`; `acting` says whether the agent is acting now ([`acting`]).
pub fn next(now: Control, change: Change, acting: bool) -> Control {
    use Change::*;
    use Control::*;
    match (now, change) {
        // A machine that stops starts again in the agent's hands.
        (_, MachineStopped) => Agent,
        // Until it is sure that nothing runs, nobody acts: a stop that fails leaves it so.
        (_, Stopping) => Paused,
        (_, Take) => Person,
        (Person, GiveBack) => Agent,
        (Paused, Resume) => Agent,
        (Agent, Pause) => Paused,
        // The person's input and Esc pause an agent that acts; an idle one is left alone, since
        // Esc closes dialogs all over the app and a stray pair must not leave agents paused.
        (Agent, PersonInput | EscTwice) if acting => Paused,
        // The person may have closed the panel by mistake: the agent must not resume behind
        // their back.
        (Person, StreamEnded) => Paused,
        // Pausing never takes the machine from the person: the agent already waits.
        (state, _) => state,
    }
}

/// Whether the person's keys and pointer may reach the machine.
pub fn forwards_input(control: Control) -> bool {
    control == Control::Person
}

/// Whether the agent's actions may run.
pub fn agent_may_act(control: Control) -> bool {
    control == Control::Agent
}

/// How recent the agent's last action must be for it to count as acting.
pub const ACTING: Duration = Duration::from_secs(15);

/// Whether the agent is acting: an action of it waits or counts down (`busy`), or one ran less
/// than [`ACTING`] ago (`since_last`).
pub fn acting(since_last: Option<Duration>, busy: bool) -> bool {
    busy || since_last.is_some_and(|d| d < ACTING)
}

/// The review pause before an irreversible action, by default.
pub const REVIEW_DEFAULT: u8 = 4;
/// The shortest and longest review pause the setting allows (the vision says 3 to 5 s).
pub const REVIEW_RANGE: (u8, u8) = (3, 5);

/// The review pause for the setting's value (unset: [`REVIEW_DEFAULT`]), within [`REVIEW_RANGE`].
pub fn review_pause(setting: Option<u8>) -> Duration {
    let seconds = setting
        .unwrap_or(REVIEW_DEFAULT)
        .clamp(REVIEW_RANGE.0, REVIEW_RANGE.1);
    Duration::from_secs(u64::from(seconds))
}

/// How long the window shows the mark of a click.
pub const MARK: Duration = Duration::from_millis(1200);

/// The longest an agent's action waits for the machine before it gives up.
pub const WAIT_LIMIT: Duration = Duration::from_secs(10 * 60);

/// How an agent's action that waited for the machine goes on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AfterWait {
    /// It may run: it never waited, or only a pause stopped it (the screen is as it left it).
    Run,
    /// The person held the machine meanwhile: the screen may have changed, so it must not run on
    /// coordinates read before.
    LookAgain,
    /// Nobody gave the machine back in time.
    GaveUp,
}

/// What an action does after waiting: `held` says whether the person held the machine meanwhile,
/// `free` whether the agent may act now.
pub fn after_wait(held: bool, free: bool) -> AfterWait {
    match (free, held) {
        (false, _) => AfterWait::GaveUp,
        (true, true) => AfterWait::LookAgain,
        (true, false) => AfterWait::Run,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Change::*;
    use Control::*;

    const ALL: [Change; 9] = [
        Take,
        GiveBack,
        Pause,
        Resume,
        PersonInput,
        EscTwice,
        StreamEnded,
        Stopping,
        MachineStopped,
    ];

    #[test]
    fn the_agent_holds_a_new_machine() {
        assert_eq!(Control::default(), Agent);
        assert!(agent_may_act(Agent) && !forwards_input(Agent));
    }

    #[test]
    fn each_state_allows_one_side_at_most() {
        for c in [Agent, Person, Paused] {
            assert!(!(agent_may_act(c) && forwards_input(c)), "{c:?}");
        }
        assert!(forwards_input(Person) && !agent_may_act(Person));
        assert!(!forwards_input(Paused) && !agent_may_act(Paused));
    }

    #[test]
    fn the_whole_table() {
        // Rows: Agent, Person, Paused; columns in the order of ALL; acting.
        let table = [
            (
                Agent,
                [
                    Person, Agent, Paused, Agent, Paused, Paused, Agent, Paused, Agent,
                ],
            ),
            (
                Person,
                [
                    Person, Agent, Person, Person, Person, Person, Paused, Paused, Agent,
                ],
            ),
            (
                Paused,
                [
                    Person, Paused, Paused, Agent, Paused, Paused, Paused, Paused, Agent,
                ],
            ),
        ];
        for (from, row) in table {
            for (change, to) in ALL.into_iter().zip(row) {
                assert_eq!(next(from, change, true), to, "{from:?} + {change:?}");
            }
        }
    }

    #[test]
    fn an_idle_agent_is_not_paused_by_input_or_esc() {
        assert_eq!(next(Agent, PersonInput, false), Agent);
        assert_eq!(next(Agent, EscTwice, false), Agent);
        // The buttons pause it whether it acts or not.
        assert_eq!(next(Agent, Pause, false), Paused);
    }

    #[test]
    fn taking_and_giving_back() {
        let held = next(Agent, Take, false);
        assert!(forwards_input(held));
        let back = next(held, GiveBack, false);
        assert!(agent_may_act(back) && !forwards_input(back));
    }

    #[test]
    fn acting_means_busy_or_recent() {
        assert!(acting(None, true));
        assert!(acting(Some(Duration::from_secs(3)), false));
        assert!(!acting(Some(ACTING), false));
        assert!(!acting(None, false));
    }

    #[test]
    fn the_review_pause_is_four_seconds_and_three_to_five() {
        assert_eq!(review_pause(None), Duration::from_secs(4));
        assert_eq!(review_pause(Some(3)), Duration::from_secs(3));
        assert_eq!(review_pause(Some(5)), Duration::from_secs(5));
        assert_eq!(review_pause(Some(0)), Duration::from_secs(3));
        assert_eq!(review_pause(Some(60)), Duration::from_secs(5));
    }

    #[test]
    fn after_a_wait() {
        assert_eq!(after_wait(false, true), AfterWait::Run);
        assert_eq!(after_wait(true, true), AfterWait::LookAgain);
        assert_eq!(after_wait(true, false), AfterWait::GaveUp);
        assert_eq!(after_wait(false, false), AfterWait::GaveUp);
    }
}
