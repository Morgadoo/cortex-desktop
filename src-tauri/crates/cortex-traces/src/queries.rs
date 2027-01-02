//! Reading runs back: lists with filters, and one run in detail.

use super::*;

/// A run, as `query_traces` lists it.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RunRow {
    pub id: String,
    pub conversation: String,
    pub agent: Option<String>,
    pub model: String,
    pub started_at: DateTime<Utc>,
    pub outcome: Option<String>,
    pub steps: i64,
    pub cost: f64,
    pub tool_calls: i64,
    pub failed_tool_calls: i64,
    /// The run whose tool started it. `None` here and below: not known, or none.
    pub parent: Option<String>,
    pub millis: Option<i64>,
    pub model_ms: Option<i64>,
    /// Of its steps' tools, without the time in which the person was asked, which is `wait_ms`.
    pub tool_ms: Option<i64>,
    pub wait_ms: Option<i64>,
    /// Spent waiting for the service between attempts.
    pub retry_ms: Option<i64>,
    pub estimate: Option<f64>,
    /// What a program in place of a model reported, in and out together.
    pub tokens: Option<i64>,
}

/// Which runs to list.
#[derive(Debug, Clone, Default)]
pub struct RunFilter {
    /// Only the run with this id, or whose id begins with it.
    pub id: Option<String>,
    pub since: Option<DateTime<Utc>>,
    /// `done`, `unverified`, `stopped`, `cancelled` or `error`.
    pub outcome: Option<String>,
    /// Only runs that called this tool.
    pub tool: Option<String>,
    /// Only runs with a failed tool call.
    pub failed_tools: bool,
    pub limit: usize,
}

/// Runs matching `filter`, newest first.
pub fn runs(config_dir: &Path, filter: &RunFilter) -> Vec<RunRow> {
    with(config_dir, |c| {
        let mut stmt = c.prepare(
            "SELECT r.id, r.conversation, r.agent, r.model, r.started_at, r.outcome, r.steps, r.cost,
                    (SELECT COUNT(*) FROM tool_calls t WHERE t.run = r.id),
                    (SELECT COUNT(*) FROM tool_calls t WHERE t.run = r.id AND t.ok = 0),
                    r.parent, r.millis, r.retry_ms, r.estimate, r.tokens, r.model_ms, r.tool_ms, r.wait_ms
             FROM runs r
             WHERE r.started_at >= ?1
               AND (?2 IS NULL OR r.outcome = ?2)
               AND (?3 IS NULL OR EXISTS (SELECT 1 FROM tool_calls t WHERE t.run = r.id AND t.tool = ?3))
               AND (?4 = 0 OR EXISTS (SELECT 1 FROM tool_calls t WHERE t.run = r.id AND t.ok = 0))
               AND (?6 IS NULL OR substr(r.id, 1, length(?6)) = ?6)
             ORDER BY r.id = ?6 DESC, r.started_at DESC LIMIT ?5",
        )?;
        let rows = stmt.query_map(
            params![
                filter.since.map_or(0, |s| s.timestamp_millis()),
                filter.outcome,
                filter.tool,
                filter.failed_tools,
                filter.limit.clamp(1, 200) as i64,
                filter.id
            ],
            |r| {
                Ok(RunRow {
                    id: r.get(0)?,
                    conversation: r.get(1)?,
                    agent: r.get(2)?,
                    model: r.get(3)?,
                    started_at: time(r.get(4)?),
                    outcome: r.get(5)?,
                    steps: r.get(6)?,
                    cost: r.get(7)?,
                    tool_calls: r.get(8)?,
                    failed_tool_calls: r.get(9)?,
                    parent: r.get(10)?,
                    millis: r.get(11)?,
                    retry_ms: r.get(12)?,
                    estimate: r.get(13)?,
                    tokens: r.get(14)?,
                    model_ms: r.get(15)?,
                    tool_ms: r.get(16)?,
                    wait_ms: r.get(17)?,
                })
            },
        )?;
        rows.collect()
    })
    .unwrap_or_default()
}

/// One attempt of a model in a run. `None`: not known.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AttemptRow {
    pub step: i64,
    pub model: String,
    pub millis: i64,
    pub wait_before_ms: Option<i64>,
    pub first_ms: Option<i64>,
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub counted: Option<bool>,
    pub outcome: Option<String>,
    pub error: Option<String>,
}

/// One call of a tool in a run. `None`: not known.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ToolRow {
    pub tool: String,
    pub millis: i64,
    pub ok: bool,
    pub run_ms: Option<i64>,
    pub wait_ms: Option<i64>,
    pub outcome: Option<String>,
    pub kind: Option<String>,
    pub bytes: Option<i64>,
    pub place: Option<String>,
    pub nested: Option<bool>,
}

/// One run in full: its model calls, tool calls, and what it had in front of it and used.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RunDetail {
    pub run: RunRow,
    pub model_calls: Vec<AttemptRow>,
    pub tool_calls: Vec<ToolRow>,
    /// (kind, id, used)
    pub artifacts: Vec<(String, String, bool)>,
}

pub fn run_detail(config_dir: &Path, run: &str) -> Option<RunDetail> {
    let filter = RunFilter {
        id: Some(run.to_string()).filter(|id| !id.is_empty()),
        limit: 1,
        ..RunFilter::default()
    };
    filter.id.as_ref()?;
    let row = runs(config_dir, &filter).into_iter().next()?;
    let id = row.id.clone();
    with(config_dir, |c| {
        let mut stmt = c.prepare("SELECT step, model, millis, wait_before_ms, first_ms, input_tokens, output_tokens, counted, outcome, error FROM model_calls WHERE run = ?1 ORDER BY at, rowid")?;
        let model_calls = stmt
            .query_map(params![id], |r| {
                Ok(AttemptRow {
                    step: r.get(0)?,
                    model: r.get(1)?,
                    millis: r.get(2)?,
                    wait_before_ms: r.get(3)?,
                    first_ms: r.get(4)?,
                    input_tokens: r.get(5)?,
                    output_tokens: r.get(6)?,
                    counted: r.get(7)?,
                    outcome: r.get(8)?,
                    error: r.get(9)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let mut stmt =
            c.prepare("SELECT tool, millis, ok, run_ms, wait_ms, outcome, kind, bytes, place, nested FROM tool_calls WHERE run = ?1 ORDER BY at, rowid")?;
        let tool_calls = stmt
            .query_map(params![id], |r| {
                Ok(ToolRow {
                    tool: r.get(0)?,
                    millis: r.get(1)?,
                    ok: r.get(2)?,
                    run_ms: r.get(3)?,
                    wait_ms: r.get(4)?,
                    outcome: r.get(5)?,
                    kind: r.get(6)?,
                    bytes: r.get(7)?,
                    place: r.get(8)?,
                    nested: r.get(9)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let mut stmt =
            c.prepare("SELECT kind, id, used FROM run_artifacts WHERE run = ?1 ORDER BY kind, id")?;
        let artifacts = stmt
            .query_map(params![id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(RunDetail {
            run: row,
            model_calls,
            tool_calls,
            artifacts,
        })
    })
}
