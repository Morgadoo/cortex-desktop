use super::chain::Problem;
use super::*;
use chrono::Duration;

fn entry(tool: &str, outcome: Outcome) -> Entry {
    Entry {
        arguments: "x ".repeat(400),
        millis: 12,
        ..Entry::new(Kind::Tool, outcome, "c1", tool)
    }
}

fn at(days_ago: i64, tool: &str) -> Entry {
    Entry {
        at: Utc::now() - Duration::days(days_ago),
        ..entry(tool, Outcome::Ok)
    }
}

/// The segment files, in order.
fn segment_files(dir: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = std::fs::read_dir(super::dir(dir))
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.file_name().unwrap().to_string_lossy().starts_with("seg-"))
        .collect();
    out.sort();
    out
}

/// Rewrites the stored lines of `segment` through `change`.
fn tamper(segment: &Path, change: impl FnOnce(&mut Vec<String>)) {
    let text = crate::chat::at_rest::read_to_string(segment).unwrap();
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    change(&mut lines);
    let mut out = lines.join("\n");
    out.push('\n');
    crate::chat::at_rest::write(segment, out).unwrap();
}

fn five(dir: &Path) {
    for i in 0..5 {
        record(dir, entry(&format!("tool_{i}"), Outcome::Ok));
    }
}

#[test]
fn media_and_vector_tool_events_keep_only_metadata() {
    let dir = tempfile::tempdir().unwrap();
    for tool in [
        "generate_image",
        "generate_video",
        "video_evidence",
        "search_library",
        "search_project",
    ] {
        for kind in [Kind::Tool, Kind::Approval] {
            record(
                dir.path(),
                Entry {
                    arguments: "discard.wav?discard".into(),
                    detail: "discard transcript".into(),
                    ..Entry::new(kind, Outcome::Denied, "", tool)
                },
            );
        }
    }
    let all = entries(dir.path(), None);
    assert_eq!(all.len(), 10);
    assert!(!serde_json::to_string(&all).unwrap().contains("discard"));
    assert!(verify(dir.path()).ok);
}

#[test]
fn entries_are_kept_read_and_exported() {
    let dir = tempfile::tempdir().unwrap();
    record(dir.path(), entry("web_search", Outcome::Ok));
    record(
        dir.path(),
        Entry {
            detail: "=SUM(A1)".into(),
            ..Entry::new(
                Kind::Approval,
                Outcome::Denied,
                "c1",
                "filesystem__write_file",
            )
        },
    );
    let all = entries(dir.path(), None);
    assert_eq!(all.len(), 2);
    assert_eq!((all[0].seq, all[1].seq), (0, 1));
    assert!(all[0].arguments.chars().count() <= KEEP + 1);
    assert!(entries(dir.path(), Some(Utc::now() + Duration::minutes(1))).is_empty());
    let csv = to_csv(&all);
    assert!(csv.starts_with("seq,time,kind,"));
    assert!(csv.contains(",approval,") && csv.contains("'=SUM(A1)"));
    assert!(verify(dir.path()).ok);
}

#[test]
fn an_edited_entry_is_found() {
    let dir = tempfile::tempdir().unwrap();
    five(dir.path());
    let seg = &segment_files(dir.path())[0];
    tamper(seg, |lines| lines[2] = lines[2].replace("tool_2", "tool_X"));
    let v = verify(dir.path());
    assert_eq!(
        (v.ok, v.problem, v.at, v.entries),
        (false, Some(Problem::Edited), Some(2), 2)
    );

    // Rehashing the edited line does not help: the next entry no longer follows it.
    tamper(seg, |lines| {
        let (_, raw) = chain_split(&lines[2]);
        lines[2] = format!("{{\"hash\":\"{}\",\"entry\":{raw}}}", sha256(&raw));
    });
    let v = verify(dir.path());
    assert_eq!((v.problem, v.at), (Some(Problem::BrokenLink), Some(3)));
}

fn chain_split(line: &str) -> (String, String) {
    let v: serde_json::Value = serde_json::from_str(line).unwrap();
    let raw = &line[line.find("\"entry\":").unwrap() + 8..line.len() - 1];
    (v["hash"].as_str().unwrap().to_string(), raw.to_string())
}

#[test]
fn a_deleted_entry_is_found() {
    let dir = tempfile::tempdir().unwrap();
    five(dir.path());
    tamper(&segment_files(dir.path())[0], |lines| {
        lines.remove(1);
    });
    let v = verify(dir.path());
    assert_eq!(
        (v.ok, v.problem, v.at),
        (false, Some(Problem::BrokenLink), Some(2))
    );
}

#[test]
fn a_removed_tail_is_found() {
    let dir = tempfile::tempdir().unwrap();
    five(dir.path());
    tamper(&segment_files(dir.path())[0], |lines| {
        lines.pop();
    });
    let v = verify(dir.path());
    assert_eq!(
        (v.ok, v.problem, v.entries),
        (false, Some(Problem::MissingTail), 4)
    );
}

#[test]
fn a_missing_segment_and_a_missing_head_are_found() {
    let dir = tempfile::tempdir().unwrap();
    // Three days, three segments.
    for days in [3, 2, 1] {
        record(dir.path(), at(days, "old"));
    }
    let segs = segment_files(dir.path());
    assert_eq!(segs.len(), 3);
    assert!(verify(dir.path()).ok);
    std::fs::remove_file(&segs[1]).unwrap();
    let v = verify(dir.path());
    assert_eq!((v.problem, v.entries), (Some(Problem::MissingSegment), 1));

    let dir = tempfile::tempdir().unwrap();
    five(dir.path());
    std::fs::remove_file(super::dir(dir.path()).join("head.json")).unwrap();
    assert_eq!(verify(dir.path()).problem, Some(Problem::NoHead));
    // The next entry rebuilds the head, says so, and continues the chain.
    record(dir.path(), entry("after", Outcome::Ok));
    assert!(verify(dir.path()).ok);
    let all = entries(dir.path(), None);
    assert!(
        all.iter().any(|e| e.kind == Kind::Rebuilt),
        "the rebuild is recorded"
    );
}

#[test]
fn a_full_segment_rotates_and_writing_never_stops() {
    let dir = tempfile::tempdir().unwrap();
    for i in 0..chain_segment_entries() + 3 {
        record(dir.path(), entry(&format!("t{i}"), Outcome::Ok));
    }
    assert_eq!(segment_files(dir.path()).len(), 2);
    assert_eq!(entries(dir.path(), None).len(), chain_segment_entries() + 3);
    let v = verify(dir.path());
    assert!(v.ok, "{v:?}");
    assert_eq!(v.entries as usize, chain_segment_entries() + 3);
}

fn chain_segment_entries() -> usize {
    2_000
}

#[test]
fn retention_removes_old_segments_and_the_rest_verifies() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(retention(dir.path()), Retention::Days90);
    for days in [120, 100, 95, 10] {
        record(dir.path(), at(days, "old"));
    }
    record(dir.path(), entry("today", Outcome::Ok));
    let kept = entries(dir.path(), None);
    let tools: Vec<&str> = kept.iter().map(|e| e.tool.as_str()).collect();
    // The 120-, 100- and 95-day-old entries went (each pass at its own day), and that was said.
    assert!(
        !kept.iter().any(|e| e.at < Utc::now() - Duration::days(90)),
        "{tools:?}"
    );
    assert!(kept.iter().any(|e| e.kind == Kind::Retention), "{tools:?}");
    assert!(tools.contains(&"today"));
    let v = verify(dir.path());
    assert!(v.ok, "{v:?}");

    // Forever keeps everything from now on.
    set_retention(dir.path(), Retention::Forever).unwrap();
    assert_eq!(retention(dir.path()), Retention::Forever);
    record(dir.path(), at(400, "ancient"));
    record(dir.path(), entry("now", Outcome::Ok));
    assert!(entries(dir.path(), None)
        .iter()
        .any(|e| e.tool == "ancient"));
    assert!(verify(dir.path()).ok);
}

#[test]
fn clearing_leaves_one_entry_that_says_so() {
    let dir = tempfile::tempdir().unwrap();
    five(dir.path());
    clear(dir.path()).unwrap();
    let left = entries(dir.path(), None);
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].kind, Kind::Cleared);
    assert_eq!(left[0].seq, 5, "the chain goes on");
    assert!(left[0].detail.contains("5 entries"));
    let v = verify(dir.path());
    assert!(v.ok, "{v:?}");
    record(dir.path(), entry("after", Outcome::Ok));
    assert!(verify(dir.path()).ok);
}

#[test]
fn secrets_are_masked_before_they_are_kept() {
    let dir = tempfile::tempdir().unwrap();
    let key = "sk-live0123456789abcdefABCDEF";
    record(
        dir.path(),
        Entry {
            arguments: format!("{{\"token\":\"{key}\"}} {}", "y ".repeat(200)),
            detail: format!("{}password: hunter2hunter2", "z ".repeat(140)),
            ..entry("http_request", Outcome::Ok)
        },
    );
    for path in segment_files(dir.path()) {
        let text = crate::chat::at_rest::read_to_string(&path).unwrap();
        assert!(!text.contains(key) && !text.contains("hunter2"), "{text}");
    }
}

#[test]
fn withheld_keeps_ids_and_hashes_only() {
    let id = "0b9e8a4c-2f61-4d7e-9a35-6c1f0e2d8b47";
    let args = serde_json::json!({
        "id": id,
        "query": "SALARY-TABLE",
        "project_id": "p",
        "note_id": "SALARY-TABLE-4711",
        "ids": [id],
    });
    let (a, r) = withheld(&args, "The salary table is SALARY-TABLE");
    assert!(
        a.contains(&format!("\"id\":\"{id}\"")) && a.contains("\"ids\""),
        "{a}"
    );
    // Under an id's name, but not shaped like one: a model can put anything there.
    assert!(!a.contains("project_id") && !a.contains("note_id"), "{a}");
    assert!(!a.contains("SALARY") && !r.contains("SALARY"));
    assert!(a.contains("sha256:") && r.contains("sha256:"));
}

#[test]
fn json_lines_start_with_the_head_and_verify_against_it() {
    let dir = tempfile::tempdir().unwrap();
    five(dir.path());
    let out = to_jsonl(dir.path(), None);
    let mut lines = out.lines();
    let header: serde_json::Value = serde_json::from_str(lines.next().unwrap()).unwrap();
    assert_eq!(header["chain"]["verified"]["ok"], true);
    let mut prev = header["chain"]["chain"]["anchor"]["prev"]
        .as_str()
        .unwrap()
        .to_string();
    let mut n = 0;
    for line in lines {
        let (hash, raw) = chain_split(line);
        assert_eq!(sha256(&raw), hash);
        let e: serde_json::Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(e["prev"], prev.as_str());
        prev = hash;
        n += 1;
    }
    assert_eq!(n, 5);
    assert_eq!(header["chain"]["chain"]["hash"], prev.as_str());
}

#[test]
fn machine_actions_and_agent_runs_are_recorded() {
    let dir = tempfile::tempdir().unwrap();
    let start = serde_json::json!({ "action": "start_machine" });
    machine(dir.path(), "c1", "Researcher", &start, None);
    let typed =
        serde_json::json!({ "action": "type", "text": "token sk-live0123456789abcdefABCDEF" });
    machine(dir.path(), "c1", "Researcher", &typed, Some("no screen"));
    agent_run(
        dir.path(),
        "task-1",
        "Daily digest",
        Some("Researcher"),
        "c2",
        cortex_artifacts::RunTrigger::Manual,
        Outcome::Done,
        Some("run-7".into()),
    );
    let all = entries(dir.path(), None);
    assert_eq!(
        (all[0].kind, all[0].tool.as_str(), all[0].outcome),
        (Kind::Machine, "start_machine", Outcome::Ok)
    );
    assert_eq!(
        (all[1].outcome, all[1].detail.as_str()),
        (Outcome::Error, "no screen")
    );
    assert!(
        !all[1].arguments.contains("sk-live"),
        "{}",
        all[1].arguments
    );
    assert_eq!(all[1].agent.as_deref(), Some("Researcher"));
    assert_eq!(
        (all[2].detail.as_str(), all[2].report.as_deref()),
        ("manual", Some("run-7"))
    );
    assert!(verify(dir.path()).ok);
}
