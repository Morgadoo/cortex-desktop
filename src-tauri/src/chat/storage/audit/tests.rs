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
                    detail: "withheld (confidential content) sha256:discard transcript".into(),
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

/// A key is held by the whole test process. One held for another test's profile, however briefly,
/// used to make the writes of every unsealed profile fail, and `record` only logs that.
#[test]
fn a_key_held_for_another_profile_drops_no_entry() {
    if !isolated("a_key_held_for_another_profile_drops_no_entry") {
        return;
    }
    let (profile, other) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let root = profile.path();
    record(root, entry("before", Outcome::Ok));
    crate::chat::at_rest::hold(other.path(), crate::chat::at_rest::new_key());
    record(root, entry("meanwhile", Outcome::Ok));
    let tools: Vec<_> = entries(root, None).into_iter().map(|e| e.tool).collect();
    assert_eq!(tools, ["before", "meanwhile"]);
    assert!(verify(root).ok);
}

#[test]
fn a_writer_recovers_an_interrupted_head_promotion() {
    if !isolated("a_writer_recovers_an_interrupted_head_promotion") {
        return;
    }
    let profile = tempfile::tempdir().unwrap();
    let root = profile.path();
    crate::chat::at_rest::hold(root, crate::chat::at_rest::new_key());
    let head = dir(root).join("head.json");
    let pending = dir(root).join("pending-head.json");
    receipt(root, entry("first", Outcome::Ok)).unwrap();
    let previous = std::fs::read(&head).unwrap();
    receipt(root, entry("second", Outcome::Ok)).unwrap();
    // Exactly the state after the segment replacement and before head promotion.
    std::fs::rename(&head, &pending).unwrap();
    std::fs::write(&head, previous).unwrap();
    assert!(!verify(root).ok);
    receipt(root, entry("third", Outcome::Ok)).unwrap();
    assert!(!pending.exists());
    assert!(verify(root).ok);
    let all = entries(root, None);
    assert_eq!(
        all.iter()
            .map(|e| (e.seq, e.tool.as_str()))
            .collect::<Vec<_>>(),
        [(0, "first"), (1, "second"), (2, "third")]
    );
}

#[test]
fn window_and_cli_append_to_the_same_profile() {
    const NAME: &str = "window_and_cli_append_to_the_same_profile";
    if !isolated(NAME) {
        return;
    }
    let append = |root: &Path, client: &str| {
        crate::chat::at_rest::hold(root, [7; 32]);
        for i in 0..24 {
            receipt(root, entry(&format!("{client}-{i}"), Outcome::Approved)).unwrap();
        }
    };
    if let Some(root) = std::env::var_os("CORTEX_AUDIT_TEST_CHILD_DIR") {
        append(Path::new(&root), "cli");
        return;
    }
    let profile = tempfile::tempdir().unwrap();
    let root = profile.path();
    let mut child = std::process::Command::new(std::env::current_exe().unwrap())
        .arg(NAME)
        .env("CORTEX_AUDIT_TEST_CHILD_DIR", root)
        .spawn()
        .unwrap();
    append(root, "window");
    assert!(child.wait().unwrap().success());
    let all = entries(root, None);
    assert!(verify(root).ok);
    assert_eq!(all.len(), 48);
    for client in ["window", "cli"] {
        for i in 0..24 {
            let name = format!("{client}-{i}");
            assert_eq!(all.iter().filter(|e| e.tool == name).count(), 1);
        }
    }
}

#[test]
fn a_prune_that_cannot_read_an_old_file_keeps_the_new_entry() {
    let profile = tempfile::tempdir().unwrap();
    let root = profile.path();
    chain::append(root, at(50, "expired")).unwrap();
    chain::append(root, at(1, "kept")).unwrap();
    set_retention(root, Retention::Days30).unwrap();
    let expired = segment_files(root).remove(0);
    std::fs::write(&expired, [crate::chat::at_rest::MAGIC, b"damaged"].concat()).unwrap();
    record(root, at(0, "after"));
    assert!(entries(root, None).iter().any(|e| e.tool == "after"));
}

#[test]
fn an_old_file_that_will_not_go_costs_no_entry() {
    let profile = tempfile::tempdir().unwrap();
    let root = profile.path();
    chain::append(root, at(50, "expired")).unwrap();
    chain::append(root, at(1, "kept")).unwrap();
    set_retention(root, Retention::Days30).unwrap();
    let expired = segment_files(root).remove(0);
    chain::prune_for_test(root).unwrap();
    // A directory cannot be unlinked as a file, even when running as root.
    std::fs::create_dir(&expired).unwrap();
    record(root, at(0, "after"));
    record(root, at(0, "and after"));
    let tools: Vec<_> = entries(root, None).into_iter().map(|e| e.tool).collect();
    assert!(
        tools.ends_with(&["after".into(), "and after".into()]),
        "{tools:?}"
    );
    assert!(verify(root).ok);
}

#[test]
fn a_log_too_damaged_to_continue_can_still_be_cleared() {
    let profile = tempfile::tempdir().unwrap();
    let root = profile.path();
    five(root);
    let segment = segment_files(root).pop().unwrap();
    tamper(&segment, |lines| {
        lines.pop();
    });
    assert!(clear(root).is_err());
    start_over(root).unwrap();
    record(root, entry("after", Outcome::Ok));
    let all = entries(root, None);
    assert_eq!(
        all.iter().map(|e| e.kind).collect::<Vec<_>>(),
        [Kind::Cleared, Kind::Tool]
    );
    assert!(verify(root).ok);
}

/// Takes the last line off the segment, so that no write can follow it; returns what was there.
fn break_tail(root: &Path) -> Vec<u8> {
    let segment = segment_files(root).pop().unwrap();
    let saved = std::fs::read(&segment).unwrap();
    tamper(&segment, |lines| {
        lines.pop();
    });
    saved
}

#[test]
fn what_could_not_be_written_is_said_by_one_entry_once_it_can() {
    let profile = tempfile::tempdir().unwrap();
    let root = profile.path();
    five(root);
    let saved = break_tail(root);
    for tool in ["one", "two", "three"] {
        record(root, entry(tool, Outcome::Ok));
    }
    let waiting = gap(root).unwrap();
    assert_eq!(waiting.missed, Some(3));
    // Kept in a file, so that a restart does not lose the number.
    assert!(root.join(".activity-gap.json").is_file());
    std::fs::write(segment_files(root).pop().unwrap(), saved).unwrap();
    record(root, entry("again", Outcome::Ok));
    assert!(gap(root).is_none());
    let all = entries(root, None);
    let [.., said, last] = all.as_slice() else {
        panic!("{all:?}");
    };
    assert_eq!((said.kind, said.outcome), (Kind::Gap, Outcome::Missed));
    assert_eq!(said.missed, Some(3));
    assert_eq!(
        (said.since, said.until),
        (waiting.since, Some(waiting.until))
    );
    assert_eq!(last.tool, "again");
    assert!(verify(root).ok);
    let shown = lines(
        &all,
        &Chats {
            titles: Default::default(),
        },
    );
    assert!(shown
        .iter()
        .any(|line| line.missed == Some(3) && line.since == waiting.since));
}

#[test]
fn a_gap_whose_number_could_not_be_kept_is_some_since_the_last_entry() {
    let profile = tempfile::tempdir().unwrap();
    let root = profile.path();
    five(root);
    // What a full disk leaves: the file, with nothing in it.
    std::fs::write(root.join(".activity-gap.json"), "").unwrap();
    assert_eq!(gap(root).unwrap().missed, None);
    let last = entries(root, None).pop().unwrap().at;
    mend(root);
    let said = entries(root, None).pop().unwrap();
    assert_eq!(
        (said.kind, said.missed, said.since),
        (Kind::Gap, None, Some(last))
    );
    assert!(gap(root).is_none());
}

#[test]
fn with_no_key_nothing_is_written_and_the_gap_is_said_when_one_appears() {
    if !isolated("with_no_key_nothing_is_written_and_the_gap_is_said_when_one_appears") {
        return;
    }
    let profile = tempfile::tempdir().unwrap();
    let root = profile.path();
    crate::chat::at_rest::unlock(root.to_path_buf(), None);
    record(root, entry("unseen", Outcome::Ok));
    mend(root);
    assert_eq!(
        gap(root).map(|g| (g.reason, g.missed)),
        Some((Reason::NoKey, Some(1)))
    );
    assert!(segment_files(root).is_empty());
    crate::chat::at_rest::hold(root, crate::chat::at_rest::new_key());
    mend(root);
    let all = entries(root, None);
    assert_eq!(all.len(), 1);
    assert_eq!((all[0].kind, all[0].missed), (Kind::Gap, Some(1)));
    assert!(gap(root).is_none() && verify(root).ok);
}

#[test]
fn a_part_that_cannot_be_read_is_named_by_the_times_around_it() {
    let profile = tempfile::tempdir().unwrap();
    let root = profile.path();
    for days in [3, 2, 1] {
        record(root, at(days, "old"));
    }
    assert!(holes_of(root).is_empty());
    let times: Vec<_> = entries(root, None).iter().map(|e| e.at).collect();
    let segments = segment_files(root);
    tamper(&segments[1], |lines| lines[0] = "not a line".into());
    assert_eq!(
        holes_of(root),
        [Hole {
            from: Some(times[0]),
            to: Some(times[2])
        }]
    );
    std::fs::remove_file(&segments[2]).unwrap();
    assert_eq!(
        holes_of(root),
        [Hole {
            from: Some(times[0]),
            to: None
        }]
    );
}

fn chain_segment_entries() -> usize {
    2_000
}

/// Move the last committed head back to its staged position, leaving its segment in place.
fn interrupt_promotion(root: &Path, previous: &[u8]) {
    let head = dir(root).join("head.json");
    std::fs::rename(&head, dir(root).join("pending-head.json")).unwrap();
    std::fs::write(head, previous).unwrap();
}

#[test]
fn interrupted_clear_retries_segments_and_monthly_logs_even_under_forever() {
    for before_promotion in [true, false] {
        let profile = tempfile::tempdir().unwrap();
        let root = profile.path();
        set_retention(root, Retention::Forever).unwrap();
        chain::append(root, at(1, "old")).unwrap();
        chain::append(root, at(0, "recent")).unwrap();
        let old = segment_files(root);
        let saved = old
            .iter()
            .map(|p| std::fs::read(p).unwrap())
            .collect::<Vec<_>>();
        let previous = std::fs::read(dir(root).join("head.json")).unwrap();
        clear(root).unwrap();
        // Simulate either a stopped promotion or a partial cleanup after commit.
        for (path, bytes) in old.iter().zip(saved).skip(usize::from(!before_promotion)) {
            std::fs::write(path, bytes).unwrap();
        }
        let legacy = dir(root).join("2024-01.jsonl");
        std::fs::write(&legacy, "legacy").unwrap();
        if before_promotion {
            interrupt_promotion(root, &previous);
        }
        chain::append(root, at(0, "after")).unwrap();
        assert!(old.iter().all(|p| !p.exists()) && !legacy.exists());
        let all = entries(root, None);
        assert_eq!(all.len(), 2);
        assert_eq!((all[0].seq, all[0].kind), (2, Kind::Cleared));
        assert_eq!((all[1].seq, all[1].tool.as_str()), (3, "after"));
        assert!(verify(root).ok);
    }
}

#[test]
fn failed_cleanup_is_retried_before_the_next_write() {
    let profile = tempfile::tempdir().unwrap();
    let root = profile.path();
    set_retention(root, Retention::Forever).unwrap();
    five(root);
    // A directory cannot be unlinked as a file, even when running as root.
    let blocked = dir(root).join("2024-02.jsonl");
    std::fs::create_dir(&blocked).unwrap();
    assert!(clear(root).is_err());
    assert!(chain::append(root, at(0, "blocked")).is_err());
    assert_eq!(entries(root, None)[0].kind, Kind::Cleared);
    std::fs::remove_dir(&blocked).unwrap();
    std::fs::write(&blocked, "legacy").unwrap();
    chain::append(root, at(0, "after")).unwrap();
    assert!(!blocked.exists());
    assert_eq!(verify(root).entries, 2);
}

#[test]
fn interrupted_prune_resumes_today_and_keeps_legacy_files() {
    for before_promotion in [true, false] {
        let profile = tempfile::tempdir().unwrap();
        let root = profile.path();
        chain::append(root, at(50, "expired")).unwrap();
        chain::append(root, at(1, "kept")).unwrap();
        set_retention(root, Retention::Days30).unwrap();
        let previous = std::fs::read(dir(root).join("head.json")).unwrap();
        let expired = segment_files(root).remove(0);
        let saved = std::fs::read(&expired).unwrap();
        let legacy = dir(root).join("2024-03.jsonl");
        std::fs::write(&legacy, "legacy").unwrap();
        // Commit just the retention entry, before the triggering append.
        chain::prune_for_test(root).unwrap();
        std::fs::write(&expired, saved).unwrap();
        if before_promotion {
            interrupt_promotion(root, &previous);
        }
        chain::append(root, at(0, "after")).unwrap();
        assert!(!expired.exists() && legacy.exists());
        let all = entries(root, None);
        assert_eq!(all.len(), 3);
        assert_eq!(all[0].tool, "kept");
        assert_eq!(all[1].kind, Kind::Retention);
        assert_eq!(all[2].seq, 3);
        assert!(verify(root).ok);
    }
}

#[test]
fn stale_pending_head_cannot_roll_back_a_later_segment() {
    let profile = tempfile::tempdir().unwrap();
    let root = profile.path();
    chain::append(root, at(1, "first")).unwrap();
    let stale = std::fs::read(dir(root).join("head.json")).unwrap();
    chain::append(root, at(0, "second")).unwrap();
    let pending = dir(root).join("pending-head.json");
    std::fs::write(&pending, stale).unwrap();
    chain::append(root, at(0, "third")).unwrap();
    assert!(!pending.exists());
    let all = entries(root, None);
    assert_eq!(
        all.iter()
            .map(|e| (e.seq, e.tool.as_str()))
            .collect::<Vec<_>>(),
        [(0, "first"), (1, "second"), (2, "third")]
    );
    assert!(verify(root).ok);
}

#[test]
fn a_stopped_write_before_segment_replacement_keeps_the_old_tail() {
    for rebuilding in [false, true] {
        let profile = tempfile::tempdir().unwrap();
        let root = profile.path();
        chain::append(root, at(0, "first")).unwrap();
        let head = dir(root).join("head.json");
        let previous = std::fs::read(&head).unwrap();
        let segment = segment_files(root).pop().unwrap();
        let saved = std::fs::read(&segment).unwrap();
        if rebuilding {
            std::fs::remove_file(&head).unwrap();
            // Opening the writer for pruning stages just the Rebuilt entry.
            chain::prune_for_test(root).unwrap();
            std::fs::rename(&head, dir(root).join("pending-head.json")).unwrap();
        } else {
            chain::append(root, at(0, "unused")).unwrap();
            interrupt_promotion(root, &previous);
        }
        for extra in segment_files(root).into_iter().skip(1) {
            std::fs::remove_file(extra).unwrap();
        }
        std::fs::write(&segment, saved).unwrap();
        chain::append(root, at(0, "after")).unwrap();
        assert!(!dir(root).join("pending-head.json").exists());
        let all = entries(root, None);
        assert_eq!(all.len(), if rebuilding { 3 } else { 2 });
        assert_eq!(all[0].tool, "first");
        assert_eq!(all.last().unwrap().tool, "after");
        assert!(verify(root).ok);
    }
}

#[test]
fn a_matching_tail_cannot_skip_a_committed_sequence_or_overwrite_a_segment() {
    let profile = tempfile::tempdir().unwrap();
    let root = profile.path();
    chain::append(root, at(1, "first")).unwrap();
    let head = dir(root).join("head.json");
    let previous = std::fs::read(&head).unwrap();
    chain::append(root, at(0, "second")).unwrap();
    chain::append(root, at(0, "third")).unwrap();
    let latest = segment_files(root).pop().unwrap();
    let saved = std::fs::read(&latest).unwrap();
    interrupt_promotion(root, &previous);
    assert!(chain::append(root, at(0, "fourth")).is_err());
    let pending = dir(root).join("pending-head.json");
    assert!(pending.exists());
    std::fs::remove_file(pending).unwrap();
    assert!(chain::append(root, at(0, "fourth")).is_err());
    assert!(clear(root).is_err());
    assert_eq!(std::fs::read(head).unwrap(), previous);
    assert_eq!(std::fs::read(latest).unwrap(), saved);
}

#[test]
fn snapshots_remain_consistent_while_appending_and_clearing() {
    let profile = tempfile::tempdir().unwrap();
    let root = profile.path();
    five(root);
    let start = std::sync::Barrier::new(2);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            start.wait();
            for i in 0..48 {
                if i % 6 == 0 {
                    clear(root).unwrap();
                }
                chain::append(root, at(0, "new")).unwrap();
            }
        });
        start.wait();
        for _ in 0..48 {
            assert!(verify(root).ok);
            let (summary_rows, checked, policy) = summary(root);
            assert!(checked.ok);
            assert_eq!(checked.entries, summary_rows.len() as u64);
            assert_eq!(policy, Retention::Days90);
            let all = entries(root, None);
            assert!(!all.is_empty());
            assert!(all.windows(2).all(|pair| pair[0].seq + 1 == pair[1].seq));
            let out = to_jsonl(root, None);
            let mut lines = out.lines();
            let header: serde_json::Value = serde_json::from_str(lines.next().unwrap()).unwrap();
            let verified = &header["chain"]["verified"];
            let head = &header["chain"]["chain"];
            assert_eq!(verified["ok"], true);
            let first = head["anchor"]["seq"].as_u64().unwrap();
            let mut next = first;
            let mut last = String::new();
            for line in lines {
                let (hash, raw) = chain_split(line);
                let entry: Entry = serde_json::from_str(&raw).unwrap();
                assert_eq!(entry.seq, next);
                last = hash;
                next += 1;
            }
            assert_eq!(head["next"], next);
            assert_eq!(verified["entries"], next - first);
            assert_eq!(head["hash"], last);
            assert_eq!(verified["head"], last);
        }
    });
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
        "SALARY-TABLE_id": id,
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
fn confidential_search_keeps_both_digests_even_with_many_ids() {
    let dir = tempfile::tempdir().unwrap();
    let args =
        serde_json::json!({"query": "discard", "ids": vec![uuid::Uuid::nil().to_string(); 20]});
    let result = "discard result";
    record_confidential_tool(
        dir.path(),
        entry("search_project", Outcome::Ok),
        &args,
        result,
    );
    let all = entries(dir.path(), None);
    assert_eq!(all.len(), 1);
    assert!(all[0].arguments.contains(&sha256(args.to_string())));
    assert!(all[0].detail.contains(&sha256(result)));
    assert!(!serde_json::to_string(&all).unwrap().contains("discard"));
    assert!(verify(dir.path()).ok);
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
