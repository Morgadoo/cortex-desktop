//! How far one turn may go (change `dogfood-fixes-1`): its model calls, and in a code task what
//! it may spend in money and time. A code task reads a whole repository before it writes, so 24
//! calls ended two whole Opus turns in the dogfood with nothing written; it gets 200 (OpenHands
//! allows 500, mini-swe-agent counts money and time instead), and a cost and a time cap stop a
//! long run before it gets dear. A chat keeps its short cap. The stuck guard
//! ([`cortex_kernel::stuck`]) is what makes the higher number safe.

use std::time::{Duration, Instant};

use crate::chat::code::TaskSettings;
use crate::chat::store::Conversation;

/// Model calls in one chat turn before the engine stops a tool loop that does not converge. The
/// last step withholds the tools, so a long research run still ends in an answer.
pub(super) const CHAT_STEPS: usize = 24;

/// What a turn may spend before its next step must answer.
#[derive(Debug, Clone, Copy)]
pub(super) struct TurnBudget {
    started: Instant,
    /// The conversation's cost when the turn began, in US dollars.
    cost_at_start: f64,
    max_cost: Option<f64>,
    max_time: Option<Duration>,
}

impl TurnBudget {
    /// No cap but the step count.
    pub(super) fn none() -> Self {
        Self {
            started: Instant::now(),
            cost_at_start: 0.0,
            max_cost: None,
            max_time: None,
        }
    }

    /// Whether the turn spent its money or its time, with the conversation's cost now.
    pub(super) fn spent(&self, cost_now: f64) -> bool {
        self.max_cost
            .is_some_and(|max| cost_now - self.cost_at_start >= max)
            || self
                .max_time
                .is_some_and(|max| self.started.elapsed() >= max)
    }
}

/// The steps and the budget of a turn of `conversation`: a code task's from its settings, a chat's
/// [`CHAT_STEPS`] with no money or time cap; `requested` (a sub-agent's, a headless run's) wins.
pub(super) fn for_turn(
    conversation: &Conversation,
    settings: impl FnOnce() -> TaskSettings,
    requested: Option<usize>,
) -> (usize, TurnBudget) {
    if conversation.code_task_id.is_none() {
        return (requested.unwrap_or(CHAT_STEPS).max(1), TurnBudget::none());
    }
    let limits = settings().turn_limits;
    let budget = TurnBudget {
        started: Instant::now(),
        cost_at_start: conversation.usage.cost,
        // Zero turns a cap off.
        max_cost: (limits.max_cost_cents > 0).then(|| f64::from(limits.max_cost_cents) / 100.0),
        max_time: (limits.max_minutes > 0)
            .then(|| Duration::from_secs(u64::from(limits.max_minutes) * 60)),
    };
    let steps = requested.unwrap_or(limits.max_steps as usize).max(1);
    (steps, budget)
}

/// What the model is told on the step that must answer, and why.
pub(super) fn last_step_note(over_budget: bool) -> &'static str {
    if over_budget {
        "\n\nThis turn has reached its cost or time limit. Answer now from what you have done, \
         and say what is left to do; the user can ask you to continue. No tool runs now: the earlier calls \
         appear as \"[called tool ...]\" text only for this request, so never write one yourself."
    } else {
        "\n\nYou have used every tool step available for this request. Answer now from what you \
         have found, and say what you could not finish. No tool runs now: the earlier calls appear as \
         \"[called tool ...]\" text only for this request, so never write one yourself."
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::code::TurnLimits;

    fn task_chat(cost: f64) -> Conversation {
        let mut c = Conversation::new("c".into(), None, None);
        c.code_task_id = Some("t".into());
        c.usage.cost = cost;
        c
    }

    fn settings(limits: TurnLimits) -> impl FnOnce() -> TaskSettings {
        move || TaskSettings {
            turn_limits: limits,
            ..TaskSettings::default()
        }
    }

    #[test]
    fn a_chat_keeps_the_short_cap_and_a_task_gets_its_settings() {
        let chat = Conversation::new("c".into(), None, None);
        let (steps, budget) = for_turn(&chat, TaskSettings::default, None);
        assert_eq!(steps, CHAT_STEPS);
        assert!(!budget.spent(1_000.0), "a chat has no money cap");
        let (steps, _) = for_turn(&task_chat(0.0), TaskSettings::default, None);
        assert_eq!(steps, 200);
        // A caller's own number wins.
        assert_eq!(
            for_turn(&task_chat(0.0), TaskSettings::default, Some(9)).0,
            9
        );
    }

    #[test]
    fn the_cost_cap_counts_from_the_turn_start() {
        let limits = TurnLimits {
            max_steps: 200,
            max_cost_cents: 150,
            max_minutes: 0,
        };
        let (_, budget) = for_turn(&task_chat(10.0), settings(limits), None);
        assert!(!budget.spent(11.0), "a dollar into this turn");
        assert!(budget.spent(11.5), "a dollar fifty");
        let off = TurnLimits {
            max_cost_cents: 0,
            ..limits
        };
        assert!(!for_turn(&task_chat(0.0), settings(off), None).1.spent(1e9));
    }

    #[test]
    fn the_time_cap_ends_a_long_turn() {
        let mut budget = TurnBudget::none();
        budget.max_time = Some(Duration::from_millis(1));
        std::thread::sleep(Duration::from_millis(5));
        assert!(budget.spent(0.0));
        assert!(last_step_note(true).contains("cost or time limit"));
    }
}
