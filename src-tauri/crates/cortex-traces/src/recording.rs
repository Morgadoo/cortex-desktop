//! Recording a run as it happens: its start and end, each model call and each tool call.

use super::*;

/// Whether the run is recorded, so that what it costs can be counted.
pub fn start_run(
    config_dir: &Path,
    run: &str,
    conversation: &str,
    agent: Option<&str>,
    model: &str,
) -> bool {
    with(config_dir, |c| {
        c.execute(
            "INSERT OR REPLACE INTO runs (id, conversation, agent, model, started_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![run, conversation, agent, model, now()],
        )
    })
    .is_some()
}

/// The run whose tool started this one: its work is part of that run's time.
pub fn started_by(config_dir: &Path, run: &str, parent: &str) {
    let sql = "UPDATE runs SET parent = ?2 WHERE id = ?1";
    with(config_dir, |c| c.execute(sql, params![run, parent]));
}

/// `outcome` is `done`, `unverified`, `stopped`, `cancelled` or `error`.
pub fn end_run(config_dir: &Path, run: &str, outcome: &str, millis: Option<u64>) {
    with(config_dir, |c| {
        c.execute(
            "UPDATE runs SET ended_at = ?2, outcome = ?3, millis = ?4 WHERE id = ?1",
            params![run, now(), outcome, millis.map(|ms| ms as i64)],
        )
    });
}

/// A wait for the service that no attempt followed.
pub fn waited(config_dir: &Path, run: &str, millis: u64) {
    let sql = "UPDATE runs SET retry_ms = COALESCE(retry_ms, 0) + ?2 WHERE id = ?1";
    with(config_dir, |c| c.execute(sql, params![run, millis as i64]));
}

/// What a program that answered in place of a model said of its run. The `estimate` stays null
/// where it gave no cost in US dollars, since `cost` cannot be null.
pub fn reported(config_dir: &Path, run: &str, tokens: Option<u64>, cost: Option<f64>) {
    with(config_dir, |c| {
        c.execute(
            "UPDATE runs SET tokens = ?2, cost = COALESCE(?3, 0), estimate = ?3 * 0 WHERE id = ?1",
            params![run, tokens.map(|n| n as i64), cost],
        )
    });
}

/// One attempt of a model call, as it ended. `None`: not known.
#[derive(Debug, Clone, Default)]
pub struct ModelCall {
    pub step: usize,
    pub model: String,
    pub millis: u64,
    /// Since the attempt before it ended.
    pub wait_before_ms: Option<u64>,
    /// Until the first piece of the reply, thinking included.
    pub first_ms: Option<u64>,
    pub spent: Spent,
    pub cache_read: Option<u64>,
    pub cache_write: Option<u64>,
    /// Whether the service gave the tokens; `false` when they were estimated from the bytes.
    pub counted: Option<bool>,
    /// A cost that is not known, beside the one that is.
    pub estimate: f64,
    /// `ok`, `failed` or `stopped`.
    pub outcome: &'static str,
    /// `busy`, `unreachable`, `broke_off` or `failed`.
    pub error: Option<&'static str>,
}

/// Records `call` and adds it to its run. A run in no conversation keeps the estimate in its cost,
/// which is all that a budget reads of it.
pub fn model_call(config_dir: &Path, run: &str, call: &ModelCall) {
    let int = |n: Option<u64>| n.map(|n| n as i64);
    let (step, millis) = (call.step as i64, call.millis as i64);
    let (input, output) = (
        call.spent.input_tokens as i64,
        call.spent.output_tokens as i64,
    );
    let (wait, cost, estimate) = (int(call.wait_before_ms), call.spent.cost, call.estimate);
    with(config_dir, |c| {
        let c = c.unchecked_transaction()?;
        c.execute(
            "INSERT INTO model_calls (run, step, model, at, millis, input_tokens, output_tokens, cost, error, wait_before_ms, first_ms, cache_read, cache_write, counted, estimate, outcome) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)",
            params![run, step, call.model, now(), millis, input, output, cost, call.error, wait, int(call.first_ms), int(call.cache_read), int(call.cache_write), call.counted, estimate, call.outcome],
        )?;
        c.execute(
            "UPDATE runs SET steps = MAX(steps, ?2 + 1), input_tokens = input_tokens + ?3, output_tokens = output_tokens + ?4,
                 cost = cost + ?5 + iif(conversation = '', ?6, 0), estimate = COALESCE(estimate, 0) + iif(conversation = '', 0, ?6),
                 model_ms = COALESCE(model_ms, 0) + ?7, retry_ms = COALESCE(retry_ms, 0) + COALESCE(?8, 0) WHERE id = ?1",
            params![run, step, input, output, cost, estimate, millis, wait],
        )?;
        c.commit()
    });
}

pub fn tool_call(config_dir: &Path, run: &str, tool: &str, millis: u64, ok: bool) {
    tool_call_at(config_dir, run, tool, Utc::now(), millis, ok);
}

/// [`tool_call`], at a given time. One transaction: a turn goes on only once this returns.
pub fn tool_call_at(
    config_dir: &Path,
    run: &str,
    tool: &str,
    at: DateTime<Utc>,
    millis: u64,
    ok: bool,
) {
    let at = at.timestamp_millis();
    with(config_dir, |c| {
        let c = c.unchecked_transaction()?;
        c.execute(
            "INSERT INTO tool_calls (run, tool, at, millis, ok) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![run, tool, at, millis as i64, ok],
        )?;
        count_use(&c, "tool", tool, at)?;
        // A tool the assistant wrote is also its own artifact, which the lifecycle judges by use.
        if let Some(name) = tool.strip_prefix("script__") {
            count_use(&c, "script_tool", name, at)?;
        }
        // A run of no turn (a tool called by another tool) counts as a use, attributed to no run.
        if !run.is_empty() {
            attributed(&c, run, "tool", tool, true)?;
        }
        c.commit()
    });
}
