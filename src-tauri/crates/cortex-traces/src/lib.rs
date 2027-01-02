//! Run traces and the artifact registry: what each turn did, what it cost, and how often each
//! tool, skill and memory is used, in a SQLite database at `chat/traces.db`.
//!
//! Only measurements go here: names, ids, times, token counts, prices and whether something
//! failed. Arguments, results and messages do not: they stay in the encrypted conversation files
//! and activity log, since this database is not sealed at rest. That is enough to answer "which
//! tools failed most this week, and what did they cost", for the user and for the model (the
//! `usage_stats` and `failure_summary` built-ins).
//!
//! No tool can write here; only the engine records. Losing the file loses statistics, never data.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use chrono::{DateTime, Utc};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS runs (
    id TEXT PRIMARY KEY,
    conversation TEXT NOT NULL,
    agent TEXT,
    model TEXT NOT NULL,
    started_at INTEGER NOT NULL,
    ended_at INTEGER,
    outcome TEXT,
    steps INTEGER NOT NULL DEFAULT 0,
    input_tokens INTEGER NOT NULL DEFAULT 0,
    output_tokens INTEGER NOT NULL DEFAULT 0,
    cost REAL NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS model_calls (
    run TEXT NOT NULL,
    step INTEGER NOT NULL,
    model TEXT NOT NULL,
    at INTEGER NOT NULL,
    millis INTEGER NOT NULL,
    input_tokens INTEGER NOT NULL,
    output_tokens INTEGER NOT NULL,
    cost REAL NOT NULL,
    error TEXT
);
CREATE TABLE IF NOT EXISTS tool_calls (
    run TEXT NOT NULL,
    tool TEXT NOT NULL,
    at INTEGER NOT NULL,
    millis INTEGER NOT NULL,
    ok INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS artifacts (
    kind TEXT NOT NULL,
    id TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'active',
    provenance TEXT,
    critical INTEGER NOT NULL DEFAULT 0,
    loaded INTEGER NOT NULL DEFAULT 0,
    used INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL,
    last_used INTEGER,
    PRIMARY KEY (kind, id)
);
CREATE TABLE IF NOT EXISTS feedback (
    conversation TEXT NOT NULL,
    message INTEGER NOT NULL,
    rating INTEGER NOT NULL,
    model TEXT,
    agent TEXT,
    at INTEGER NOT NULL,
    PRIMARY KEY (conversation, message)
);
CREATE TABLE IF NOT EXISTS run_artifacts (
    run TEXT NOT NULL,
    kind TEXT NOT NULL,
    id TEXT NOT NULL,
    used INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (run, kind, id)
);
CREATE TABLE IF NOT EXISTS signals (
    conversation TEXT NOT NULL,
    message INTEGER,
    kind TEXT NOT NULL,
    at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS runs_by_time ON runs (started_at);
CREATE INDEX IF NOT EXISTS tools_by_time ON tool_calls (at);
CREATE INDEX IF NOT EXISTS models_by_time ON model_calls (at);
CREATE INDEX IF NOT EXISTS tools_by_run ON tool_calls (run);
CREATE INDEX IF NOT EXISTS models_by_run ON model_calls (run);
";

/// Columns added since the first release, by table. Each can be null, which means not known, so an
/// older Cortex goes on writing its rows beside the newer ones and [`DB_VERSION`] stays.
const ADDED: &[(&str, &[&str])] = &[
    ("feedback", &["reason TEXT"]),
    (
        "runs",
        &[
            "parent TEXT",
            "millis INTEGER",
            "model_ms INTEGER",
            "tool_ms INTEGER",
            "wait_ms INTEGER",
            "retry_ms INTEGER",
            "estimate REAL",
            "tokens INTEGER",
        ],
    ),
    (
        "model_calls",
        &[
            "wait_before_ms INTEGER",
            "first_ms INTEGER",
            "cache_read INTEGER",
            "cache_write INTEGER",
            "counted INTEGER",
            "estimate REAL",
            "outcome TEXT",
        ],
    ),
    (
        "tool_calls",
        &[
            "run_ms INTEGER",
            "wait_ms INTEGER",
            "outcome TEXT",
            "kind TEXT",
            "bytes INTEGER",
            "place TEXT",
            "nested INTEGER",
        ],
    ),
];

/// Adds what is missing of [`ADDED`], all of it or nothing.
fn add_columns(conn: &Connection) -> rusqlite::Result<()> {
    let missing = || -> rusqlite::Result<String> {
        let mut out = String::new();
        for (table, columns) in ADDED {
            for column in *columns {
                let name = column.split(' ').next();
                let found = "SELECT EXISTS (SELECT 1 FROM pragma_table_info(?1) WHERE name = ?2)";
                if !conn.query_row(found, params![table, name], |r| r.get(0))? {
                    out += &format!("ALTER TABLE {table} ADD COLUMN {column};");
                }
            }
        }
        Ok(out)
    };
    if missing()?.is_empty() {
        return Ok(());
    }
    // Another Cortex may be adding them too: look again once it is this one's turn.
    let tx = rusqlite::Transaction::new_unchecked(conn, rusqlite::TransactionBehavior::Immediate)?;
    tx.execute_batch(&missing()?)?;
    tx.commit()
}

fn chat_dir(config_dir: &Path) -> PathBuf {
    config_dir.join("chat")
}

/// What one model call used, as the provider reported it.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Spent {
    pub input_tokens: u64,
    pub output_tokens: u64,
    /// US dollars, when the model is priced.
    pub cost: f64,
}

/// A data folder's database and its connection, kept for the life of the process.
type Open = (PathBuf, &'static Mutex<Connection>);

fn opened() -> std::sync::MutexGuard<'static, Vec<Open>> {
    // Process-wide: one connection per database file, however many turns record into it at once,
    // so SQLite never sees two writers from this process.
    static OPEN: OnceLock<Mutex<Vec<Open>>> = OnceLock::new();
    OPEN.get_or_init(|| Mutex::new(Vec::new()))
        .lock()
        .unwrap_or_else(|p| p.into_inner())
}

/// Closes a data folder's database, for a folder that is going away (a trial's copy): its file
/// is released, and a later use opens it afresh.
pub fn forget(config_dir: &Path) {
    let path = chat_dir(config_dir).join("traces.db");
    let mut open = opened();
    if let Some(i) = open.iter().position(|(p, _)| *p == path) {
        let (_, conn) = open.remove(i);
        if let Ok(memory) = Connection::open_in_memory() {
            // Dropping the old connection closes the file.
            *conn.lock().unwrap_or_else(|p| p.into_inner()) = memory;
        }
    }
}

/// One connection per data folder, opened on first use.
fn connection(config_dir: &Path) -> Option<&'static Mutex<Connection>> {
    let path = chat_dir(config_dir).join("traces.db");
    let mut open = opened();
    if let Some((_, conn)) = open.iter().find(|(p, _)| *p == path) {
        return Some(conn);
    }
    std::fs::create_dir_all(path.parent()?).ok()?;
    let conn = Connection::open(&path)
        .map_err(|e| log::warn!("could not open the trace database: {e}"))
        .ok()?;
    // The start waits for this, and somebody else may hold the file.
    let _ = conn.busy_timeout(std::time::Duration::from_millis(250));
    // A newer file is left alone: this session's statistics are kept in memory instead, and the
    // warning is logged once. While somebody else holds the file, each call tries to open it again.
    let known = known_version(&conn)
        .inspect_err(|e| log::warn!("could not read or mark the trace database's version: {e}"));
    let conn = match known {
        Ok(true) => conn,
        Err(e) if e.sqlite_error_code() == Some(rusqlite::ErrorCode::DatabaseBusy) => return None,
        _ => Connection::open_in_memory().ok()?,
    };
    // A turn never waits for the disk: a power cut can lose the last rows, never damage the file.
    conn.execute_batch(&format!(
        "PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA secure_delete=ON; {SCHEMA}"
    ))
    .and_then(|()| add_columns(&conn))
    .map_err(|e| log::warn!("could not prepare the trace database: {e}"))
    .ok()?;
    let _ = conn.busy_timeout(std::time::Duration::from_secs(5));
    let conn: &'static Mutex<Connection> = Box::leak(Box::new(Mutex::new(conn)));
    open.push((path, conn));
    Some(conn)
}

/// The database's format version, SQLite's `user_version` (`docs/data-formats.md`).
pub const DB_VERSION: i64 = 1;

/// Marks a new database with [`DB_VERSION`]; false for a newer one, which an older app must not
/// write to.
fn known_version(conn: &Connection) -> rusqlite::Result<bool> {
    let found: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if found > DB_VERSION {
        log::warn!("the trace database is at version {found}, newer than {DB_VERSION}; not used");
        return Ok(false);
    }
    // Version 0 is every database from before v1 and a new one: the tables are the same.
    if found != DB_VERSION {
        conn.execute_batch(&format!("PRAGMA user_version = {DB_VERSION}"))?;
    }
    Ok(true)
}

/// Runs `f` on the database; failures are logged and swallowed, since statistics must never stop
/// a turn.
fn with<T>(config_dir: &Path, f: impl FnOnce(&Connection) -> rusqlite::Result<T>) -> Option<T> {
    let conn = connection(config_dir)?;
    let conn = conn.lock().unwrap_or_else(|p| p.into_inner());
    f(&conn).map_err(|e| log::warn!("trace database: {e}")).ok()
}

fn now() -> i64 {
    Utc::now().timestamp_millis()
}

mod attribution;
mod performance;
pub use performance::performance;
mod queries;
mod recording;
mod registry;
mod signals;
mod stats;
pub use attribution::*;
pub use queries::*;
pub use recording::*;
pub use registry::*;
pub use signals::*;
pub use stats::*;

#[cfg(test)]
mod tests {
    use super::*;

    fn artifact(d: &Path, kind: &str, id: &str) -> Option<Artifact> {
        super::artifact(d, kind, id, |_, _| None)
    }

    #[allow(clippy::too_many_arguments)]
    fn model_call(
        d: &Path,
        run: &str,
        step: usize,
        model: &str,
        millis: u64,
        spent: Option<Spent>,
        error: Option<&'static str>,
    ) {
        let call = ModelCall {
            step,
            model: model.into(),
            millis,
            spent: spent.unwrap_or_default(),
            error,
            ..ModelCall::default()
        };
        super::model_call(d, run, &call);
    }

    fn artifacts(d: &Path, kind: Option<&str>) -> Vec<Artifact> {
        super::artifacts(d, kind, |_, _| None)
    }

    #[test]
    fn the_database_carries_its_version_and_a_newer_one_is_not_used() {
        let dir = tempfile::tempdir().unwrap();
        start_run(dir.path(), "r1", "chat-1", None, "mock/m");
        let path = chat_dir(dir.path()).join("traces.db");
        let version = |p: &Path| -> i64 {
            Connection::open(p)
                .unwrap()
                .query_row("PRAGMA user_version", [], |r| r.get(0))
                .unwrap()
        };
        assert_eq!(version(&path), DB_VERSION);

        let newer = tempfile::tempdir().unwrap();
        let newer_path = chat_dir(newer.path()).join("traces.db");
        std::fs::create_dir_all(newer_path.parent().unwrap()).unwrap();
        Connection::open(&newer_path)
            .unwrap()
            .execute_batch("PRAGMA user_version = 99; CREATE TABLE future (x);")
            .unwrap();
        start_run(newer.path(), "r1", "chat-1", None, "mock/m");
        let c = Connection::open(&newer_path).unwrap();
        let runs: i64 = c
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE name = 'runs'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(runs, 0, "nothing written to a newer database");
        assert_eq!(version(&newer_path), 99);
    }

    /// The tables as the last version without [`ADDED`] made them, with the rows it wrote.
    const BEFORE: &str = "
        CREATE TABLE runs (id TEXT PRIMARY KEY, conversation TEXT NOT NULL, agent TEXT, model TEXT NOT NULL, started_at INTEGER NOT NULL, ended_at INTEGER, outcome TEXT, steps INTEGER NOT NULL DEFAULT 0, input_tokens INTEGER NOT NULL DEFAULT 0, output_tokens INTEGER NOT NULL DEFAULT 0, cost REAL NOT NULL DEFAULT 0);
        CREATE TABLE model_calls (run TEXT NOT NULL, step INTEGER NOT NULL, model TEXT NOT NULL, at INTEGER NOT NULL, millis INTEGER NOT NULL, input_tokens INTEGER NOT NULL, output_tokens INTEGER NOT NULL, cost REAL NOT NULL, error TEXT);
        CREATE TABLE tool_calls (run TEXT NOT NULL, tool TEXT NOT NULL, at INTEGER NOT NULL, millis INTEGER NOT NULL, ok INTEGER NOT NULL);
        CREATE TABLE feedback (conversation TEXT NOT NULL, message INTEGER NOT NULL, rating INTEGER NOT NULL, model TEXT, agent TEXT, at INTEGER NOT NULL, PRIMARY KEY (conversation, message));
        PRAGMA user_version = 1;";

    fn older_writes(c: &Connection, run: &str) {
        c.execute("INSERT OR REPLACE INTO runs (id, conversation, agent, model, started_at) VALUES (?1, 'chat-1', NULL, 'm', ?2)", params![run, now()]).unwrap();
        c.execute("INSERT INTO model_calls (run, step, model, at, millis, input_tokens, output_tokens, cost, error) VALUES (?1, 0, 'm', ?2, 900, 100, 20, 0.5, NULL)", params![run, now()]).unwrap();
        c.execute("UPDATE runs SET steps = 1, input_tokens = 100, output_tokens = 20, cost = 0.5 WHERE id = ?1", params![run]).unwrap();
        c.execute("INSERT INTO tool_calls (run, tool, at, millis, ok) VALUES (?1, 'web_search', ?2, 300, 1)", params![run, now()]).unwrap();
    }

    #[test]
    fn a_file_that_an_older_cortex_also_writes_keeps_every_row() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        let path = chat_dir(d).join("traces.db");
        std::fs::create_dir_all(chat_dir(d)).unwrap();
        let older = Connection::open(&path).unwrap();
        older.execute_batch(BEFORE).unwrap();
        older_writes(&older, "before");

        start_run(d, "new", "chat-1", None, "m");
        tool_call(d, "new", "web_search", 500, true);
        older_writes(&older, "after");
        forget(d);

        let u = usage(d, Utc::now() - chrono::Duration::days(1));
        assert_eq!((u.runs, u.cost), (3, 1.0));
        assert_eq!((u.tools[0].calls, u.models[0].calls), (3, 2));
        // What the older one does not know is not known, never zero.
        let unknown = "SELECT COUNT(*) FROM tool_calls WHERE run <> 'new' AND run_ms IS NULL AND wait_ms IS NULL AND outcome IS NULL";
        assert_eq!(with(d, |c| c.query_row(unknown, [], |r| r.get(0))), Some(2));
        // Written out, so that a column cannot leave the code and this test together.
        for (table, columns) in [
            ("feedback", "reason"),
            (
                "runs",
                "parent, millis, model_ms, tool_ms, wait_ms, retry_ms, estimate, tokens",
            ),
            (
                "model_calls",
                "wait_before_ms, first_ms, cache_read, cache_write, counted, estimate, outcome",
            ),
            (
                "tool_calls",
                "run_ms, wait_ms, outcome, kind, bytes, place, nested",
            ),
        ] {
            let sql = format!("SELECT {columns} FROM {table}");
            let read = with(d, |c| c.prepare(&sql).map(|s| s.column_count()));
            assert_eq!(read, Some(columns.split(',').count()), "{table}");
        }
        assert_eq!(
            with(d, |c| c.query_row("PRAGMA user_version", [], |r| r.get(0))),
            Some(DB_VERSION)
        );
    }

    #[test]
    fn a_busy_file_gets_its_columns_later_and_keeps_nobody_waiting() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        std::fs::create_dir_all(chat_dir(d)).unwrap();
        let holder = Connection::open(chat_dir(d).join("traces.db")).unwrap();
        holder.execute_batch("PRAGMA journal_mode=WAL;").unwrap();
        holder.execute_batch(BEFORE).unwrap();
        holder.execute_batch("BEGIN IMMEDIATE").unwrap();
        let before = std::time::Instant::now();
        assert!(!start_run(d, "r1", "chat-1", None, "m"));
        assert!(before.elapsed().as_secs() < 3);
        holder.execute_batch("COMMIT").unwrap();
        assert!(start_run(d, "r1", "chat-1", None, "m"));
        let parent = with(d, |c| {
            c.query_row("SELECT parent FROM runs", [], |r| {
                r.get::<_, Option<String>>(0)
            })
        });
        assert_eq!(parent, Some(None));
    }

    #[test]
    fn a_call_is_recorded_whole_or_not_at_all() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        start_run(d, "r1", "chat-1", None, "m");
        with(d, |c| c.execute_batch("DROP TABLE run_artifacts"));
        tool_call(d, "r1", "web_search", 10, true);
        let rows = |table: &str| {
            let sql = format!("SELECT COUNT(*) FROM {table}");
            with(d, |c| c.query_row(&sql, [], |r| r.get::<_, i64>(0)))
        };
        assert_eq!((rows("tool_calls"), rows("artifacts")), (Some(0), Some(0)));
        // One that waits for the disk would hold the turn.
        let waits = with(d, |c| c.query_row("PRAGMA synchronous", [], |r| r.get(0)));
        assert_eq!(waits, Some(1));
    }

    /// A call as the clock will record it. Stopped and refused ones have `ok`, for an older Cortex.
    fn timed(d: &Path, tool: &str, ran: Option<i64>, outcome: Option<&str>, kind: Option<&str>) {
        let ok = outcome != Some("failed");
        with(d, |c| {
            c.execute(
                "INSERT INTO tool_calls (run, tool, at, millis, ok, run_ms, outcome, kind) VALUES ('r1', ?1, ?2, 5000, ?3, ?4, ?5, ?6)",
                params![tool, now(), ok, ran, outcome, kind],
            )
        })
        .unwrap();
    }

    #[test]
    fn a_tool_s_numbers_are_of_the_calls_that_ran_to_their_end() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        let since = Utc::now() - chrono::Duration::days(1);
        let stat = || tool_stat(d, "t", since, Utc::now() + chrono::Duration::seconds(1));
        for i in (1..20).rev() {
            timed(d, "t", Some(i * 10), Some("ok"), None);
        }
        let s = stat();
        assert_eq!((s.median_ms, s.slowest_ms), (Some(100), Some(190)));
        assert_eq!(s.p95_ms, None, "19 calls say nothing of the 95th");
        timed(d, "t", Some(200), Some("failed"), Some("unreachable"));
        // None of these may move a time: two that did not end, and one of an older Cortex.
        timed(d, "t", Some(9999), Some("stopped"), None);
        timed(d, "t", Some(9999), Some("not_run"), None);
        timed(d, "t", None, None, None);
        timed(d, "other", Some(1), Some("ok"), None);
        let s = stat();
        assert_eq!((s.calls, s.failures, s.stopped, s.not_run), (21, 1, 1, 1));
        assert_eq!(s.median_ms, Some(100));
        assert_eq!((s.p95_ms, s.slowest_ms), (Some(190), Some(200)));
        assert_eq!(usage(d, since).tools[0], s, "one definition everywhere");
    }

    #[test]
    fn a_tool_that_is_always_refused_is_seen_and_has_not_failed() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        for _ in 0..3 {
            timed(d, "refused", None, Some("not_run"), Some("refused"));
        }
        timed(d, "broken", Some(5), Some("failed"), Some("unreachable"));
        timed(d, "broken", Some(5), Some("failed"), None);
        model_call(d, "r1", 0, "m", 5, None, Some("busy"));
        let since = Utc::now() - chrono::Duration::days(1);
        let tools = usage(d, since).tools;
        let refused = &tools[0];
        assert_eq!(
            (refused.calls, refused.failures, refused.not_run),
            (0, 0, 3)
        );
        assert_eq!((refused.avg_ms, refused.median_ms), (None, None));
        let report = failure_report(d, 7);
        assert!(!report.contains("refused"), "{report}");
        let kinds = failure_kinds(d, since);
        let has = |of: &str, kind: &str| kinds.contains(&(of.into(), kind.into(), 1));
        assert!(has("broken", "unreachable") && has("broken", "unknown") && has("m", "busy"));
        assert_eq!(kinds.len(), 3);
        assert!(report.contains("unreachable") && report.contains("busy"));
    }

    #[test]
    fn an_empty_period_has_no_numbers_and_a_long_list_says_how_many_more() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        let since = Utc::now() - chrono::Duration::days(1);
        let none = tool_stat(d, "t", since, Utc::now());
        assert_eq!((none.calls, none.avg_ms, none.p95_ms), (0, None, None));
        let report = || serde_json::from_str::<serde_json::Value>(&usage_report(d, 7)).unwrap();
        assert_eq!(report()["moreTools"], 0);
        for i in 0..60 {
            timed(d, &format!("tool_{i:02}"), Some(5), Some("ok"), None);
        }
        timed(d, "tool_59", Some(5), Some("ok"), None);
        let report = report();
        let tools = report["usage"]["tools"].as_array().unwrap();
        assert_eq!((tools.len(), &report["moreTools"]), (20, &40.into()));
        assert_eq!(tools[0]["tool"], "tool_59");
        assert!(report.to_string().len() < 6_000);
    }

    #[test]
    fn any_run_can_be_opened_however_old() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        for i in 0..250 {
            start_run(d, &format!("run-{i:03}"), "chat-1", None, "m");
        }
        start_run(d, "run-0001", "chat-1", None, "m");
        with(d, |c| c.execute("UPDATE runs SET started_at = rowid", []));
        let opened = |id: &str| run_detail(d, id).map(|r| r.run.id);
        assert_eq!(opened("run-002").as_deref(), Some("run-002"));
        assert_eq!(opened("run-24").as_deref(), Some("run-249"), "the newest");
        assert_eq!(
            opened("run-000").as_deref(),
            Some("run-000"),
            "its own id first"
        );
        assert_eq!(
            (opened("nope"), opened(""), opened("%")),
            (None, None, None)
        );
    }

    #[test]
    fn a_run_is_traced_and_summed_without_its_content() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        start_run(d, "r1", "chat-1", Some("agent-a"), "mock/m");
        let spent = Spent {
            input_tokens: 100,
            output_tokens: 20,
            cost: 0.0,
        };
        model_call(d, "r1", 0, "mock/m", 900, Some(spent), None);
        tool_call(d, "r1", "web_search", 300, true);
        tool_call(d, "r1", "web_search", 500, false);
        tool_call(d, "r1", "read_chat", 10, true);
        model_call(d, "r1", 1, "mock/m", 400, None, Some("provider"));
        end_run(d, "r1", "error", None);

        let u = usage(d, Utc::now() - chrono::Duration::days(1));
        assert_eq!((u.runs, u.failed_runs), (1, 1));
        assert_eq!(u.tools[0].tool, "web_search");
        assert_eq!((u.tools[0].calls, u.tools[0].failures), (2, 1));
        assert_eq!(u.tools[0].avg_ms, Some(400));
        assert_eq!(u.models[0].input_tokens, 100);
        assert_eq!(u.models[0].failures, 1);
        assert!(failure_report(d, 7).contains("web_search"));
        assert!(!failure_report(d, 7).contains("read_chat"));
        assert_eq!(
            agent_cost(d, "agent-a", Utc::now() - chrono::Duration::days(1)),
            Some(0.0)
        );
        assert_eq!(
            agent_cost(d, "agent-b", Utc::now() - chrono::Duration::days(1)),
            None
        );
        // A tool call counts as a use of the tool.
        assert_eq!(artifact(d, "tool", "web_search").unwrap().used, 2);
    }

    /// What recording costs a turn, in the folder `CORTEX_PERF_DIR`: a folder in memory hides the
    /// wait for the disk. Prints one JSON line.
    #[test]
    #[ignore = "a measurement: run it with --release and CORTEX_PERF_DIR (docs/performance.md)"]
    fn perf_a_thousand_tool_calls() {
        let root = std::env::var_os("CORTEX_PERF_DIR").expect("a folder on a real disk");
        let dir = tempfile::tempdir_in(root).unwrap();
        start_run(dir.path(), "r1", "chat-1", None, "mock/m");
        let timed = |work: &dyn Fn()| {
            let started = std::time::Instant::now();
            work();
            started.elapsed().as_secs_f64() * 1000.0
        };
        let (mut ms, mut steps): (Vec<f64>, Vec<f64>) = (0..1000)
            .map(|i| {
                let tool = format!("tool_{}", i % 20);
                let call = timed(&|| tool_call(dir.path(), "r1", &tool, 10, true));
                (call, timed(&|| step_tools(dir.path(), "r1", 10, 5)))
            })
            .unzip();
        ms.sort_by(f64::total_cmp);
        steps.sort_by(f64::total_cmp);
        let rows = with(dir.path(), |c| {
            c.query_row("SELECT COUNT(*) FROM tool_calls", [], |r| r.get(0))
        });
        assert_eq!(rows, Some(1000));
        println!(
            "{}",
            serde_json::json!({ "calls": 1000, "p50": ms[499], "p95": ms[949], "max": ms[999], "sum": ms.iter().sum::<f64>(), "step_p50": steps[499], "step_p95": steps[949], "step_max": steps[999] })
        );
    }

    #[test]
    fn ratings_are_kept_per_answer_and_counted_per_model() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        feedback(d, "c", 1, 1, Some("m/a"), None);
        feedback(d, "c", 1, -1, Some("m/a"), None);
        feedback(d, "c", 3, 1, Some("m/a"), None);
        feedback(d, "c", 5, 1, Some("m/b"), None);
        feedback(d, "c", 5, 0, Some("m/b"), None);
        let since = Utc::now() - chrono::Duration::days(1);
        assert_eq!(ratings(d, since), vec![("m/a".to_string(), 1, 1)]);
        // Expert validation: the reason goes with the rating.
        feedback_reason(d, "c", 1, " It cited the wrong year. ");
        feedback_reason(d, "c", 9, "no rating, so not kept");
        assert_eq!(
            rating_reasons(d, since),
            vec![(
                "c".to_string(),
                1,
                -1,
                "It cited the wrong year.".to_string()
            )]
        );
    }

    #[test]
    fn cleared_reasons_are_gone_from_the_files_and_the_ratings_stay() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        let since = Utc::now() - chrono::Duration::days(1);
        let holds = |text: &str| {
            ["", "-wal"].iter().any(|end| {
                let file = std::fs::read(chat_dir(d).join(format!("traces.db{end}")));
                file.is_ok_and(|b| b.windows(text.len()).any(|w| w == text.as_bytes()))
            })
        };
        // An earlier version left the words of a rating that was withdrawn, in pages of their own.
        let withdrawn = "withdrawn words ".repeat(1000);
        with(d, |c| c.execute_batch("PRAGMA secure_delete=OFF"));
        for (chat, message, reason) in [
            ("a", 1, withdrawn.as_str()),
            ("a", 3, "words of a"),
            ("b", 1, "words of b"),
        ] {
            feedback(d, chat, message, -1, Some("m"), None);
            feedback_reason(d, chat, message, reason);
        }
        feedback(d, "a", 1, 0, Some("m"), None);
        with(d, |c| c.query_row("PRAGMA wal_checkpoint", [], |_| Ok(())));
        assert!(holds("withdrawn words") && holds("words of a"));
        // This version opens it.
        forget(d);

        // Somebody reads the database: the start goes on, and the next one clears it.
        let path = chat_dir(d).join("traces.db");
        let reader = Connection::open(&path).unwrap();
        reader
            .execute_batch("BEGIN; SELECT * FROM feedback;")
            .unwrap();
        let writer = Connection::open(&path).unwrap();
        writer.execute_batch("BEGIN IMMEDIATE").unwrap();
        let before = std::time::Instant::now();
        clear_reasons(d, None);
        assert!(before.elapsed().as_secs() < 3);
        assert_eq!(rating_reasons(d, since).len(), 2);
        drop(writer);
        clear_reasons(d, Some("a"));
        assert_eq!(rating_reasons(d, since).len(), 1);
        assert!(holds("words of a"), "the reader still holds the log");
        drop(reader);

        clear_reasons(d, Some("a"));
        assert!(!holds("words of a") && !holds("withdrawn words"));
        assert!(holds("words of b"));
        clear_reasons(d, None);
        assert!(!holds("words of b"));
        assert_eq!(ratings(d, since), vec![("m".to_string(), 0, 2)]);
        // A rating withdrawn from now on takes its words with it.
        feedback(d, "c", 1, -1, Some("m"), None);
        feedback_reason(d, "c", 1, "words of c");
        with(d, |c| c.query_row("PRAGMA wal_checkpoint", [], |_| Ok(())));
        assert!(holds("words of c"));
        feedback(d, "c", 1, 0, Some("m"), None);
        clear_reasons(d, None);
        assert!(!holds("words of c"));

        // A damaged one stops nothing.
        let damaged = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(chat_dir(damaged.path())).unwrap();
        let file = chat_dir(damaged.path()).join("traces.db");
        std::fs::write(
            &file,
            "not a database, and longer than its header".repeat(9),
        )
        .unwrap();
        clear_reasons(damaged.path(), None);
        assert!(file.exists());
    }

    #[test]
    fn a_database_that_somebody_holds_does_not_keep_the_start_waiting() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        feedback(d, "a", 1, -1, Some("m"), None);
        let waits = with(d, |c| c.query_row("PRAGMA busy_timeout", [], |r| r.get(0)));
        assert_eq!(waits, Some(5000), "a turn waits longer than the start");
        forget(d);
        let holder = Connection::open(chat_dir(d).join("traces.db")).unwrap();
        holder
            .execute_batch("PRAGMA locking_mode=EXCLUSIVE; BEGIN EXCLUSIVE;")
            .unwrap();
        let before = std::time::Instant::now();
        clear_reasons(d, None);
        assert!(before.elapsed().as_secs() < 3);
        // Once it is free, the same session goes on writing to the file.
        drop(holder);
        feedback(d, "b", 1, -1, Some("m"), None);
        let file = Connection::open(chat_dir(d).join("traces.db")).unwrap();
        let rows = file.query_row("SELECT count(*) FROM feedback", [], |r| r.get::<_, i64>(0));
        assert_eq!(rows, Ok(2));
    }

    #[test]
    fn runs_can_be_queried_and_opened_with_what_they_used() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        start_run(d, "run-a", "chat-1", None, "m");
        tool_call(d, "run-a", "web_search", 10, false);
        attribute(d, "run-a", "skill", "summarize", false);
        attribute(d, "run-a", "skill", "summarize", true);
        attribute(d, "run-a", "skill", "translate", false);
        end_run(d, "run-a", "done", None);
        start_run(d, "run-b", "chat-2", None, "m");
        tool_call(d, "run-b", "read_chat", 10, true);
        end_run(d, "run-b", "error", None);
        let failing = runs(
            d,
            &RunFilter {
                failed_tools: true,
                limit: 10,
                ..RunFilter::default()
            },
        );
        assert_eq!(failing.len(), 1);
        assert_eq!(failing[0].id, "run-a");
        let errors = runs(
            d,
            &RunFilter {
                outcome: Some("error".into()),
                limit: 10,
                ..RunFilter::default()
            },
        );
        assert_eq!(errors[0].id, "run-b");
        let detail = run_detail(d, "run-a").unwrap();
        let call = &detail.tool_calls[0];
        assert_eq!(
            (call.tool.as_str(), call.millis, call.ok),
            ("web_search", 10, false)
        );
        assert_eq!(detail.tool_calls.len(), 1);
        assert_eq!(
            detail.artifacts,
            vec![
                ("skill".to_string(), "summarize".to_string(), true),
                ("skill".to_string(), "translate".to_string(), false),
                // A tool called in the run is attributed to it as used.
                ("tool".to_string(), "web_search".to_string(), true)
            ]
        );
    }

    #[test]
    fn what_a_run_had_is_recorded_at_once_as_item_by_item() {
        let (one, many) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        for d in [one.path(), many.path()] {
            start_run(d, "run-a", "chat-1", None, "m");
        }
        in_front(
            one.path(),
            "run-a",
            &[
                ("skill", "summarize", true),
                ("tool", "web_search", false),
                ("memory", "m1", true),
            ],
        );
        let m = many.path();
        loaded(m, "skill", &["summarize".into()]);
        attribute(m, "run-a", "skill", "summarize", false);
        attribute(m, "run-a", "tool", "web_search", false);
        loaded(m, "memory", &["m1".into()]);
        attribute(m, "run-a", "memory", "m1", false);
        let seen = |d: &Path| {
            let counts: Vec<(String, String, i64)> = artifacts(d, None)
                .into_iter()
                .map(|a| (a.kind, a.id, a.loaded))
                .collect();
            (counts, run_detail(d, "run-a").unwrap().artifacts)
        };
        assert_eq!(seen(one.path()), seen(m));
        // A use recorded before stays a use.
        attribute(one.path(), "run-a", "tool", "web_search", true);
        in_front(one.path(), "run-a", &[("tool", "web_search", false)]);
        assert!(run_detail(one.path(), "run-a")
            .unwrap()
            .artifacts
            .contains(&("tool".to_string(), "web_search".to_string(), true)));
    }

    #[test]
    fn implicit_signals_are_counted_and_unknown_kinds_ignored() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        signal(d, "c", Some(3), "regenerated");
        signal(d, "c", Some(3), "regenerated");
        signal(d, "c", None, "exported");
        signal(d, "c", None, "deleted_everything");
        signal(d, "c", Some(4), "opened_source");
        let counts = signal_counts(d, Utc::now() - chrono::Duration::days(1));
        assert_eq!(
            counts,
            vec![
                ("exported".into(), 1),
                ("opened_source".into(), 1),
                ("regenerated".into(), 2)
            ]
        );
        assert!(usage_report(d, 1).contains("regenerated"));
        // A tool that worked and returned nothing is a technical signal.
        for empty in ["", " [] ", "{}", "null", "\"\""] {
            assert!(empty_result(empty), "{empty:?}");
        }
        assert!(!empty_result("[1]") && !empty_result("0"));
    }

    #[test]
    fn legacy_version_columns_are_neither_read_nor_updated() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        with(d, |c| {
            c.execute_batch(
                "ALTER TABLE artifacts ADD COLUMN version INTEGER NOT NULL DEFAULT 42;
             ALTER TABLE artifacts ADD COLUMN hash TEXT DEFAULT 'stale';",
            )
        })
        .unwrap();
        register(d, "script_tool", "counter", None, "candidate");
        register(d, "script_tool", "counter", None, "active");
        let a = artifact(d, "script_tool", "counter").unwrap();
        assert_eq!((a.version, a.version_id, a.hash), (0, None, None));
        assert_eq!(artifacts(d, None)[0].hash, None);
        let stored: (i64, String) = with(d, |c| {
            c.query_row("SELECT version, hash FROM artifacts", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
        })
        .unwrap();
        assert_eq!(stored, (42, "stale".into()));
    }

    #[test]
    fn artifacts_keep_status_and_use_without_inventing_versions() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        register(d, "skill", "summarize", Some("chat-9"), "candidate");
        register(d, "skill", "summarize", None, "candidate");
        assert_eq!(artifact(d, "skill", "summarize").unwrap().version, 0);
        register(d, "skill", "summarize", None, "active");
        let a = artifact(d, "skill", "summarize").unwrap();
        assert_eq!((a.version, a.status.as_str()), (0, "active"));
        assert_eq!((a.version_id, a.hash), (None, None));
        assert_eq!(a.provenance.as_deref(), Some("chat-9"));
        loaded(d, "skill", &["summarize".into()]);
        used(d, "skill", "summarize");
        let a = artifact(d, "skill", "summarize").unwrap();
        assert_eq!((a.loaded, a.used), (1, 1));
        assert!(a.last_used.is_some());
        set_critical(d, "skill", "summarize", true);
        set_status(d, "skill", "summarize", "deprecated");
        let a = artifact(d, "skill", "summarize").unwrap();
        assert!(a.critical);
        assert_eq!(a.status, "deprecated");
        assert_eq!(artifacts(d, Some("skill")).len(), 1);
        // Made active again (a new approval) starts the idle clock afresh.
        register(d, "script_tool", "late", Some("chat-1"), "candidate");
        assert_eq!(artifact(d, "script_tool", "late").unwrap().last_used, None);
        register(d, "script_tool", "late", None, "active");
        assert!(artifact(d, "script_tool", "late")
            .unwrap()
            .last_used
            .is_some());
    }

    #[test]
    fn a_stored_artifact_has_one_row_without_a_hash() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        let id = "019b2a3c-0000-7000-8000-000000000001";
        track(d, "document", id);
        track(d, "document", id);
        let rows = artifacts(d, Some("document"));
        assert_eq!(rows.len(), 1);
        let a = &rows[0];
        assert_eq!((a.id.as_str(), a.status.as_str()), (id, "active"));
        assert_eq!((a.version, a.hash.as_deref()), (1, None));
        assert!(a.provenance.is_none());
    }

    #[test]
    fn a_deleted_artifact_loses_its_row() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        track(d, "document", "a");
        track(d, "document", "b");
        untrack(d, "document", "a");
        let ids: Vec<String> = artifacts(d, Some("document"))
            .into_iter()
            .map(|a| a.id)
            .collect();
        assert_eq!(ids, ["b"]);
    }
}
