//! Statistics from the traces: per tool, per model, usage and cost, and failures.

use super::*;

/// Per tool, over a period. A call that was stopped or never ran is neither a call nor a failure
/// here: each has its own count.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct ToolStat {
    pub tool: String,
    pub calls: i64,
    pub failures: i64,
    pub stopped: i64,
    /// Declined, refused by a rule, or stopped before it was let through.
    pub not_run: i64,
    /// `None` here and below: not known.
    pub avg_ms: Option<i64>,
    /// Of the time a call ran, by nearest rank.
    pub median_ms: Option<i64>,
    /// Only with [`ENOUGH_FOR_P95`] calls.
    pub p95_ms: Option<i64>,
    pub slowest_ms: Option<i64>,
}

const ENOUGH_FOR_P95: i64 = 20;
/// Tools in a report that a model reads.
const TOOLS_LISTED: usize = 20;

/// Per model, over a period: the attempts that ended and those that were stopped, tokens and cost.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ModelStat {
    pub model: String,
    pub calls: i64,
    pub failures: i64,
    pub stopped: i64,
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub cost: f64,
    pub estimate: f64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Usage {
    pub since: DateTime<Utc>,
    pub runs: i64,
    pub failed_runs: i64,
    pub cost: f64,
    /// What the calls without a known cost may have cost.
    pub estimate: f64,
    pub tools: Vec<ToolStat>,
    pub models: Vec<ModelStat>,
}

/// The tools called between `from` and `to`, or only `tool`, most used first.
fn tool_stats(
    c: &Connection,
    tool: Option<&str>,
    from: i64,
    to: i64,
) -> rusqlite::Result<Vec<ToolStat>> {
    c.prepare(
        "WITH calls AS (
             SELECT tool, millis, ok, outcome, COALESCE(outcome, '') NOT IN ('stopped', 'not_run') AS ended,
                    CASE WHEN COALESCE(outcome, '') NOT IN ('stopped', 'not_run') THEN run_ms END AS ran
             FROM tool_calls WHERE at >= ?1 AND at < ?2 AND (?3 IS NULL OR tool = ?3)
         ), ranked AS (
             SELECT *, ROW_NUMBER() OVER (PARTITION BY tool ORDER BY ran NULLS LAST) AS n,
                    COUNT(ran) OVER (PARTITION BY tool) AS timed
             FROM calls
         )
         SELECT tool, SUM(ended), SUM(ended AND ok = 0),
                COUNT(*) FILTER (WHERE outcome = 'stopped'), COUNT(*) FILTER (WHERE outcome = 'not_run'),
                CAST(AVG(millis) FILTER (WHERE ended) AS INTEGER),
                MIN(ran) FILTER (WHERE n * 2 >= timed),
                MIN(ran) FILTER (WHERE n * 20 >= timed * 19 AND timed >= ?4), MAX(ran)
         FROM ranked GROUP BY tool ORDER BY COUNT(*) DESC, tool",
    )?
    .query_map(params![from, to, tool, ENOUGH_FOR_P95], |r| {
        Ok(ToolStat {
            tool: r.get(0)?,
            calls: r.get(1)?,
            failures: r.get(2)?,
            stopped: r.get(3)?,
            not_run: r.get(4)?,
            avg_ms: r.get(5)?,
            median_ms: r.get(6)?,
            p95_ms: r.get(7)?,
            slowest_ms: r.get(8)?,
        })
    })?
    .collect()
}

/// One tool's calls and failures between `from` and `to`.
pub fn tool_stat(
    config_dir: &Path,
    tool: &str,
    from: DateTime<Utc>,
    to: DateTime<Utc>,
) -> ToolStat {
    let (from, to) = (from.timestamp_millis(), to.timestamp_millis());
    with(config_dir, |c| tool_stats(c, Some(tool), from, to))
        .and_then(|found| found.into_iter().next())
        .unwrap_or_else(|| ToolStat {
            tool: tool.to_string(),
            ..ToolStat::default()
        })
}

/// Usage since `since`: runs, cost, and per tool and model, most used first.
pub fn usage(config_dir: &Path, since: DateTime<Utc>) -> Usage {
    let from = since.timestamp_millis();
    let empty = Usage {
        since,
        runs: 0,
        failed_runs: 0,
        cost: 0.0,
        estimate: 0.0,
        tools: Vec::new(),
        models: Vec::new(),
    };
    with(config_dir, |c| {
        let (runs, failed_runs, cost, estimate): (i64, i64, f64, f64) = c.query_row(
            "SELECT COUNT(*), COALESCE(SUM(outcome = 'error'), 0), COALESCE(SUM(cost), 0), COALESCE(SUM(estimate), 0) FROM runs WHERE started_at >= ?1",
            params![from],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )?;
        let tools = tool_stats(c, None, from, i64::MAX)?;
        let mut stmt = c.prepare(
            "SELECT model, SUM(outcome IS NOT 'stopped'), SUM(error IS NOT NULL), SUM(outcome IS 'stopped'), SUM(input_tokens), SUM(output_tokens), SUM(cost), COALESCE(SUM(estimate), 0) FROM model_calls WHERE at >= ?1 GROUP BY model ORDER BY COUNT(*) DESC, model",
        )?;
        let models = stmt
            .query_map(params![from], |r| {
                Ok(ModelStat {
                    model: r.get(0)?,
                    calls: r.get(1)?,
                    failures: r.get(2)?,
                    stopped: r.get(3)?,
                    input_tokens: r.get(4)?,
                    output_tokens: r.get(5)?,
                    cost: r.get(6)?,
                    estimate: r.get(7)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(Usage {
            since,
            runs,
            failed_runs,
            cost,
            estimate,
            tools,
            models,
        })
    })
    .unwrap_or(empty)
}

/// What an agent's runs cost since `since`, or `None` when nothing was traced.
pub fn agent_cost(config_dir: &Path, agent: &str, since: DateTime<Utc>) -> Option<f64> {
    with(config_dir, |c| {
        c.query_row(
            "SELECT COUNT(*), COALESCE(SUM(cost), 0) FROM runs WHERE agent = ?1 AND started_at >= ?2",
            params![agent, since.timestamp_millis()],
            |r| Ok((r.get::<_, i64>(0)?, r.get::<_, f64>(1)?)),
        )
    })
    .and_then(|(runs, cost)| (runs > 0).then_some(cost))
}

/// What an agent's runs in no conversation cost since `since`: another app's requests.
pub fn agent_cost_outside_chats(config_dir: &Path, agent: &str, since: DateTime<Utc>) -> f64 {
    with(config_dir, |c| {
        c.query_row(
            "SELECT COALESCE(SUM(cost), 0) FROM runs WHERE agent = ?1 AND conversation = '' AND started_at >= ?2",
            params![agent, since.timestamp_millis()],
            |r| r.get(0),
        )
    })
    .unwrap_or(0.0)
}

/// The usage report the model reads, as compact JSON.
pub fn usage_report(config_dir: &Path, days: i64) -> String {
    let since = Utc::now() - chrono::Duration::days(days.clamp(1, 365));
    let ratings: Vec<serde_json::Value> = ratings(config_dir, since)
        .into_iter()
        .map(|(model, good, bad)| serde_json::json!({ "model": model, "good": good, "bad": bad }))
        .collect();
    let signals: serde_json::Map<String, serde_json::Value> = signal_counts(config_dir, since)
        .into_iter()
        .map(|(kind, n)| (kind, n.into()))
        .collect();
    let mut usage = usage(config_dir, since);
    let more_tools = usage.tools.len().saturating_sub(TOOLS_LISTED);
    usage.tools.truncate(TOOLS_LISTED);
    serde_json::to_string_pretty(&serde_json::json!({
        "usage": usage,
        "moreTools": more_tools,
        "ratings": ratings,
        "signals": signals,
    }))
    .unwrap_or_default()
}

/// The kinds of the failures since `since`, most often first: (tool or model, kind, times).
pub fn failure_kinds(config_dir: &Path, since: DateTime<Utc>) -> Vec<(String, String, i64)> {
    with(config_dir, |c| {
        c.prepare(
            "SELECT name, kind, COUNT(*) FROM (
                 SELECT tool AS name, COALESCE(kind, 'unknown') AS kind FROM tool_calls WHERE at >= ?1 AND ok = 0
                 UNION ALL SELECT model, error FROM model_calls WHERE at >= ?1 AND error IS NOT NULL
             ) GROUP BY name, kind ORDER BY COUNT(*) DESC, name, kind",
        )?
        .query_map([since.timestamp_millis()], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })?
        .collect()
    })
    .unwrap_or_default()
}

/// What failed over the period, most often first: tools with failures and models with errors.
pub fn failure_report(config_dir: &Path, days: i64) -> String {
    let since = Utc::now() - chrono::Duration::days(days.clamp(1, 365));
    let u = usage(config_dir, since);
    let tools: Vec<&ToolStat> = {
        let mut t: Vec<&ToolStat> = u.tools.iter().filter(|t| t.failures > 0).collect();
        t.sort_by(|a, b| b.failures.cmp(&a.failures).then(a.tool.cmp(&b.tool)));
        t
    };
    let models: Vec<&ModelStat> = u.models.iter().filter(|m| m.failures > 0).collect();
    let kinds: Vec<serde_json::Value> = failure_kinds(config_dir, since)
        .into_iter()
        .take(TOOLS_LISTED)
        .map(|(of, kind, times)| serde_json::json!({ "of": of, "kind": kind, "times": times }))
        .collect();
    serde_json::to_string_pretty(&serde_json::json!({
        "since": since,
        "runs": u.runs,
        "failedRuns": u.failed_runs,
        "failingTools": tools,
        "failingModels": models,
        "kinds": kinds,
    }))
    .unwrap_or_default()
}
