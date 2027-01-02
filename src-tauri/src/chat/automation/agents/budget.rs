//! What an agent spent this month, and the budget that stops it.

use super::*;
use crate::chat::error::ChatError;

/// What an agent's conversations cost this calendar month.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(
    feature = "typescript",
    derive(ts_rs::TS),
    ts(export, rename = "AgentSpend")
)]
pub struct Spend {
    pub runs: usize,
    #[cfg_attr(feature = "typescript", ts(type = "number"))]
    pub tokens: u64,
    pub cost: f64,
    /// Tokens of chats on a model elsewhere whose price is not known, so `cost` leaves them out:
    /// the page then says the cost is unknown rather than "$0" (U2-17).
    #[cfg_attr(feature = "typescript", ts(type = "number"))]
    pub unpriced_tokens: u64,
    /// What those calls would cost at the conservative price the budget counts them at
    /// (`pricing::ESTIMATE`, change `agent-computer-ux`).
    pub estimated_cost: f64,
}

/// Whether a chat's tokens went to a model elsewhere at a price nobody reported: counted at an
/// estimate, or from before the estimate existed.
fn unpriced(
    file: &crate::chat::providers::ProvidersFile,
    c: &crate::chat::store::ConversationSummary,
) -> bool {
    c.estimated_cost > 0.0
        || (c.tokens > 0
            && c.cost <= 0.0
            && c.model
                .as_deref()
                .is_some_and(|m| !crate::chat::profiles::runs_here(file, m)))
}

pub(in crate::chat) fn spend_this_month(
    config_dir: &Path,
) -> std::collections::HashMap<String, Spend> {
    use chrono::Datelike;
    let now = Utc::now();
    let file = crate::chat::providers::load(config_dir);
    let mut out: std::collections::HashMap<String, Spend> = Default::default();
    for c in crate::chat::store::list_conversations(config_dir) {
        let Some(agent) = c.agent_id.clone() else {
            continue;
        };
        if c.updated_at.year() != now.year() || c.updated_at.month() != now.month() {
            continue;
        }
        let entry = out.entry(agent).or_default();
        entry.runs += 1;
        entry.tokens += c.tokens;
        entry.cost += c.cost;
        entry.estimated_cost += c.estimated_cost;
        if unpriced(&file, &c) {
            entry.unpriced_tokens += c.tokens;
        }
    }
    out
}

/// What `agent` has spent this calendar month, known costs and estimates: the larger of the
/// trace database's total and its conversations', so a run traced before prices were known
/// (or a chat whose estimate the traces do not hold) still counts. What other apps asked of it
/// has no conversation, only its trace.
fn spent_this_month(config_dir: &Path, agent: &str) -> f64 {
    let month_start = {
        use chrono::{Datelike, TimeZone};
        let now = Utc::now();
        Utc.with_ymd_and_hms(now.year(), now.month(), 1, 0, 0, 0)
            .single()
            .unwrap_or(now)
    };
    let chats = spend_this_month(config_dir)
        .get(agent)
        .map_or(0.0, |s| s.cost + s.estimated_cost);
    let traced = crate::chat::traces::agent_cost(config_dir, agent, month_start).unwrap_or(0.0);
    let outside = crate::chat::traces::agent_cost_outside_chats(config_dir, agent, month_start);
    (chats + outside).max(traced)
}

/// What is left of the agent's monthly budget, in US dollars, when it has one; at most zero once
/// it is spent. The turn stops there ([`crate::chat::turn`]'s limits).
pub(in crate::chat) fn left_this_month(config_dir: &Path, agent: &Agent) -> Option<f64> {
    let budget = agent.monthly_budget.filter(|b| *b > 0.0)?;
    Some(budget - spent_this_month(config_dir, &agent.id))
}

/// Refuses a turn when the agent's monthly budget is used up.
pub(in crate::chat) fn check_budget(config_dir: &Path, agent: &Agent) -> Result<(), ChatError> {
    let Some(budget) = agent.monthly_budget.filter(|b| *b > 0.0) else {
        return Ok(());
    };
    let spent = spent_this_month(config_dir, &agent.id);
    if spent >= budget {
        return Err(ChatError::Invalid(format!(
            "{} has used its monthly budget (${spent:.2} of ${budget:.2}). Raise the budget on its page to continue.",
            agent.name
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chat(dir: &Path, id: &str, model: &str, tokens: u64, cost: f64) {
        let mut c = crate::chat::store::Conversation::new(id.into(), None, Some(model.into()));
        c.agent_id = Some("brief".into());
        c.usage.input_tokens = tokens;
        c.usage.cost = cost;
        crate::chat::store::save_conversation(dir, &c).unwrap();
    }

    /// U2-17: tokens on a model elsewhere with no known price are counted apart, so the page
    /// says "cost unknown" instead of "$0"; a model on this computer is free, and priced chats
    /// add to the cost as before.
    #[test]
    fn tokens_without_a_price_are_counted_apart() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        chat(
            d,
            "11111111-1111-4111-8111-111111111111",
            "openai/claude-haiku-5-5",
            134_000,
            0.0,
        );
        let local = format!("{}/qwen3-4b", crate::chat::local_models::VENDOR);
        chat(
            d,
            "22222222-2222-4222-8222-222222222222",
            &local,
            5_000,
            0.0,
        );
        chat(
            d,
            "33333333-3333-4333-8333-333333333333",
            "anthropic/claude-haiku-5-5",
            1_000,
            0.25,
        );
        let spend = &spend_this_month(d)["brief"];
        assert_eq!(spend.unpriced_tokens, 134_000);
        assert_eq!(spend.tokens, 140_000);
        assert!((spend.cost - 0.25).abs() < 1e-9);
    }

    /// An estimate counts against the budget, and what is left is what the turn may spend.
    #[test]
    fn estimates_count_against_the_budget() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        let mut c = crate::chat::store::Conversation::new(
            "44444444-4444-4444-8444-444444444444".into(),
            None,
            Some("openai/no-such-model".into()),
        );
        c.agent_id = Some("brief".into());
        c.usage.input_tokens = 100_000;
        c.usage.cost = 0.5;
        c.usage.estimated_cost = 1.0;
        crate::chat::store::save_conversation(d, &c).unwrap();
        let spend = &spend_this_month(d)["brief"];
        assert!((spend.estimated_cost - 1.0).abs() < 1e-9);
        assert_eq!(spend.unpriced_tokens, 100_000);
        let agent = Agent {
            id: "brief".into(),
            name: "Brief".into(),
            monthly_budget: Some(2.0),
            ..Agent::default()
        };
        let left = left_this_month(d, &agent).unwrap();
        assert!((left - 0.5).abs() < 1e-9);
        assert!(check_budget(d, &agent).is_ok());
        let tight = Agent {
            monthly_budget: Some(1.5),
            ..agent.clone()
        };
        assert!(
            check_budget(d, &tight).is_err(),
            "1.5 spent with the estimate"
        );
        assert!(left_this_month(d, &Agent::default()).is_none());
    }

    /// A program in place of a model has its cost only in the traces, and it counts there once.
    #[test]
    fn what_a_program_reported_counts_once() {
        use crate::chat::traces;
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        let mut c = crate::chat::store::Conversation::new("c1".into(), None, None);
        c.agent_id = Some("brief".into());
        crate::chat::store::save_conversation(d, &c).unwrap();
        for (run, cost) in [("r1", Some(1.0)), ("r2", Some(0.5)), ("r3", None)] {
            traces::start_run(d, run, "c1", Some("brief"), "agentcli/claude");
            traces::reported(d, run, Some(300), cost);
        }
        assert!((spent_this_month(d, "brief") - 1.5).abs() < 1e-9);
        assert_eq!(spent_this_month(d, "another"), 0.0);
        // The agent's page counts chats, not runs.
        assert_eq!(spend_this_month(d)["brief"].runs, 1);
    }
}
