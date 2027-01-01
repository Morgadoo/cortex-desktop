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
    /// The reusable login id; empty for provider turns and programs without sessions.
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

impl CodeTask {
    /// Persist the login boundary before a provider can receive the prompt, even
    /// if the driver never returns a run to record. Do not count a run here.
    pub(in crate::chat) fn invalidate_agent_login(
        &self,
        config_dir: &Path,
        conversation: &str,
        agent: &str,
    ) -> Result<(), ChatError> {
        if session_for(self, conversation, agent).is_none_or(|s| s.session_id.is_empty()) {
            return Ok(());
        }
        let mut current = load_task(config_dir, &self.id)?;
        for session in &mut current.agent_sessions {
            if session.conversation == conversation && session.agent == agent {
                session.session_id.clear();
                session.cost_seen = None;
            }
        }
        save_task(config_dir, &mut current)
    }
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
pub(in crate::chat) fn run_cost(reported: &Reported, seen: Option<&Cost>) -> Option<Cost> {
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
/// reported. Returns what the run cost, when that is known.
pub(in crate::chat) fn record(
    config_dir: &Path,
    task_id: &str,
    run: &AgentRun<'_>,
) -> Result<Option<Cost>, ChatError> {
    let mut task = load_task(config_dir, task_id)?;
    let cost = apply(&mut task, run);
    save_task(config_dir, &mut task)?;
    Ok(cost)
}

fn apply(task: &mut CodeTask, run: &AgentRun<'_>) -> Option<Cost> {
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
        usage.tokens = Some(usage.tokens.unwrap_or(0).saturating_add(n));
    }
    if let Some(cost) = &cost {
        add_cost(&mut usage.costs, cost);
    }
    let cost_seen = run.reported.session_cost.clone().or_else(|| seen.cloned());
    task.agent_sessions.push(AgentSession {
        conversation: run.conversation.to_string(),
        agent: run.agent.to_string(),
        name: run.name.to_string(),
        // A fresh run without a reusable id (including provider access) must
        // clear the previous login session. Only an actual resume can retain it.
        session_id: match (run.session, run.resume) {
            (Some(id), _) => id.to_owned(),
            (None, Resume::Resumed) => previous.map(|p| p.session_id).unwrap_or_default(),
            _ => String::new(),
        },
        resume: run.resume,
        cost_seen,
        at: Utc::now(),
    });
    cost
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
    fn provider_without_an_outcome_only_invalidates_the_matching_login() {
        use crate::chat::store;
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let mut t = task();
        let reported = Reported {
            session_cost: Cost::usd(0.25),
            ..Default::default()
        };
        let mut login = run("login", Resume::New, &reported);
        apply(&mut t, &login);
        login.agent = "agentcli/other";
        apply(&mut t, &login);
        login.agent = "acp/fake";
        login.conversation = "other";
        apply(&mut t, &login);
        let usage = t.agent_usage.clone();
        // A missing task must block the launch, not leave a resumable login.
        assert!(t.invalidate_agent_login(root, "c", "acp/fake").is_err());
        let repos = serde_json::json!([{
            "id": "r", "name": "fixture", "path": root, "addedAt": Utc::now()
        }]);
        store::write_json(&store::chat_dir(root).join("repos.json"), &repos).unwrap();
        save_task(root, &mut t).unwrap();
        t.invalidate_agent_login(root, "c", "acp/fake").unwrap();
        // Simulate cancellation or an error: no call to record() before reload.
        let t = load_task(root, &t.id).unwrap();
        let previous = session_for(&t, "c", "acp/fake").unwrap();
        assert!(previous.session_id.is_empty());
        assert_eq!(previous.cost_seen, None);
        assert_eq!(t.agent_usage, usage);
        for (chat, agent) in [("c", "agentcli/other"), ("other", "acp/fake")] {
            let other = session_for(&t, chat, agent).unwrap();
            assert_eq!(other.session_id, "login");
            assert_eq!(other.cost_seen, reported.session_cost);
        }
    }

    #[test]
    fn a_fresh_run_without_a_session_clears_the_login_id_and_cost_baseline() {
        let mut t = task();
        let reported = Reported {
            session_cost: Cost::usd(0.25),
            ..Default::default()
        };
        apply(&mut t, &run("login", Resume::New, &reported));
        let nothing = Reported::default();
        let mut fresh = run("", Resume::New, &nothing);
        fresh.session = None;
        apply(&mut t, &fresh);
        let saved = session_for(&t, "c", "acp/fake").unwrap();
        assert!(saved.session_id.is_empty());
        assert_eq!(saved.cost_seen, None);
        assert_eq!(t.agent_usage.runs, 2);
        assert_eq!(t.agent_usage.costs[0].amount, 0.25);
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
    fn reported_tokens_cannot_overflow_the_task_total() {
        let mut t = task();
        for tokens in [1, u64::MAX] {
            let reported = Reported {
                tokens: Some(tokens),
                ..Default::default()
            };
            apply(&mut t, &run("s1", Resume::Resumed, &reported));
        }
        assert_eq!(t.agent_usage.tokens, Some(u64::MAX));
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
