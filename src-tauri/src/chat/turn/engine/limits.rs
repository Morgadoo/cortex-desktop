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
//!
//! The `delegate` workers of a turn share what it has left (change `shared-turn-budget`): see
//! [`SharedBudget`]. Once the money is gone no model call starts, the summary included: the turn
//! ends with a fixed message, so the stop itself costs nothing. It says what was really spent
//! when that went past the cap, and the turn warns once at 80% of its cost cap.

use std::sync::Arc;
use std::time::{Duration, Instant};

use super::{store, ChatError, ChatEvent, Host, Message, TurnSteps, Utc};
use crate::chat::code::TaskSettings;
use crate::chat::context::UsageTotals;
use crate::chat::store::{Conversation, TurnLimit};
use crate::chat::turn::shared_budget::SharedBudget;

/// Model calls in one chat turn before the engine stops a tool loop that does not converge. The
/// last step withholds the tools, so a long research run still ends in an answer.
pub(super) const CHAT_STEPS: usize = 24;

/// What a turn may spend before its next step must answer.
#[derive(Debug, Clone)]
pub(super) struct TurnBudget {
    started: Instant,
    /// The conversation's cost when the turn began, in US dollars.
    cost_at_start: f64,
    max_cost: Option<f64>,
    max_time: Option<Duration>,
    /// Whether `max_cost` is what is left of the agent's monthly budget.
    monthly: bool,
    /// A worker's: what its parent turn had left, shared with the other workers of its batch.
    shared: Option<Arc<SharedBudget>>,
    /// The turn passed 80% of its cost cap, and has said so.
    warned: bool,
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
            shared: None,
            warned: false,
        }
    }

    /// A worker's budget: what its parent had left, shared with the batch, in place of a cap of
    /// its own. The month of the worker's own agent still applies.
    fn sharing(mut self, shared: Option<Arc<SharedBudget>>) -> Self {
        if shared.is_some() {
            if !self.monthly {
                self.max_cost = None;
            }
            self.max_time = None;
            self.shared = shared;
        }
        self
    }

    /// What the workers this turn starts now share: what it has left, with `usage` its usage
    /// now and `window` its context window.
    pub(super) fn for_workers(&self, usage: &UsageTotals, window: u64) -> SharedBudget {
        let spent = usage.charged() - self.cost_at_start;
        SharedBudget::new(
            self.max_cost.map(|max| max - spent),
            self.max_time.map(|max| self.started + max),
            usage.clone(),
            window,
        )
    }

    /// Whether the money is gone, so that no model call may start, not even for a summary.
    pub(super) fn out_of_money(&self, cost_now: f64) -> bool {
        matches!(
            self.which(cost_now),
            Some(TurnLimit::Cost | TurnLimit::Monthly)
        )
    }

    /// The notice the first time the turn passes 80% of its cost cap, below the cap itself
    /// (past it, the limit's own notice says so).
    pub(super) fn warning(&mut self, dir: &std::path::Path, cost_now: f64) -> Option<String> {
        let max = self.max_cost.filter(|max| *max > 0.0 && !self.monthly)?;
        let spent = cost_now - self.cost_at_start;
        if self.warned || spent < max * 0.8 {
            return None;
        }
        self.warned = true;
        (spent < max).then(|| {
            let ui_text = crate::chat::ui_language::shown_text(dir);
            ui_text("This turn has used 80% of its cost limit (${0} of ${1}).")
                .replace("{0}", &money(dir, spent))
                .replace("{1}", &money(dir, max))
        })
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
    /// With the money gone there is no such step ([`TurnBudget::out_of_money`]).
    pub(super) fn last_note(&self, cost_now: f64) -> &'static str {
        last_step_note(self.spent(cost_now))
    }

    pub(super) fn spent(&self, cost_now: f64) -> bool {
        self.which(cost_now).is_some()
    }

    pub(super) fn which(&self, cost_now: f64) -> Option<TurnLimit> {
        let shared = self.shared.as_deref();
        if self
            .max_cost
            .is_some_and(|max| cost_now - self.cost_at_start >= max)
            || shared.is_some_and(SharedBudget::money_gone)
        {
            Some(if self.monthly {
                TurnLimit::Monthly
            } else {
                TurnLimit::Cost
            })
        } else if self
            .max_time
            .is_some_and(|max| self.started.elapsed() >= max)
            || shared.is_some_and(SharedBudget::time_gone)
        {
            Some(TurnLimit::Time)
        } else {
            None
        }
    }

    /// The limit's notice; `spent` is what the turn spent, shown when it went past the cap.
    fn notice(
        &self,
        dir: &std::path::Path,
        limit: TurnLimit,
        steps: usize,
        estimated: bool,
        spent: f64,
    ) -> String {
        let ui_text = crate::chat::ui_language::shown_text(dir);
        let mut text = match limit {
            TurnLimit::Monthly => ui_text("Monthly budget reached. Raise it on the agent's page."),
            TurnLimit::Cost => {
                let max = self.max_cost.unwrap_or_default();
                let (cost, real) = (money(dir, max), money(dir, spent));
                if spent > max && real != cost {
                    ui_text("Cost limit reached (${0}; spent ${1}). Continue adds ${0}.")
                        .replace("{0}", &cost)
                        .replace("{1}", &real)
                } else {
                    ui_text("Cost limit reached (${0}). Continue adds ${0}.").replace("{0}", &cost)
                }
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

/// An amount of US dollars as the window's language writes it: `0.30`, or `0,30`.
fn money(dir: &std::path::Path, amount: f64) -> String {
    let text = format!("{amount:.2}");
    if matches!(
        crate::chat::ui_language::shown_code(dir).as_str(),
        "pt" | "es" | "fr" | "de"
    ) {
        text.replace('.', ",")
    } else {
        text
    }
}

/// Ends a turn whose money is gone without another model call: an answer that says so, in the
/// person's language, so the turn never ends on a bare tool result. The limit's notice follows.
pub(super) fn stopped_unpaid(config_dir: &std::path::Path, conversation: &mut Conversation) {
    let ui_text = crate::chat::ui::ui_language::shown_text(config_dir);
    // One line: `scripts/ui-strings.mjs` reads the literal for the translation catalog.
    #[rustfmt::skip]
    let text = ui_text("I stopped here because this turn's budget ran out. What I did so far is kept.");
    conversation.messages.push(Message::assistant(text));
    conversation
        .times
        .push((conversation.messages.len() - 1, Utc::now()));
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
            conversation.usage.charged() - steps.budget.cost_at_start,
        );
        note(steps.host, steps.id, &mut conversation, text);
        store::save_conversation(&steps.config_dir, &conversation)?;
    }
    Ok(conversation)
}

/// The steps and the budget of a turn of `conversation`: a code task's from its settings, a chat's
/// [`CHAT_STEPS`] with no money or time cap; `requested` (a sub-agent's, a headless run's) wins.
/// `month_left` is what remains of the answering agent's monthly budget, when it has one: the
/// turn's money cap is the smaller of it and the task's. A worker's turn passes its parent's
/// `shared` budget, which takes the place of the task's caps ([`TurnBudget::sharing`]).
pub(super) fn for_turn(
    conversation: &Conversation,
    settings: impl FnOnce() -> TaskSettings,
    requested: Option<usize>,
    month_left: Option<f64>,
    shared: Option<Arc<SharedBudget>>,
) -> (usize, TurnBudget) {
    if conversation.code_task_id.is_none() {
        let budget = TurnBudget {
            cost_at_start: conversation.usage.charged(),
            ..TurnBudget::none()
        };
        return (
            requested.unwrap_or(CHAT_STEPS).max(1),
            budget.within_month(month_left).sharing(shared),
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
        shared: None,
        warned: false,
    };
    let steps = requested.unwrap_or(limits.max_steps as usize).max(1);
    (steps, budget.within_month(month_left).sharing(shared))
}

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
        let (steps, budget) = for_turn(&chat, TaskSettings::default, None, None, None);
        assert_eq!(steps, CHAT_STEPS);
        assert!(!budget.spent(1_000.0), "a chat has no money cap");
        let (steps, _) = for_turn(&task_chat(0.0), TaskSettings::default, None, None, None);
        assert_eq!(steps, 200);
        // A caller's own number wins.
        assert_eq!(
            for_turn(&task_chat(0.0), TaskSettings::default, Some(9), None, None).0,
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
        let (_, budget) = for_turn(&task_chat(10.0), settings(limits), None, None, None);
        assert_eq!(budget.which(11.0), None);
        assert_eq!(budget.which(11.5), Some(TurnLimit::Cost));
        assert!(!budget.spent(11.0), "a dollar into this turn");
        assert!(budget.spent(11.5), "a dollar fifty");
        let off = TurnLimits {
            max_cost_cents: 0,
            ..limits
        };
        assert!(!for_turn(&task_chat(0.0), settings(off), None, None, None)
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
        let (_, budget) = for_turn(&chat, TaskSettings::default, None, Some(0.5), None);
        assert!(!budget.spent(3.4));
        assert!(
            budget.spent(3.5),
            "half a dollar into the turn, the estimate counted"
        );
        assert_eq!(budget.which(3.5), Some(TurnLimit::Monthly));
        assert!(
            budget.out_of_money(3.5),
            "no call starts, not even a summary"
        );
        let limits = TurnLimits {
            max_steps: 200,
            max_cost_cents: 100,
            max_minutes: 0,
        };
        let (_, task) = for_turn(&task_chat(0.0), settings(limits), None, Some(5.0), None);
        assert!(
            task.spent(1.0),
            "the task's dollar is smaller than the month's five"
        );
        assert!(task.last_note(1.0).contains("cost or time limit"));
        let (_, spent) = for_turn(&chat, TaskSettings::default, None, Some(-1.0), None);
        assert!(spent.spent(3.0), "a month already spent stops at once");
    }

    /// A worker's budget is what its parent had left, shared with the batch: the task's own cap
    /// gives way to it, and the batch's sum stops every worker.
    #[test]
    fn workers_share_what_the_parent_has_left() {
        let limits = TurnLimits {
            max_steps: 200,
            max_cost_cents: 100,
            max_minutes: 0,
        };
        let (_, parent) = for_turn(&task_chat(2.0), settings(limits), None, None, None);
        let usage = UsageTotals {
            cost: 2.4,
            ..UsageTotals::default()
        };
        let shared = Arc::new(parent.for_workers(&usage, 1000));
        let (_, worker) = for_turn(
            &task_chat(0.0),
            settings(limits),
            None,
            None,
            Some(shared.clone()),
        );
        assert!(!worker.spent(5.0), "the task's own dollar gives way");
        let spending = |cost: f64| UsageTotals {
            cost,
            ..UsageTotals::default()
        };
        shared.record("a", &spending(0.3));
        assert!(!worker.spent(0.0));
        shared.record("b", &spending(0.31));
        assert_eq!(worker.which(0.0), Some(TurnLimit::Cost), "0.61 of 0.6 left");
        assert!(worker.out_of_money(0.0));
    }

    /// One notice at 80% of the cost cap, never past the cap; the limit's notice says what was
    /// really spent when that went past the cap.
    #[test]
    fn a_warning_at_80_percent_and_the_real_spend() {
        let dir = tempfile::tempdir().unwrap();
        let limits = TurnLimits {
            max_steps: 200,
            max_cost_cents: 30,
            max_minutes: 0,
        };
        let (_, mut budget) = for_turn(&task_chat(1.0), settings(limits), None, None, None);
        assert_eq!(budget.warning(dir.path(), 1.2), None);
        let warned = budget.warning(dir.path(), 1.25).unwrap();
        assert!(
            warned.contains("80%") && warned.contains("$0.25 of $0.30"),
            "{warned}"
        );
        assert_eq!(budget.warning(dir.path(), 1.28), None, "once");
        let (_, mut jumped) = for_turn(&task_chat(1.0), settings(limits), None, None, None);
        assert_eq!(
            jumped.warning(dir.path(), 1.5),
            None,
            "past the cap the stop says it"
        );
        let at = budget.notice(dir.path(), TurnLimit::Cost, 200, false, 0.30);
        assert_eq!(at, "Cost limit reached ($0.30). Continue adds $0.30.");
        let over = budget.notice(dir.path(), TurnLimit::Cost, 200, false, 0.41);
        assert_eq!(
            over,
            "Cost limit reached ($0.30; spent $0.41). Continue adds $0.30."
        );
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
