//! Local report. Group by request start so opening a request explains the same period.
use super::*;
use serde_json::{json, Value};
use std::collections::BTreeMap;

#[cfg(test)]
mod tests;

#[derive(Default)]
struct Model {
    replies: usize,
    tokens: Option<i64>,
    counted: usize,
    cost: Option<f64>,
    unknown: usize,
    first: Vec<i64>,
}

fn median(times: &mut [i64]) -> Option<i64> {
    times.sort_unstable();
    times.get(times.len().saturating_sub(1) / 2).copied()
}

// Only names, never a path, address or an arbitrary error from an older writer.
fn name(s: &str) -> &str {
    let id = s.split_once('/').map_or(s, |(_, id)| id);
    if !s.starts_with('/')
        && !id.is_empty()
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_./".contains(&b))
        && !id.contains('/')
        && !s.contains("..")
    {
        s
    } else {
        ""
    }
}

/// A separate reader leaves the writer free during a long report.
pub fn performance(dir: &Path, from: i64, title: impl Fn(&str) -> Value) -> Option<Value> {
    let path = chat_dir(dir).join("traces.db");
    if !path.try_exists().ok()? {
        return Some(json!({"requests":[]}));
    }
    let mut db =
        Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).ok()?;
    let tx = db.transaction().ok()?;
    report(&tx, from, title).ok()
}

fn report(c: &Connection, from: i64, title: impl Fn(&str) -> Value) -> rusqlite::Result<Value> {
    let mut models = BTreeMap::<String, Model>::new();
    let mut failures = BTreeMap::new();
    let mut used = BTreeMap::<String, (usize, usize, Vec<i64>)>::new();
    let mut requests = Vec::new();
    let mut parts = [0; 5];
    let mut measured = 0;
    let mut unknown = 0;
    let mut cost = None;
    let mut since = None;
    let mut legacy = false;
    let mut runs = c.prepare("SELECT id, conversation, started_at, millis, parent, model_ms, tool_ms, wait_ms, retry_ms, model, tokens, CASE WHEN estimate IS NOT NULL THEN cost END, outcome FROM runs WHERE started_at >= ? ORDER BY started_at DESC")?;
    let mut calls = c.prepare("SELECT at, model, millis, first_ms, wait_before_ms, error, outcome, 1,
            CASE WHEN counted = 1 OR (outcome IS NULL AND input_tokens+output_tokens>0) THEN input_tokens+output_tokens END,
            CASE WHEN cost>0 OR (estimate=0 AND counted=1 AND input_tokens+output_tokens>0) THEN cost END
            FROM model_calls WHERE run=?1 UNION ALL
            SELECT at, tool, run_ms, NULL, wait_ms, CASE WHEN NOT ok THEN coalesce(kind,'failed') END, outcome, 0, NULL, NULL
            FROM tool_calls WHERE run=?1 ORDER BY 1")?;
    let mut rows = runs.query([from])?;
    while let Some(r) = rows.next()? {
        let at: i64 = r.get(2)?;
        let ms: Option<i64> = r.get(3)?;
        let ended: Option<String> = r.get(12)?;
        let mut steps = Vec::new();
        let mut tools = false;
        let mut events = calls.query([r.get::<_, String>(0)?])?;
        while let Some(e) = events.next()? {
            let model: bool = e.get(7)?;
            tools |= !model;
            let id = name(e.get::<_, String>(1)?.as_str()).to_owned();
            let elapsed = e.get::<_, Option<i64>>(2)?;
            let first: Option<i64> = e.get(3)?;
            let outcome: Option<String> = e.get(6)?;
            let error: Option<String> = e.get(5)?;
            let kind = match error.as_deref() {
                Some(
                    k @ ("busy" | "timeout" | "unreachable" | "broke_off" | "invalid"
                    | "unavailable"),
                ) => k,
                Some(_) => "failed",
                None => "",
            };
            if !kind.is_empty() {
                *failures
                    .entry((model, id.clone(), kind.to_owned()))
                    .or_insert(0) += 1;
            }
            if !model && !matches!(outcome.as_deref(), Some("stopped" | "not_run")) {
                let t = used.entry(id.clone()).or_default();
                t.0 += 1;
                t.1 += usize::from(error.is_some());
                t.2.extend(elapsed);
            }
            if model && error.is_none() && outcome.as_deref() != Some("stopped") {
                let m = models.entry(id.clone()).or_default();
                m.replies += 1;
                if let Some(n) = e.get::<_, Option<i64>>(8)? {
                    m.counted += 1;
                    *m.tokens.get_or_insert(0) += n;
                }
                if let Some(n) = e.get::<_, Option<f64>>(9)? {
                    *cost.get_or_insert(0.0) += n;
                    *m.cost.get_or_insert(0.0) += n;
                } else {
                    m.unknown += 1;
                    unknown += 1;
                }
                m.first.extend(first);
            }
            steps.push(json!({"at":e.get::<_,i64>(0)?,"model":model,"name":id,"ms":elapsed,"first":first,"wait":e.get::<_,Option<i64>>(4)?,"failure":kind,
                "status":outcome.filter(|s|matches!(s.as_str(),"not_run"|"stopped"))}));
        }
        let external = matches!(
            r.get::<_, String>(9)?.split('/').next(),
            Some("agentcli" | "acp")
        );
        if external {
            if let Some(n) = r.get::<_, Option<f64>>(11)? {
                *cost.get_or_insert(0.0) += n;
            } else if ended.as_deref() == Some("done") {
                unknown += 1;
            }
        }
        if r.get::<_, Option<String>>(4)?.is_some() {
            continue;
        }
        if ms.is_none() && ended.is_some() {
            legacy = true;
        }
        if !legacy && ms.is_some() {
            since = Some(at);
        }
        let clocks = (
            r.get::<_, Option<i64>>(5)?,
            r.get::<_, Option<i64>>(6)?,
            r.get::<_, Option<i64>>(7)?,
            r.get::<_, Option<i64>>(8)?,
        );
        if let (Some(mut left), (Some(model), tool, wait, Some(retry))) = (ms, clocks) {
            if !external && (!tools || tool.is_some()) && tool.is_some() == wait.is_some() {
                measured += 1;
                for (i, n) in [
                    (2, wait.unwrap_or_default()),
                    (3, retry),
                    (0, model),
                    (1, tool.unwrap_or_default()),
                ] {
                    let take = n.min(left);
                    parts[i] += take;
                    left -= take;
                }
                parts[4] += left;
            }
        }
        requests.push(json!({"at":at,"ms":ms,"chat":title(&r.get::<_,String>(1)?),"steps":steps,"failed":ended.as_deref()==Some("error"),"external":external,"tokens":r.get::<_,Option<i64>>(10)?,"cost":external.then(||r.get::<_,Option<f64>>(11)).transpose()?}));
    }
    let mut tools: Vec<_> = used.into_iter().collect();
    tools.sort_by_key(|(_, (n, _, _))| std::cmp::Reverse(*n));
    let tools: Vec<_> = tools
        .into_iter()
        .map(|(id, (calls, failed, mut times))| {
            let middle = median(&mut times);
            (
                id,
                calls,
                middle,
                times.last().copied(),
                failed,
                times.len(),
            )
        })
        .collect();
    let models: Vec<_> = models.into_iter().map(|(id,mut m)| json!({"name":id,"replies":m.replies,"tokens":m.tokens,"counted":m.counted,"cost":m.cost,"unknown":m.unknown,"timed":m.first.len(),"first":median(&mut m.first)})).collect();
    let failures: Vec<_> = failures
        .into_iter()
        .map(|((model, id, kind), n)| json!([model, id, kind, n]))
        .collect();
    Ok(
        json!({"requests":requests,"parts":parts,"total":parts.iter().sum::<i64>(),"measured":measured,"cost":cost,"unknown":unknown,"tools":tools,"models":models,"failures":failures,"legacy":legacy,"since":since}),
    )
}
