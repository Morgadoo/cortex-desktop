//! What the model reads of a tool's result (change `harness-uplift-1`).
//!
//! The shell and file tools answer with a JSON report, which is what the window draws from.
//! The model got that same JSON: a file's text as one string with `\n`, `\t` and `\"` in place
//! of its lines, tabs and quotes, and a command's output the same way, after an echo of the
//! command it had just written. A developer reads code in an editor and output in a terminal,
//! and so do the harnesses that score best with a small model. [`plain`] is that view: the
//! text as it is, with the few facts of the report (exit code, path, line count) on a line of
//! their own. The report is kept as it was for the window; only the request to the model
//! carries the view, so it is the same on every step.

use serde_json::{Map, Value};

/// The plain view of a tool result that is one of the reports this module knows: a command's
/// (`exit_code` and `stdout`), a file read (`path` and `content`), an edit (`snippet`), a write
/// (`bytes_written`) or a search (`results`). `None` for anything else, which goes as it is.
pub fn plain(text: &str) -> Option<String> {
    if !text.trim_start().starts_with('{') {
        return None;
    }
    let Value::Object(report) = serde_json::from_str::<Value>(text).ok()? else {
        return None;
    };
    if report.contains_key("exit_code") && report.get("stdout").is_some_and(Value::is_string) {
        return Some(command(&report));
    }
    if report.contains_key("path") && report.contains_key("content") {
        return read(&report);
    }
    if report.contains_key("snippet") && report.contains_key("replacements") {
        return Some(edit(&report));
    }
    if report.contains_key("bytes_written") && report.contains_key("path") {
        return Some(write(&report));
    }
    if report.get("results").is_some_and(Value::is_array) && report.contains_key("count") {
        return Some(search(&report));
    }
    None
}

fn text_of<'a>(report: &'a Map<String, Value>, key: &str) -> &'a str {
    report.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn is_true(report: &Map<String, Value>, key: &str) -> bool {
    report.get(key).and_then(Value::as_bool).unwrap_or(false)
}

/// A value on one line: a string as it is, anything else as compact JSON.
fn inline(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// The report's other fields, so nothing a tool says is lost: `key: value`, a text of several
/// lines under its key. Fields that say nothing (false, null, empty) are left out.
fn rest(report: &Map<String, Value>, shown: &[&str]) -> String {
    let mut out = String::new();
    for (key, value) in report {
        let empty = match value {
            Value::Null | Value::Bool(false) => true,
            Value::String(s) => s.is_empty(),
            Value::Array(a) => a.is_empty(),
            Value::Object(o) => o.is_empty(),
            _ => false,
        };
        if empty || shown.contains(&key.as_str()) {
            continue;
        }
        match value {
            Value::String(s) if s.contains('\n') => out.push_str(&format!("\n{key}:\n{s}")),
            other => out.push_str(&format!("\n{key}: {}", inline(other))),
        }
    }
    out
}

/// A command: its exit code, then what it printed, as a terminal shows it. The command and its
/// folder are not repeated: the model wrote them in the call just before.
fn command(report: &Map<String, Value>) -> String {
    let mut out = match report.get("exit_code").and_then(Value::as_i64) {
        Some(code) => format!("exit code {code}"),
        None => "no exit code (ended by a signal)".to_string(),
    };
    if is_true(report, "timed_out") {
        out.push_str(", timed out");
    }
    let stdout = text_of(report, "stdout").trim_end();
    let stderr = text_of(report, "stderr").trim_end();
    if stdout.is_empty() && stderr.is_empty() {
        out.push_str("\n(no output)");
    }
    if !stdout.is_empty() {
        out.push_str(&format!("\n{stdout}"));
    }
    if is_true(report, "stdout_truncated") {
        out.push_str("\n[the output above was cut: it was too long]");
    }
    if !stderr.is_empty() {
        out.push_str(&format!("\n[stderr]\n{stderr}"));
    }
    if is_true(report, "stderr_truncated") {
        out.push_str("\n[the stderr above was cut: it was too long]");
    }
    out.push_str(&rest(
        report,
        &[
            "command",
            "workdir",
            "exit_code",
            "stdout",
            "stderr",
            "stdout_truncated",
            "stderr_truncated",
            "timed_out",
        ],
    ));
    out
}

/// A file read: its path and what the report says of it, then its text. `None` when the
/// content is not text (an image, a binary file), which stays as the tool reported it.
fn read(report: &Map<String, Value>) -> Option<String> {
    let (content, inner) = match report.get("content")? {
        Value::String(s) => (s.as_str(), None),
        Value::Object(o) => (o.get("content")?.as_str()?, Some(o)),
        _ => return None,
    };
    if is_true(report, "binary") {
        return None;
    }
    let mut head = text_of(report, "path").to_string();
    let facts = rest(report, &["path", "content", "size", "binary"]);
    let inner = inner
        .map(|o| rest(o, &["content", "encoding"]))
        .unwrap_or_default();
    for fact in facts.lines().chain(inner.lines()).filter(|l| !l.is_empty()) {
        let (key, value) = fact.split_once(": ").unwrap_or((fact, ""));
        head.push_str(&format!(" ({}: {value})", key.replace('_', " ")));
    }
    Some(format!("{head}\n{content}"))
}

fn edit(report: &Map<String, Value>) -> String {
    format!(
        "Edited {} ({} replaced). The lines now, numbered:\n{}{}",
        text_of(report, "path"),
        report.get("replacements").map(inline).unwrap_or_default(),
        text_of(report, "snippet").trim_end(),
        rest(
            report,
            &["path", "replacements", "snippet", "bytes_written"]
        ),
    )
}

fn write(report: &Map<String, Value>) -> String {
    format!(
        "Wrote {} ({} bytes{}).{}",
        text_of(report, "path"),
        report.get("bytes_written").map(inline).unwrap_or_default(),
        if is_true(report, "created") {
            ", a new file"
        } else {
            ""
        },
        rest(report, &["path", "bytes_written", "created"]),
    )
}

/// A search: one match a line, as `grep -n` prints them.
fn search(report: &Map<String, Value>) -> String {
    let results = report
        .get("results")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default();
    let mut out = format!(
        "{} found{}",
        report.get("count").map(inline).unwrap_or_default(),
        rest(report, &["count", "results", "mode"]).replace('\n', "; "),
    );
    for result in results {
        let line = match result {
            Value::Object(found) => {
                let path = text_of(found, "path");
                match (found.get("line"), found.get("snippet")) {
                    (Some(line), Some(snippet)) => {
                        format!("{path}:{}: {}", inline(line), inline(snippet))
                    }
                    _ => format!("{path}{}", rest(found, &["path"]).replace('\n', "; ")),
                }
            }
            other => inline(other),
        };
        out.push_str(&format!("\n{line}"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn view(report: Value) -> String {
        plain(&serde_json::to_string_pretty(&report).unwrap()).expect("a known report")
    }

    #[test]
    fn a_command_reads_as_in_a_terminal() {
        let shown = view(json!({
            "command": "go test ./...", "workdir": "/app", "exit_code": 1,
            "stdout": "--- FAIL: TestDiff (0.00s)\n\tdiff_test.go:12: got \"a\"\nFAIL\n",
            "stderr": "", "stdout_truncated": false, "stderr_truncated": false, "timed_out": false,
        }));
        assert_eq!(
            shown,
            "exit code 1\n--- FAIL: TestDiff (0.00s)\n\tdiff_test.go:12: got \"a\"\nFAIL"
        );
        // Nothing printed, a stderr, a cut output and a hint are all said.
        assert_eq!(
            view(json!({ "exit_code": 0, "stdout": "", "stderr": "" })),
            "exit code 0\n(no output)"
        );
        let shown = view(json!({
            "exit_code": 127, "stdout": "a\n", "stderr": "sh: gcc: not found\n",
            "stdout_truncated": true, "hint": "This sandbox has no compiler.",
        }));
        assert_eq!(
            shown,
            "exit code 127\na\n[the output above was cut: it was too long]\n[stderr]\n\
             sh: gcc: not found\nhint: This sandbox has no compiler."
        );
        assert!(view(json!({ "exit_code": null, "stdout": "" })).starts_with("no exit code"));
    }

    #[test]
    fn a_file_reads_as_its_text() {
        let shown = view(json!({
            "binary": false, "path": "/app/reader.go", "size": 722, "total_lines": 31,
            "content": { "content": "     1\tpackage parsing\n     2\t\n     3\tvar x = \"a\"\n", "encoding": "utf-8" },
        }));
        assert_eq!(
            shown,
            "/app/reader.go (total lines: 31)\n     1\tpackage parsing\n     2\t\n     3\tvar x = \"a\"\n"
        );
        // A plain string content, and a binary file left as reported.
        assert_eq!(
            view(json!({ "path": "a.txt", "content": "one\ntwo" })),
            "a.txt\none\ntwo"
        );
        let binary = json!({ "binary": true, "path": "a.png", "content": "iVBOR" }).to_string();
        assert_eq!(plain(&binary), None);
    }

    #[test]
    fn edits_writes_and_searches_read_as_lines() {
        let shown = view(json!({
            "bytes_written": 51756, "path": "/app/etree.go", "replacements": 1,
            "snippet": "   227\ttype Document struct {\n   228\t\tElement\n",
        }));
        assert_eq!(
            shown,
            "Edited /app/etree.go (1 replaced). The lines now, numbered:\n   227\ttype Document struct {\n   228\t\tElement"
        );
        assert_eq!(
            view(json!({ "bytes_written": 12, "created": true, "path": "/app/diff.go" })),
            "Wrote /app/diff.go (12 bytes, a new file)."
        );
        let shown = view(json!({
            "bytes_written": 12, "created": false, "path": "a.py", "diff": "-x = 1\n+x = 2",
        }));
        assert_eq!(shown, "Wrote a.py (12 bytes).\ndiff:\n-x = 1\n+x = 2");
        let shown = view(json!({
            "count": 2, "mode": "content", "truncated": true,
            "results": [
                { "line": 6, "path": "/app/a.go", "snippet": "func Diff(a, b string) {" },
                { "path": "/app/diff_test.go" },
            ],
        }));
        assert_eq!(
            shown,
            "2 found; truncated: true\n/app/a.go:6: func Diff(a, b string) {\n/app/diff_test.go"
        );
    }

    #[test]
    fn a_request_carries_the_view_and_the_conversation_keeps_the_report() {
        use crate::context::{message_text, request_messages, request_messages_as_reported};
        use rig_core::completion::message::{CallId, Message, ToolName};
        let report =
            json!({ "exit_code": 0, "stdout": "a\tb\n", "stderr": "", "command": "cat x" });
        let stored = serde_json::to_string_pretty(&report).unwrap();
        let messages = vec![
            Message::user("go"),
            Message::assistant("Reading the file."),
            Message::tool_result(
                CallId::from_wire("c1"),
                ToolName::new("run").unwrap(),
                &stored,
            ),
        ];
        let sent = request_messages(&messages, None, 0);
        assert_eq!(format!("{:?}", sent[2]).matches("exit code 0").count(), 1);
        assert!(!format!("{:?}", sent[2]).contains("cat x"));
        // What the window draws from is untouched, and the old view can still be asked for.
        assert!(format!("{:?}", messages[2]).contains("exit_code"));
        let as_before = request_messages_as_reported(&messages, None, 0);
        assert!(format!("{:?}", as_before[2]).contains("exit_code"));
        assert_eq!(message_text(&sent[0]), "go");
    }

    #[test]
    fn anything_else_goes_as_it_is() {
        for text in [
            "Plan shown to the user (2 steps).",
            "{\"temperature\": 21, \"city\": \"Lisboa\"}",
            "[1, 2, 3]",
            "{ not json",
            // A report cut in the middle when it was stored is no longer one.
            "{\n  \"exit_code\": 0,\n  \"stdout\": \"abc",
        ] {
            assert_eq!(plain(text), None, "{text}");
        }
        // The view of a view is itself: it is not a report any more.
        let once = view(json!({ "exit_code": 0, "stdout": "{\"a\": 1}" }));
        assert_eq!(plain(&once), None);
    }
}
