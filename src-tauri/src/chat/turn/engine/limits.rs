//! How far one turn may go (change `dogfood-fixes-1`): its model calls, and in a code task what
//! it may spend in money and time. A code task reads a whole repository before it writes, so 24
//! calls ended two whole Opus turns in the dogfood with nothing written; it gets 200 (OpenHands
//! allows 500, mini-swe-agent counts money and time instead), and a cost and a time cap stop a
//! long run before it gets dear. A chat keeps its short cap. The stuck guard
//! ([`cortex_kernel::stuck`]) is what makes the higher number safe.
//!
//! An agent's turn also stops at what is left of its monthly budget (change
//! `agent-computer-ux`): the budget was checked only before a turn, so one long run could spend
//! it many times over.

use std::sync::Arc;
use std::time::{Duration, Instant};

use super::{store, ChatError, ChatEvent, Host, TurnSteps};
use crate::chat::code::TaskSettings;
use crate::chat::store::{Conversation, TurnLimit};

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
    /// Whether `max_cost` is what is left of the agent's monthly budget.
    monthly: bool,
}

impl TurnBudget {
    /// No cap but the step count.
    pub(super) fn none() -> Self {
        Self {
            started: Instant::now(),
            cost_at_start: 0.0,
            max_cost: None,
            max_time: None,
            monthly: false,
        }
    }

    /// Caps the money at `left`, what remains of the agent's monthly budget, when that is less.
    fn within_month(mut self, left: Option<f64>) -> Self {
        if let Some(left) = left {
            let left = left.max(0.0);
            if self.max_cost.is_none_or(|max| left <= max) {
                self.max_cost = Some(left);
                self.monthly = true;
            }
        }
        self
    }

    /// What the model is told on the step that must answer, with the conversation's cost now.
    pub(super) fn last_note(&self, cost_now: f64) -> &'static str {
        if self.which(cost_now) == Some(TurnLimit::Monthly) {
            MONTHLY_NOTE
        } else {
            last_step_note(self.spent(cost_now))
        }
    }

    pub(super) fn spent(&self, cost_now: f64) -> bool {
        self.which(cost_now).is_some()
    }

    pub(super) fn which(&self, cost_now: f64) -> Option<TurnLimit> {
        if self
            .max_cost
            .is_some_and(|max| cost_now - self.cost_at_start >= max)
        {
            Some(if self.monthly {
                TurnLimit::Monthly
            } else {
                TurnLimit::Cost
            })
        } else if self
            .max_time
            .is_some_and(|max| self.started.elapsed() >= max)
        {
            Some(TurnLimit::Time)
        } else {
            None
        }
    }

    fn notice(
        &self,
        dir: &std::path::Path,
        limit: TurnLimit,
        steps: usize,
        estimated: bool,
    ) -> String {
        let ui_text = crate::chat::ui_language::shown_text(dir);
        let mut text = match limit {
            TurnLimit::Monthly => ui_text("Monthly budget reached. Raise it on the agent's page."),
            TurnLimit::Cost => {
                let mut cost = format!("{:.2}", self.max_cost.unwrap_or_default());
                if matches!(
                    crate::chat::ui_language::shown_code(dir).as_str(),
                    "pt" | "es" | "fr" | "de"
                ) {
                    cost = cost.replace('.', ",");
                }
                ui_text("Cost limit reached (${0}). Continue adds ${0}.").replace("{0}", &cost)
            }
            TurnLimit::Time => ui_text("Time limit reached ({0} min). Continue adds {0} min.")
                .replace(
                    "{0}",
                    &(self.max_time.unwrap_or_default().as_secs() / 60).to_string(),
                ),
            TurnLimit::Steps => {
                ui_text("I stopped at this turn's step limit ({0}). Continue starts a new turn.")
                    .replace("{0}", &steps.to_string())
            }
        };
        if estimated {
            text.push(' ');
            text.push_str(&ui_text("(estimate: model with no known price)"));
        }
        text
    }
}

/// A line in the conversation, saved with it and shown in the window.
pub(super) fn note(host: &Arc<dyn Host>, id: &str, conversation: &mut Conversation, text: String) {
    conversation
        .notices
        .push((conversation.messages.len(), text.clone()));
    host.emit(ChatEvent::Notice {
        conversation_id: id.into(),
        text,
    });
}

pub(super) fn finish(
    steps: TurnSteps<'_>,
    max_steps: usize,
    estimate_at_start: f64,
) -> Result<Conversation, ChatError> {
    let mut conversation = steps.conversation;
    if let Some(limit) = steps.limit {
        let at = conversation.messages.len().saturating_sub(1);
        conversation.limit_stop = Some(store::LimitStop { limit, at });
        let text = steps.budget.notice(
            &steps.config_dir,
            limit,
            max_steps,
            conversation.usage.estimated_cost > estimate_at_start,
        );
        note(steps.host, steps.id, &mut conversation, text);
        store::save_conversation(&steps.config_dir, &conversation)?;
    }
    Ok(conversation)
}

/// The steps and the budget of a turn of `conversation`: a code task's from its settings, a chat's
/// [`CHAT_STEPS`] with no money or time cap; `requested` (a sub-agent's, a headless run's) wins.
/// `month_left` is what remains of the answering agent's monthly budget, when it has one: the
/// turn's money cap is the smaller of it and the task's.
pub(super) fn for_turn(
    conversation: &Conversation,
    settings: impl FnOnce() -> TaskSettings,
    requested: Option<usize>,
    month_left: Option<f64>,
) -> (usize, TurnBudget) {
    if conversation.code_task_id.is_none() {
        let budget = TurnBudget {
            cost_at_start: conversation.usage.charged(),
            ..TurnBudget::none()
        };
        return (
            requested.unwrap_or(CHAT_STEPS).max(1),
            budget.within_month(month_left),
        );
    }
    let limits = settings().turn_limits;
    let budget = TurnBudget {
        started: Instant::now(),
        cost_at_start: conversation.usage.charged(),
        // Zero turns a cap off.
        max_cost: (limits.max_cost_cents > 0).then(|| f64::from(limits.max_cost_cents) / 100.0),
        max_time: (limits.max_minutes > 0)
            .then(|| Duration::from_secs(u64::from(limits.max_minutes) * 60)),
        monthly: false,
    };
    let steps = requested.unwrap_or(limits.max_steps as usize).max(1);
    (steps, budget.within_month(month_left))
}

/// The last step's note when the agent's monthly budget ran out during the turn.
const MONTHLY_NOTE: &str = "\n\nYou have used up your monthly budget during this turn. Answer \
     now from what you have done, say what is left to do, and tell the user that the budget on \
     your page must be raised to continue. No tool runs now: the earlier calls appear as \
     \"[called tool ...]\" text only for this request, so never write one yourself.";

/// What the model is told on the step that must answer, and why.
fn last_step_note(over_budget: bool) -> &'static str {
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
        let (steps, budget) = for_turn(&chat, TaskSettings::default, None, None);
        assert_eq!(steps, CHAT_STEPS);
        assert!(!budget.spent(1_000.0), "a chat has no money cap");
        let (steps, _) = for_turn(&task_chat(0.0), TaskSettings::default, None, None);
        assert_eq!(steps, 200);
        // A caller's own number wins.
        assert_eq!(
            for_turn(&task_chat(0.0), TaskSettings::default, Some(9), None).0,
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
        let (_, budget) = for_turn(&task_chat(10.0), settings(limits), None, None);
        assert_eq!(budget.which(11.0), None);
        assert_eq!(budget.which(11.5), Some(TurnLimit::Cost));
        assert!(!budget.spent(11.0), "a dollar into this turn");
        assert!(budget.spent(11.5), "a dollar fifty");
        let off = TurnLimits {
            max_cost_cents: 0,
            ..limits
        };
        assert!(!for_turn(&task_chat(0.0), settings(off), None, None)
            .1
            .spent(1e9));
    }

    /// An agent's chat stops at what is left of its month, estimates included, and says so; a
    /// code task's own cap still wins when it is smaller.
    #[test]
    fn the_agents_month_caps_a_turn() {
        let mut chat = Conversation::new("c".into(), None, None);
        chat.usage.cost = 2.0;
        chat.usage.estimated_cost = 1.0;
        let (_, budget) = for_turn(&chat, TaskSettings::default, None, Some(0.5));
        assert!(!budget.spent(3.4));
        assert!(
            budget.spent(3.5),
            "half a dollar into the turn, the estimate counted"
        );
        assert_eq!(budget.which(3.5), Some(TurnLimit::Monthly));
        assert!(budget.last_note(3.5).contains("monthly budget"));
        let limits = TurnLimits {
            max_steps: 200,
            max_cost_cents: 100,
            max_minutes: 0,
        };
        let (_, task) = for_turn(&task_chat(0.0), settings(limits), None, Some(5.0));
        assert!(
            task.spent(1.0),
            "the task's dollar is smaller than the month's five"
        );
        assert!(task.last_note(1.0).contains("cost or time limit"));
        let (_, spent) = for_turn(&chat, TaskSettings::default, None, Some(-1.0));
        assert!(spent.spent(3.0), "a month already spent stops at once");
    }

    #[test]
    fn the_time_cap_ends_a_long_turn() {
        let mut budget = TurnBudget::none();
        budget.max_time = Some(Duration::from_millis(1));
        std::thread::sleep(Duration::from_millis(5));
        assert_eq!(budget.which(0.0), Some(TurnLimit::Time));
        assert!(budget.spent(0.0));
        assert!(last_step_note(true).contains("cost or time limit"));
    }
}
