//! The log as files the person keeps: JSON Lines with the chain's head first, each entry as it
//! is stored so anyone can check the hashes, and CSV for a spreadsheet.

use std::path::Path;

use chrono::{DateTime, Utc};
use serde::Serialize;

use super::{chain, Entry};

/// The first line of a JSON Lines export.
#[derive(Serialize)]
struct Header {
    format: &'static str,
    exported: DateTime<Utc>,
    chain: Option<chain::Head>,
    verified: chain::Verified,
    /// How each line's hash is made, for someone checking it without Cortex.
    rule: &'static str,
}

/// The log since `since` (everything kept when `None`) as JSON Lines: a header with the chain's
/// head and whether it verifies, then each stored line as written.
pub(crate) fn to_jsonl(config_dir: &Path, since: Option<DateTime<Utc>>) -> String {
    let (chain, verified, segments, _) = chain::snapshot(config_dir);
    let header = Header {
        format: "cortex-activity-log/1",
        exported: Utc::now(),
        chain,
        verified,
        rule: "hash = sha256 of the entry's JSON text exactly as written; entry.prev = the hash of the entry before it",
    };
    let mut out =
        serde_json::to_string(&serde_json::json!({ "chain": header })).unwrap_or_default();
    out.push('\n');
    for line in segments.iter().flat_map(|text| text.lines()) {
        let keep = since.is_none_or(|since| {
            serde_json::from_str::<serde_json::Value>(line)
                .ok()
                .and_then(|v| serde_json::from_value::<Entry>(v["entry"].clone()).ok())
                .is_some_and(|e| e.at >= since)
        });
        if keep {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

fn csv_cell(s: &str) -> String {
    // A leading = + - @ would run as a formula in a spreadsheet.
    let s = if s.starts_with(['=', '+', '-', '@']) {
        format!("'{s}")
    } else {
        s.to_string()
    };
    if s.contains([',', '"', '\n']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s
    }
}

/// Serde's name of a closed value (`approved_always`).
fn name<T: Serialize>(value: &T) -> String {
    serde_json::to_value(value)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default()
}

pub(crate) fn to_csv(entries: &[Entry]) -> String {
    let mut out = String::from(
        "seq,time,kind,conversation,agent,tool,arguments,outcome,decider,model,provider,bytes,artifacts,detail,milliseconds,channel,by\n",
    );
    for e in entries {
        let row = [
            e.seq.to_string(),
            e.at.to_rfc3339(),
            name(&e.kind),
            e.conversation.clone(),
            e.agent.clone().unwrap_or_default(),
            e.tool.clone(),
            e.arguments.clone(),
            name(&e.outcome),
            e.decider.as_ref().map(name).unwrap_or_default(),
            e.model
                .as_ref()
                .map(|m| m.model.clone())
                .unwrap_or_default(),
            e.model
                .as_ref()
                .map(|m| m.provider.clone())
                .unwrap_or_default(),
            e.bytes.map(|b| b.to_string()).unwrap_or_default(),
            e.artifacts
                .iter()
                .map(|a| a.id.as_str())
                .collect::<Vec<_>>()
                .join(" "),
            e.detail.clone(),
            e.millis.to_string(),
            e.channel.as_ref().map(name).unwrap_or_default(),
            e.by.clone().unwrap_or_default(),
        ];
        out.push_str(
            &row.iter()
                .map(|c| csv_cell(c))
                .collect::<Vec<_>>()
                .join(","),
        );
        out.push('\n');
    }
    out
}
