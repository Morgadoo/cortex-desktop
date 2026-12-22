//! What a code task keeps of the external agents that work in it (R3.10): the session each of its
//! chats has with each agent, so the next turn resumes it, also after a restart, and the tokens
//! and money the agents reported, added up for the task. Nothing is estimated: a run that reports
//! nothing is counted as not measured, and the page says "unknown" until something is reported.

use std::path::Path;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::tasks::{load_task, save_task};
use super::CodeTask;
use crate::chat::agent_process::{Cost, Reported, Resume};
use crate::chat::error::ChatError;

/// The session one of the task's chats has with one external agent.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct AgentSession {
    /// The task's chat it belongs to.
    pub conversation: String,
    /// The agent, as a model reference (`acp/claude-code`, `agentcli/codex`).
    pub agent: String,
    /// The agent's name, as the task shows it.
    pub name: String,
    /// The id the agent gave its session; empty for a program that has none.
    pub session_id: String,
    /// How its last turn began.
    pub resume: Resume,
    /// The session's cumulative cost the agent last reported (ACP's `usage_update`), so the next
    /// report adds only what was spent since.
    pub cost_seen: Option<Cost>,
    pub at: DateTime<Utc>,
}

/// What the task's external agents reported, added up.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct AgentUsage {
    /// Runs of an external agent in the task.
    pub runs: u32,
    /// Runs that reported neither tokens nor money.
    pub unmeasured: u32,
    /// Tokens reported; `None` until a run reports some.
    #[cfg_attr(feature = "typescript", ts(type = "number | null"))]
    pub tokens: Option<u64>,
    /// Money reported, one entry per currency; empty until a run reports some.
    pub costs: Vec<Cost>,
}

/// The session `conversation` has with `agent` in `task`, if one was kept.
pub(in crate::chat) fn session_for<'a>(
    task: &'a CodeTask,
    conversation: &str,
    agent: &str,
) -> Option<&'a AgentSession> {
    task.agent_sessions
        .iter()
        .find(|s| s.conversation == conversation && s.agent == agent)
}

/// One external run, as the turn knows it.
pub(in crate::chat) struct AgentRun<'a> {
    pub conversation: &'a str,
    pub agent: &'a str,
    pub name: &'a str,
    /// The session the run ended in, when the agent gave one.
    pub session: Option<&'a str>,
    pub resume: Resume,
    pub reported: &'a Reported,
}

/// Adds `amount` to the entry of its currency.
fn add_cost(costs: &mut Vec<Cost>, amount: &Cost) {
    match costs.iter_mut().find(|c| c.currency == amount.currency) {
        Some(c) => c.amount += amount.amount,
        None => costs.push(amount.clone()),
    }
}

/// What a run cost, from what it reported: its own cost, else the increase of its session's
/// cumulative cost over what was seen before (all of it for a new session, or when the figure
/// went down, as a new session's would).
fn run_cost(reported: &Reported, seen: Option<&Cost>) -> Option<Cost> {
    if let Some(cost) = &reported.cost {
        return Some(cost.clone());
    }
    let now = reported.session_cost.as_ref()?;
    let before = seen
        .filter(|s| s.currency == now.currency && s.amount <= now.amount)
        .map_or(0.0, |s| s.amount);
    Some(Cost {
        amount: now.amount - before,
        currency: now.currency.clone(),
    })
}

/// Keeps a run in the task: its session (replacing the one of the same chat and agent) and what it
/// reported. Returns the task as saved.
pub(in crate::chat) fn record(
    config_dir: &Path,
    task_id: &str,
    run: &AgentRun<'_>,
) -> Result<CodeTask, ChatError> {
    let mut task = load_task(config_dir, task_id)?;
    apply(&mut task, run);
    save_task(config_dir, &mut task)?;
    Ok(task)
}

fn apply(task: &mut CodeTask, run: &AgentRun<'_>) {
    let at = task
        .agent_sessions
        .iter()
        .position(|s| s.conversation == run.conversation && s.agent == run.agent);
    let previous = at.map(|i| task.agent_sessions.remove(i));
    // The cost seen so far belongs to the session it was seen in.
    let same_session = previous.as_ref().is_some_and(|p| {
        run.resume == Resume::Resumed && Some(p.session_id.as_str()) == run.session
    });
    let seen = previous
        .as_ref()
        .filter(|_| same_session)
        .and_then(|p| p.cost_seen.as_ref());
    let cost = run_cost(run.reported, seen);
    let usage = &mut task.agent_usage;
    usage.runs += 1;
    if run.reported.tokens.is_none() && cost.is_none() {
        usage.unmeasured += 1;
    }
    if let Some(n) = run.reported.tokens {
        usage.tokens = Some(usage.tokens.unwrap_or(0) + n);
    }
    if let Some(cost) = &cost {
        add_cost(&mut usage.costs, cost);
    }
    let cost_seen = run.reported.session_cost.clone().or_else(|| seen.cloned());
    task.agent_sessions.push(AgentSession {
        conversation: run.conversation.to_string(),
        agent: run.agent.to_string(),
        name: run.name.to_string(),
        session_id: run
            .session
            .map(str::to_string)
            .or_else(|| previous.map(|p| p.session_id))
            .unwrap_or_default(),
        resume: run.resume,
        cost_seen,
        at: Utc::now(),
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::code::TaskState;

    fn task() -> CodeTask {
        CodeTask {
            id: "t".into(),
            repo_id: "r".into(),
            title: "T".into(),
            branch: "cortex/t".into(),
            base_branch: None,
            base_commit: "abc".into(),
            worktree: "/nowhere".into(),
            state: TaskState::Active,
            conversations: vec!["c".into()],
            snapshot: None,
            last_run: None,
            check: None,
            environment: Default::default(),
            agent: None,
            agent_sessions: Vec::new(),
            agent_usage: AgentUsage::default(),
            pr: None,
            merged: None,
            last_tip: None,
            closed: false,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        }
    }

    fn run<'a>(session: &'a str, resume: Resume, reported: &'a Reported) -> AgentRun<'a> {
        AgentRun {
            conversation: "c",
            agent: "acp/fake",
            name: "Fake",
            session: Some(session),
            resume,
            reported,
        }
    }

    #[test]
    fn reported_usage_adds_up_and_nothing_is_invented() {
        let mut t = task();
        let nothing = Reported::default();
        apply(&mut t, &run("s1", Resume::New, &nothing));
        apply(&mut t, &run("s1", Resume::Resumed, &nothing));
        assert_eq!(t.agent_usage.runs, 2);
        assert_eq!(t.agent_usage.unmeasured, 2);
        assert_eq!(t.agent_usage.tokens, None);
        assert!(t.agent_usage.costs.is_empty());
        assert_eq!(t.agent_sessions.len(), 1);
        assert_eq!(session_for(&t, "c", "acp/fake").unwrap().session_id, "s1");

        // A program's own cost per run, and tokens.
        let mut t = task();
        for (tokens, amount) in [(1200, 0.03), (800, 0.02)] {
            let r = Reported {
                tokens: Some(tokens),
                cost: Cost::usd(amount),
                session_cost: None,
            };
            apply(&mut t, &run("s1", Resume::Resumed, &r));
        }
        assert_eq!(t.agent_usage.tokens, Some(2000));
        assert!((t.agent_usage.costs[0].amount - 0.05).abs() < 1e-9);
        assert_eq!(t.agent_usage.unmeasured, 0);
    }

    #[test]
    fn a_session_cost_counts_what_it_grew_by() {
        let mut t = task();
        let at = |amount: f64| Reported {
            tokens: None,
            cost: None,
            session_cost: Cost::usd(amount),
        };
        apply(&mut t, &run("s1", Resume::New, &at(0.10)));
        apply(&mut t, &run("s1", Resume::Resumed, &at(0.25)));
        assert!((t.agent_usage.costs[0].amount - 0.25).abs() < 1e-9);
        // A new session starts from zero: all of its cost counts.
        apply(&mut t, &run("s2", Resume::Failed, &at(0.05)));
        assert!((t.agent_usage.costs[0].amount - 0.30).abs() < 1e-9);
        // Another currency is kept apart.
        let eur = Reported {
            tokens: None,
            cost: None,
            session_cost: Cost::from_json(&serde_json::json!({"amount": 1.0, "currency": "EUR"})),
        };
        apply(&mut t, &run("s3", Resume::New, &eur));
        assert_eq!(t.agent_usage.costs.len(), 2);
        assert_eq!(session_for(&t, "c", "acp/fake").unwrap().session_id, "s3");
    }
}
