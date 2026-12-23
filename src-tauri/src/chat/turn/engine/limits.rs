//! Interactive turns warn at configured thresholds. A hard step ceiling and the kernel stuck
//! guard bound the loop; unattended turns and explicit step overrides retain hard limits.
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
use std::time::Duration;

use tokio::time::Instant;

use super::{store, ChatError, ChatEvent, Host, Message, TurnSteps, Utc};
use crate::chat::code::{OnLimit, TaskSettings, TURN_STEPS_RANGE};
use crate::chat::context::UsageTotals;
use crate::chat::store::{Conversation, TurnLimit};
use crate::chat::turn::shared_budget::SharedBudget;

/// A chat's warning interval, or its hard limit in Stop mode.
pub(super) const CHAT_STEPS: usize = 24;

/// What a turn may spend before its next step must answer.
#[derive(Debug, Clone)]
pub(super) struct TurnBudget {
    started: Instant,
    /// The conversation's cost when the turn began, in US dollars.
    cost_at_start: f64,
    max_cost: Option<f64>,
    max_time: Option<Duration>,
    month_left: Option<f64>,
    /// Present only while this turn's own thresholds are advisory.
    warn_steps: Option<usize>,
    cost_multiple: u64,
    time_multiple: u64,
    /// A worker's: what its parent turn had left, shared with the other workers of its batch.
    shared: Option<Arc<SharedBudget>>,
    /// The turn passed 80% of its cost cap, and has said so.
    warned: bool,
    /// The whole time of a run nobody watches, which the model is told about as it passes.
    run_time: Option<Duration>,
}

impl TurnBudget {
    /// The same budget for a run that has `limit` in all: the turn's next step is its last
    /// shortly before the limit, so the run ends with an answer and is not stopped mid-step.
    pub(super) fn with_run_time(mut self, limit: Option<Duration>) -> Self {
        if let Some(limit) = limit {
            // An explicit headless deadline must leave time for the final answer even when
            // the interactive defaults only warn.
            self.warn_steps = None;
            let wrap_up = limit.mul_f64(cortex_kernel::clock::WRAP_UP);
            self.max_time = Some(self.max_time.map_or(wrap_up, |max| max.min(wrap_up)));
            self.run_time = Some(limit);
        }
        self
    }

    /// Whether the app may start work of its own after `steps` steps: the turn is short of every
    /// number the person set for it, also where passing one only warns.
    pub(super) fn has_room(&self, cost_now: f64, steps: usize) -> bool {
        let spent = cost_now - self.cost_at_start;
        !self.spent(cost_now)
            && self.money_cap().is_none_or(|max| spent < max)
            && self.max_time.is_none_or(|max| self.started.elapsed() < max)
            && self.warn_steps.is_none_or(|max| steps < max)
    }

    /// The time and the US dollars the turn has used.
    pub(super) fn so_far(&self, cost_now: f64) -> (Duration, f64) {
        (self.started.elapsed(), cost_now - self.cost_at_start)
    }

    /// The time left before a limit that ends the turn, where there is one.
    pub(super) fn time_left(&self) -> Option<Duration> {
        self.max_time
            .filter(|_| self.warn_steps.is_none())
            .map(|max| max.saturating_sub(self.started.elapsed()))
    }

    /// How long the run has gone and how long it has in all, where it has a limit.
    pub(super) fn run_time(&self) -> Option<(Duration, Duration)> {
        self.run_time.map(|limit| (self.started.elapsed(), limit))
    }

    /// Marks the wait of a `delegate` worker for a model's service, for the batch's shared time.
    pub(super) fn idle(&self) -> Option<crate::chat::turn::shared_budget::Idle> {
        self.shared.as_ref().map(SharedBudget::wait)
    }

    /// Leaves `waited` out of the turn's time: waiting for a model's service is not work. A run
    /// with a deadline of its own keeps it.
    pub(super) fn not_worked(&mut self, waited: Duration) {
        if self.run_time.is_none() {
            self.started += waited;
        }
    }

    /// The time left before a deadline that waiting does not move, where there is one.
    pub(super) fn deadline_left(&self) -> Option<Duration> {
        match (self.run_time, self.max_time) {
            (Some(_), Some(max)) => Some(max.saturating_sub(self.started.elapsed())),
            _ => self.shared.as_ref().and_then(|s| s.deadline_left()),
        }
    }

    /// No cap but the step count.
    pub(super) fn none() -> Self {
        Self {
            started: Instant::now(),
            cost_at_start: 0.0,
            max_cost: None,
            max_time: None,
            month_left: None,
            warn_steps: None,
            cost_multiple: 0,
            time_multiple: 0,
            shared: None,
            warned: false,
            run_time: None,
        }
    }

    fn money_cap(&self) -> Option<f64> {
        match (self.max_cost, self.month_left) {
            (Some(task), Some(month)) => Some(task.min(month)),
            (task, month) => task.or(month),
        }
    }

    /// A batch that spent the shared allowance stops its parent too (R13.4c).
    pub(super) fn check_batch(&mut self, batch: &SharedBudget) {
        self.not_worked(batch.idled());
        if batch.used() && (batch.money_gone() || batch.time_gone()) {
            self.warn_steps = None;
        }
    }

    /// What the workers this turn starts now share: what it has left, with `usage` its usage
    /// now and `window` its context window.
    pub(super) fn for_workers(&self, usage: &UsageTotals, window: u64) -> SharedBudget {
        let spent = usage.charged() - self.cost_at_start;
        SharedBudget::new(
            self.money_cap().map(|max| max - spent),
            self.max_time.map(|max| self.started + max),
            usage.clone(),
            window,
        )
        .firm(self.run_time.is_some() || self.deadline_left().is_some())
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
        let max = self
            .max_cost
            .filter(|max| *max > 0.0 && self.month_left.is_none_or(|left| left > *max))?;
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

    /// Check elapsed time before calls as well as after them: tools can take minutes.
    pub(super) fn warnings(
        &mut self,
        dir: &std::path::Path,
        cost: f64,
        steps: Option<usize>,
    ) -> Vec<String> {
        let mut notices = Vec::new();
        let Some(interval) = self.warn_steps else {
            return notices;
        };
        if self.spent(cost) {
            return notices;
        }
        if let Some(max) = self.max_cost {
            let spent = cost - self.cost_at_start;
            let multiple = (spent / max) as u64;
            if multiple > self.cost_multiple {
                let ui_text = crate::chat::ui_language::shown_text(dir);
                #[rustfmt::skip]
                let text = ui_text("Reached ${0} (spent ${1}). Still working. Press Esc to stop.");
                let real = money(dir, spent);
                for n in self.cost_multiple + 1..=multiple {
                    notices.push(
                        text.replace("{0}", &money(dir, max * n as f64))
                            .replace("{1}", &real),
                    );
                }
                self.cost_multiple = multiple;
            }
        }
        if let Some(max) = self.max_time {
            let multiple = self.started.elapsed().as_secs() / max.as_secs();
            if multiple > self.time_multiple {
                let ui_text = crate::chat::ui_language::shown_text(dir);
                #[rustfmt::skip]
                let text = ui_text("Reached {0} minutes. Still working. Press Esc to stop.");
                for n in self.time_multiple + 1..=multiple {
                    notices.push(text.replace("{0}", &(n * max.as_secs() / 60).to_string()));
                }
                self.time_multiple = multiple;
            }
        }
        if let Some(n) = steps.filter(|n| n.is_multiple_of(interval)) {
            let ui_text = crate::chat::ui_language::shown_text(dir);
            let text = ui_text("Reached {0} steps. Still working. Press Esc to stop.");
            notices.push(text.replace("{0}", &n.to_string()));
        }
        notices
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
        let spent = cost_now - self.cost_at_start;
        let hard = self.warn_steps.is_none();
        if self.month_left.is_some_and(|left| {
            spent >= left && (!hard || self.max_cost.is_none_or(|max| left <= max))
        }) {
            Some(TurnLimit::Monthly)
        } else if hard && self.max_cost.is_some_and(|max| spent >= max)
            || shared.is_some_and(SharedBudget::money_gone)
        {
            Some(TurnLimit::Cost)
        } else if hard
            && self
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
    /// `None` when the turn's last message already gives the reason: only the card offers
    /// Continue, since a saved instruction would outlive a successful retry.
    fn notice(
        &self,
        dir: &std::path::Path,
        limit: TurnLimit,
        steps: usize,
        estimate: Option<Estimate>,
        spent: f64,
    ) -> Option<String> {
        let ui_text = crate::chat::ui_language::shown_text(dir);
        let mut text = match limit {
            TurnLimit::Loop | TurnLimit::Storage => return None,
            TurnLimit::Monthly => match self.month_left {
                Some(left) => ui_text("Monthly budget reached. ${0} was left at the start of this turn. This turn spent ${1}. Raise the budget on the agent's page.")
                    .replace("{0}", &money(dir, left))
                    .replace("{1}", &money(dir, spent)),
                None => ui_text("Monthly budget reached. Raise it on the agent's page."),
            },
            TurnLimit::Cost => {
                let max = self.max_cost.unwrap_or_default();
                let (cost, real) = (money(dir, max), money(dir, spent));
                if spent > max && real != cost {
                    ui_text("Cost limit reached (${0}; spent ${1}).")
                        .replace("{0}", &cost)
                        .replace("{1}", &real)
                } else {
                    ui_text("Cost limit reached (${0}).").replace("{0}", &cost)
                }
            }
            TurnLimit::Time => ui_text("Time limit reached ({0} min).").replace(
                "{0}",
                &(self.max_time.unwrap_or_default().as_secs() / 60).to_string(),
            ),
            TurnLimit::Steps => ui_text("I stopped at this turn's step limit ({0}).")
                .replace("{0}", &steps.to_string()),
        };
        if let Some(estimate) = estimate {
            text.push(' ');
            text.push_str(&match estimate {
                Estimate::Unpriced => ui_text("(estimate: model with no known price)"),
                Estimate::Broken => ui_text("(estimate: a reply broke off)"),
            });
        }
        Some(text)
    }
}

/// Why the figure of what a turn spent is an estimate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Estimate {
    /// It used a model nobody prices.
    Unpriced,
    /// A reply broke off, so its tokens were estimated.
    Broken,
}

impl Estimate {
    /// What the turn from `start` to `now` estimated.
    fn between(start: &UsageTotals, now: &UsageTotals) -> Option<Self> {
        // More than a rounding error of the sums.
        let grew = |start: f64, now: f64| now - start > 1e-9;
        if grew(start.unpriced(), now.unpriced()) {
            Some(Self::Unpriced)
        } else {
            grew(start.broken_cost, now.broken_cost).then_some(Self::Broken)
        }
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
/// person's language, so the turn never ends on a bare tool result. The notice of the limit it
/// gives follows.
pub(super) fn stopped_unpaid(
    budget: &TurnBudget,
    config_dir: &std::path::Path,
    conversation: &mut Conversation,
) -> Result<Option<TurnLimit>, ChatError> {
    let ui_text = crate::chat::ui::ui_language::shown_text(config_dir);
    // One line: `scripts/ui-strings.mjs` reads the literal for the translation catalog.
    #[rustfmt::skip]
    let text = ui_text("I stopped here because this turn's budget ran out. What I did so far is kept.");
    conversation.messages.push(Message::assistant(text));
    conversation
        .times
        .push((conversation.messages.len() - 1, Utc::now()));
    conversation.updated_at = Utc::now();
    store::save_conversation(config_dir, conversation)?;
    // What had arrived of a reply that broke off is not part of the chat.
    crate::chat::partials::clear(config_dir, &conversation.id);
    Ok(budget.which(conversation.usage.charged()))
}

/// A line in the conversation, saved with it and shown in the window.
/// Notes each budget threshold the turn has just passed, as a warning in the conversation.
pub(super) fn note_warnings(
    budget: &mut TurnBudget,
    host: &Arc<dyn Host>,
    id: &str,
    conversation: &mut Conversation,
    dir: &std::path::Path,
    step: Option<usize>,
) {
    let cost = conversation.usage.charged();
    for text in budget.warnings(dir, cost, step) {
        note(host, id, conversation, text);
    }
}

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
    usage_at_start: &UsageTotals,
) -> Result<Conversation, ChatError> {
    let mut conversation = steps.conversation;
    if let Some(limit) = steps.limit {
        let at = conversation.messages.len().saturating_sub(1);
        conversation.limit_stop = Some(store::LimitStop { limit, at });
        let text = steps.budget.notice(
            &steps.config_dir,
            limit,
            max_steps,
            Estimate::between(usage_at_start, &conversation.usage),
            conversation.usage.charged() - steps.budget.cost_at_start,
        );
        if let Some(text) = text {
            note(steps.host, steps.id, &mut conversation, text);
        }
        store::save_conversation(&steps.config_dir, &conversation)?;
    }
    Ok(conversation)
}

/// Bind the card to the saved revision as well as the message: edits can reuse an index.
pub(in crate::chat) fn stop_key(chat: &Conversation) -> Option<String> {
    let stop = chat.limit_stop?;
    (stop.limit != TurnLimit::Monthly)
        .then(|| format!("{}:{}:{}", chat.id, stop.at, chat.updated_at.to_rfc3339()))
}

pub(super) fn validate_resume(
    dir: &std::path::Path,
    request: &super::TurnRequest,
    chat: &Conversation,
) -> Result<(), ChatError> {
    if request.stop_key.is_none() && !(request.resume && chat.limit_stop.is_some()) {
        return Ok(());
    }
    if !request.resume
        || request.stop_key.is_none()
        || request.stop_key != stop_key(chat)
        || !request.text.is_empty()
        || request.edit_index.is_some()
        || !request.images.is_empty()
    {
        let ui_text = crate::chat::ui_language::shown_text(dir);
        let message = ui_text("This stop is no longer available. Reopen the chat.");
        return Err(ChatError::Invalid(message));
    }
    // Asking the model again would only repeat the failed save.
    if chat
        .limit_stop
        .is_some_and(|s| s.limit == TurnLimit::Storage)
    {
        if let Some(reason) = crate::chat::at_rest::lock_reason(dir) {
            let message = crate::chat::ui_language::keychain_help(dir, reason);
            return Err(ChatError::Invalid(message));
        }
    }
    if let Some(agent) = chat
        .agent_id
        .as_deref()
        .and_then(|id| super::agents::find(dir, id))
    {
        super::agents::check_budget(dir, &agent)?;
    }
    Ok(())
}

/// Reserve before reading the stop so a competing window cannot queue another attempt.
pub(in crate::chat) fn begin_send(
    state: &super::ChatState,
    dir: &std::path::Path,
    request: &super::TurnRequest,
) -> Result<super::watch::Receiver<bool>, ChatError> {
    // Reject a bad attachment synchronously, before a turn can start or offer Continue.
    super::request::validate_images(&request.images)?;
    let id = &request.conversation_id;
    let cancel = state
        .begin(id)
        .ok_or_else(|| ChatError::Invalid("This conversation is already answering.".into()))?;
    if request.resume || request.stop_key.is_some() {
        let result = store::load_conversation(dir, id)
            .map_err(ChatError::from)
            .and_then(|chat| validate_resume(dir, request, &chat));
        if let Err(error) = result {
            state.finish(id);
            return Err(error);
        }
    }
    Ok(cancel)
}

pub(in crate::chat) fn resume_limits(dir: &std::path::Path, chat: &Conversation) -> Option<String> {
    if chat.limit_stop?.limit == TurnLimit::Monthly {
        return None;
    }
    let left = chat
        .agent_id
        .as_deref()
        .and_then(|id| super::agents::find(dir, id))
        .and_then(|agent| super::agents::left_this_month(dir, &agent));
    let (steps, budget) = for_turn(
        chat,
        || crate::chat::code::load_settings(dir),
        None,
        left,
        None,
    );
    let ui_text = crate::chat::ui_language::shown_text(dir);
    let mut text = ui_text("Continue: up to {0} steps.").replace("{0}", &steps.to_string());
    let warn = budget.warn_steps.is_some();
    if let Some(cost) = if warn {
        budget.month_left
    } else {
        budget.money_cap()
    } {
        text.push(' ');
        text.push_str(&ui_text("Budget: ${0}.").replace("{0}", &money(dir, cost)));
    }
    if let Some(cost) = budget.max_cost.filter(|_| warn) {
        text.push(' ');
        text.push_str(&ui_text("Cost warning: ${0}.").replace("{0}", &money(dir, cost)));
    }
    if let Some(time) = budget.max_time {
        text.push(' ');
        let label = if warn {
            ui_text("Time warning: {0} min.")
        } else {
            ui_text("Time limit: {0} min.")
        };
        text.push_str(&label.replace("{0}", &(time.as_secs() / 60).to_string()));
    }
    Some(text)
}

pub(super) fn settings_for(dir: &std::path::Path, approval: super::ApprovalMode) -> TaskSettings {
    let mut settings = crate::chat::code::load_settings(dir);
    if approval.unattended() {
        settings.turn_limits.on_limit = OnLimit::Stop;
    }
    settings
}

/// The steps and the budget of a turn of `conversation`: a code task's from its settings, a chat's
/// [`CHAT_STEPS`] with no money or time cap; `requested` (a sub-agent's, a headless run's) wins.
/// Monthly and shared budgets always bind, even when the task itself only warns.
pub(super) fn for_turn(
    conversation: &Conversation,
    settings: impl FnOnce() -> TaskSettings,
    requested: Option<usize>,
    month_left: Option<f64>,
    shared: Option<Arc<SharedBudget>>,
) -> (usize, TurnBudget) {
    let limits = settings().turn_limits;
    let task = conversation.code_task_id.is_some() && shared.is_none();
    let configured = if task {
        limits.max_steps as usize
    } else {
        CHAT_STEPS
    };
    let steps = match requested.unwrap_or(configured) {
        0 => TURN_STEPS_RANGE.1 as usize,
        n => n,
    };
    let warn = limits.on_limit == OnLimit::Warn && requested.is_none() && shared.is_none();
    let budget = TurnBudget {
        cost_at_start: conversation.usage.charged(),
        // Zero turns a cap off.
        max_cost: (task && limits.max_cost_cents > 0)
            .then(|| f64::from(limits.max_cost_cents) / 100.0),
        max_time: (task && limits.max_minutes > 0)
            .then(|| Duration::from_secs(u64::from(limits.max_minutes) * 60)),
        month_left: month_left.map(|left| left.max(0.0)),
        shared,
        warn_steps: warn.then_some(steps),
        ..TurnBudget::none()
    };
    let ceiling = if warn {
        steps.saturating_mul(5).min(TURN_STEPS_RANGE.1 as usize)
    } else {
        steps
    };
    (ceiling, budget)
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
    use crate::chat::code::{OnLimit, TurnLimits};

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
    fn a_chat_keeps_the_short_interval_and_a_task_gets_its_settings() {
        let chat = Conversation::new("c".into(), None, None);
        let (steps, budget) = for_turn(&chat, TaskSettings::default, None, None, None);
        assert_eq!(steps, CHAT_STEPS * 5);
        assert_eq!(budget.warn_steps, Some(CHAT_STEPS));
        assert!(!budget.spent(1_000.0), "a chat has no money cap");
        let stop = TurnLimits {
            on_limit: OnLimit::Stop,
            ..TurnLimits::default()
        };
        assert_eq!(
            for_turn(&chat, settings(stop), None, None, None).0,
            CHAT_STEPS
        );
        assert_eq!(
            for_turn(&task_chat(0.0), settings(stop), None, None, None).0,
            200
        );
        let (steps, _) = for_turn(&task_chat(0.0), TaskSettings::default, None, None, None);
        assert_eq!(steps, 1_000);
        // A caller's own number wins.
        assert_eq!(
            for_turn(&task_chat(0.0), TaskSettings::default, Some(9), None, None).0,
            9
        );
    }

    #[test]
    fn zero_steps_keeps_only_the_safety_ceiling() {
        let dir = tempfile::tempdir().unwrap();
        let (steps, _) = for_turn(&task_chat(0.0), TaskSettings::default, Some(0), None, None);
        assert_eq!(steps, 1000);
        for policy in [OnLimit::Warn, OnLimit::Stop] {
            let mut saved = TaskSettings::default();
            saved.turn_limits.max_steps = 0;
            saved.turn_limits.on_limit = policy;
            crate::chat::code::save_settings(dir.path(), saved).unwrap();
            let current = crate::chat::code::load_settings(dir.path());
            assert_eq!(current.turn_limits.max_steps, 0);
            let (steps, mut budget) = for_turn(&task_chat(0.0), || current, None, None, None);
            assert_eq!(steps, 1000);
            assert!(budget.warnings(dir.path(), 0.0, Some(10)).is_empty());
        }
    }

    #[test]
    fn old_settings_keep_their_timer_and_default_to_warn() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("chat")).unwrap();
        std::fs::write(
            dir.path().join("chat/code-tasks.json"),
            r#"{"maxRunning":1,"turnLimits":{"maxSteps":300,"maxCostCents":150,"maxMinutes":30}}"#,
        )
        .unwrap();
        let old = crate::chat::code::load_settings(dir.path()).turn_limits;
        assert_eq!(old.on_limit, OnLimit::Warn);
        assert_eq!(old.max_minutes, 30);
        assert_eq!(TurnLimits::default().max_minutes, 0);
        let (steps, mut budget) = for_turn(&task_chat(0.0), settings(old), None, Some(5.0), None);
        assert_eq!(steps, 1000);
        budget.started -= Duration::from_secs(1801);
        assert_eq!(budget.which(1.6), None);
        assert_eq!(budget.warnings(dir.path(), 1.6, Some(300)).len(), 3);
        assert!(budget.warnings(dir.path(), 1.6, None).is_empty());
        assert_eq!(budget.which(5.0), Some(TurnLimit::Monthly));
    }

    #[test]
    fn a_single_charge_can_cross_several_thresholds() {
        let dir = tempfile::tempdir().unwrap();
        let (_, mut budget) = for_turn(&task_chat(4.0), TaskSettings::default, None, None, None);
        let notices = budget.warnings(dir.path(), 10.1, None);
        assert_eq!(notices.len(), 3);
        assert!(notices[0].contains("$2.00 (spent $6.10)"));
        assert!(notices[2].contains("$6.00 (spent $6.10)"));
        assert!(budget.warnings(dir.path(), 10.2, None).is_empty());
    }

    #[test]
    fn the_cost_cap_counts_from_the_turn_start() {
        let limits = TurnLimits {
            on_limit: OnLimit::Stop,
            max_steps: 200,
            max_cost_cents: 150,
            max_minutes: 0,
            ..TurnLimits::default()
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
            on_limit: OnLimit::Stop,
            max_steps: 200,
            max_cost_cents: 100,
            max_minutes: 0,
            ..TurnLimits::default()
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
            on_limit: OnLimit::Warn,
            max_steps: 200,
            max_cost_cents: 100,
            max_minutes: 0,
            ..TurnLimits::default()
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
            on_limit: OnLimit::Stop,
            max_steps: 200,
            max_cost_cents: 30,
            max_minutes: 0,
            ..TurnLimits::default()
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
        let at = budget
            .notice(dir.path(), TurnLimit::Cost, 200, None, 0.30)
            .unwrap();
        assert_eq!(at, "Cost limit reached ($0.30).");
        let over = budget
            .notice(dir.path(), TurnLimit::Cost, 200, None, 0.41)
            .unwrap();
        assert_eq!(over, "Cost limit reached ($0.30; spent $0.41).");
    }

    #[test]
    fn a_stop_says_why_its_figure_is_an_estimate() {
        let mut start = UsageTotals::default();
        start.add_broken(0.1, 1.5);
        let mut now = start.clone();
        now.cost = 0.3;
        assert_eq!(Estimate::between(&start, &now), None);
        for _ in 0..9 {
            now.add_broken(0.1, 0.0);
        }
        assert_eq!(Estimate::between(&start, &now), Some(Estimate::Broken));
        let dir = tempfile::tempdir().unwrap();
        let said = TurnBudget::none()
            .notice(
                dir.path(),
                TurnLimit::Cost,
                200,
                Some(Estimate::Broken),
                1.2,
            )
            .unwrap();
        assert!(said.ends_with("(estimate: a reply broke off)"), "{said}");
        now.add_broken(0.0, 0.2);
        assert_eq!(Estimate::between(&start, &now), Some(Estimate::Unpriced));
    }

    #[test]
    fn a_monthly_notice_uses_the_starting_allowance_not_the_total_or_task_cap() {
        let dir = tempfile::tempdir().unwrap();
        let mut budget = TurnBudget::none();
        budget.max_cost = Some(5.0);
        budget.month_left = Some(0.75);
        let notice = budget
            .notice(dir.path(), TurnLimit::Monthly, 200, None, 1.25)
            .unwrap();
        assert!(
            notice.contains("$0.75") && notice.contains("$1.25"),
            "{notice}"
        );
        assert!(!notice.contains("$5.00") && !notice.contains("estimate"));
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

    /// A turn with 30 minutes works for 10, waits for 40 and still has 20.
    #[tokio::test(start_paused = true)]
    async fn waiting_for_the_service_is_not_working_time() {
        let minutes = |n: u64| Duration::from_secs(n * 60);
        let limits = TurnLimits {
            max_minutes: 30,
            on_limit: OnLimit::Stop,
            ..TurnLimits::default()
        };
        let chat = task_chat(0.0);
        // A headless run's limit is a promise: there the wait counts.
        for (firm, left, reached) in [
            (false, Some(minutes(20)), None),
            (true, None, Some(TurnLimit::Time)),
        ] {
            let mut budget = for_turn(&chat, settings(limits), None, None, None).1;
            if firm {
                budget = budget.with_run_time(Some(minutes(30)));
            }
            tokio::time::advance(minutes(50)).await;
            budget.not_worked(minutes(40));
            assert_eq!(budget.which(0.0), reached);
            assert_eq!(budget.deadline_left(), firm.then_some(Duration::ZERO));
            if left.is_some() {
                assert_eq!(budget.time_left(), left);
            }
            // The same for its workers.
            let shared = Arc::new(budget.for_workers(&UsageTotals::default(), 1000));
            let idle = shared.wait();
            tokio::time::advance(minutes(25)).await;
            drop(idle);
            assert_eq!(shared.time_gone(), firm);
        }
    }
}
