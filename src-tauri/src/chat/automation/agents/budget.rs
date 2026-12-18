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
}

/// Whether a chat's tokens went to a model elsewhere at a price nobody reported.
fn unpriced(c: &crate::chat::store::ConversationSummary) -> bool {
    c.tokens > 0
        && c.cost <= 0.0
        && c.model
            .as_deref()
            .is_some_and(|m| !crate::chat::profiles::runs_here(m))
}

pub(in crate::chat) fn spend_this_month(
    config_dir: &Path,
) -> std::collections::HashMap<String, Spend> {
    use chrono::Datelike;
    let now = Utc::now();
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
        if unpriced(&c) {
            entry.unpriced_tokens += c.tokens;
        }
    }
    out
}

/// Refuses a turn when the agent's monthly budget is used up.
pub(in crate::chat) fn check_budget(config_dir: &Path, agent: &Agent) -> Result<(), ChatError> {
    let Some(budget) = agent.monthly_budget.filter(|b| *b > 0.0) else {
        return Ok(());
    };
    // The trace database knows each run's cost; before any run is traced this month, the
    // conversations are added up as before.
    let month_start = {
        use chrono::{Datelike, TimeZone};
        let now = Utc::now();
        Utc.with_ymd_and_hms(now.year(), now.month(), 1, 0, 0, 0)
            .single()
            .unwrap_or(now)
    };
    let spent =
        crate::chat::traces::agent_cost(config_dir, &agent.id, month_start).unwrap_or_else(|| {
            spend_this_month(config_dir)
                .get(&agent.id)
                .map_or(0.0, |s| s.cost)
        });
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
}
