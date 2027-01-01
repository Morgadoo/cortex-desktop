//! The registry's promises: what a run writes and how it is read back, by this process and by
//! another one at the same time; heartbeats, interrupted runs and clean-up; sealing; and the
//! purge at start that must leave a live run's conversation alone.

use std::path::Path;
use std::time::Duration;

use chrono::{Duration as Span, Utc};

use super::watch::{events_so_far, Watched};
use super::*;
use crate::chat::engine::ChatEvent;

fn start(dir: &Path, conversation: &str) -> Recorder {
    terminal_recorder(
        dir,
        Kind::Headless,
        "Count to three".into(),
        "openai/test-model",
        conversation,
    )
    .expect("a run is recorded")
}

fn text(t: &str) -> ChatEvent {
    ChatEvent::Text {
        conversation_id: "headless-1".into(),
        text: t.into(),
    }
}

fn kinds(events: &[serde_json::Value]) -> Vec<String> {
    events
        .iter()
        .map(|e| e["type"].as_str().unwrap_or_default().to_string())
        .collect()
}

/// A run record as another process left it.
fn planted(dir: &Path, id: &str, change: impl FnOnce(&mut LiveRun)) -> std::path::PathBuf {
    let folder = root(dir).join(id);
    std::fs::create_dir_all(&folder).unwrap();
    let now = Utc::now();
    let mut run = LiveRun {
        format_version: FORMAT_VERSION,
        id: id.into(),
        kind: Kind::Headless,
        origin: Origin::Terminal,
        tool: "cortex".into(),
        title: "t".into(),
        model: "m".into(),
        workspace: None,
        conversation_id: Some(format!("conv-{id}")),
        state: State::Running,
        step: None,
        waiting: None,
        decided_by: None,
        cost: Cost::default(),
        tokens: Tokens::default(),
        started_at: now,
        heartbeat_at: now,
        ended_at: None,
        pid: std::process::id(),
        pid_started_at: own_start(),
        transcript: Transcript::default(),
        control: false,
        interrupted: false,
        unverified: None,
    };
    change(&mut run);
    write_run(&folder, &run).unwrap();
    folder
}

/// The pid of a process that has ended.
fn dead_pid() -> u32 {
    let mut child = std::process::Command::new(if cfg!(windows) { "cmd" } else { "true" })
        .args(if cfg!(windows) {
            &["/C", "exit"][..]
        } else {
            &[][..]
        })
        .spawn()
        .unwrap();
    let pid = child.id();
    child.wait().unwrap();
    pid
}

#[test]
fn a_run_writes_its_record_and_its_events_with_text_joined() {
    tauri::async_runtime::block_on(async {
        let dir = tempfile::tempdir().unwrap();
        let rec = start(dir.path(), "headless-1");
        let run = read_run(rec.dir()).unwrap();
        assert_eq!(
            (run.state, run.origin, run.kind),
            (State::Running, Origin::Terminal, Kind::Headless)
        );
        assert_eq!(run.pid, std::process::id());
        assert_eq!(run.conversation_id.as_deref(), Some("headless-1"));
        assert!(!run.control, "a recorder alone cannot handle commands");
        assert!(!rec.dir().join("control.jsonl").exists());
        for piece in ["One, ", "two, ", "three."] {
            rec.event(&text(piece));
        }
        rec.event(&ChatEvent::ToolStart {
            conversation_id: "headless-1".into(),
            call_id: "c1".into(),
            name: "web_search".into(),
            arguments: serde_json::json!({}),
        });
        rec.finish(State::Done, None, false);
        let events = events_so_far(dir.path(), &rec.id());
        // Seen from this process, the run is its own: only another process's runs are listed.
        assert!(events.is_empty());
        let (lines, _) = read_events(&rec.dir().join(EVENTS_FILE), 0);
        let events: Vec<_> = lines.iter().map(|l| l.event.clone()).collect();
        assert_eq!(kinds(&events), ["started", "text", "toolStart", "done"]);
        assert_eq!(
            events[1]["text"], "One, two, three.",
            "pieces joined into one line"
        );
        assert!(lines.iter().zip(1..).all(|(l, n)| l.seq == n && l.v == 1));
        let run = read_run(rec.dir()).unwrap();
        assert_eq!(run.state, State::Done);
        assert!(run.ended_at.is_some());
        assert_eq!(
            run.step.map(|s| (s.n, s.label)),
            Some((1, "web_search".into()))
        );
    });
}

#[test]
fn the_window_records_the_exact_attempt_that_hit_a_limit() {
    use super::writers::close_window_run;
    use crate::chat::{engine::Finish, store::TurnLimit};
    let limited = Finish::Limited(TurnLimit::Cost);
    let reason = crate::chat::code::Unverified::Announcement;
    assert_eq!(close_window_run(None, limited), None);
    tauri::async_runtime::block_on(async {
        let dir = tempfile::tempdir().unwrap();
        let mut ids = HashSet::new();
        for (finish, state) in [
            (limited, State::Stopped),
            (Finish::Verified, State::Done),
            (Finish::Unverified(reason), State::Stopped),
            (Finish::Cancelled, State::Stopped),
            (Finish::Stopped, State::Failed),
        ] {
            let rec = Recorder::start(
                dir.path(),
                Start {
                    kind: Kind::Chat,
                    origin: Origin::App,
                    title: String::new(),
                    model: "mock".into(),
                    conversation: Some("shared".into()),
                    workspace: None,
                    events: false,
                    titled_by_events: false,
                },
            )
            .unwrap();
            let conversation_id = "shared".into();
            let event = if finish == Finish::Stopped {
                ChatEvent::Error {
                    conversation_id,
                    message: "error".into(),
                    failed: Vec::new(),
                }
            } else {
                ChatEvent::Done {
                    conversation_id,
                    cancelled: finish == Finish::Cancelled,
                }
            };
            rec.event(&event);
            let folder = rec.dir().to_owned();
            let id = close_window_run(Some(rec), finish).unwrap();
            let saved = read_run(&folder).unwrap();
            assert_eq!(saved.id, id);
            assert!(ids.insert(id));
            assert_eq!(saved.state, state);
            assert_eq!(
                saved.unverified,
                (finish == Finish::Unverified(reason)).then_some(reason)
            );
            assert!(saved.ended_at.is_some());
        }
    });
}

#[test]
fn a_run_keeps_the_reason_after_restart() {
    tauri::async_runtime::block_on(async {
        let dir = tempfile::tempdir().unwrap();
        let rec = start(dir.path(), "chat");
        let reason = crate::chat::code::Unverified::Announcement;
        rec.unverified(reason, false);
        let run = read_run(rec.dir()).unwrap();
        assert_eq!(run.unverified, Some(reason));
        assert_eq!(run.state, State::Stopped);
    });
}

#[test]
fn a_headless_run_keeps_only_a_short_summary() {
    tauri::async_runtime::block_on(async {
        let dir = tempfile::tempdir().unwrap();
        let long = "x".repeat(200);
        let rec = terminal_recorder(dir.path(), Kind::Headless, long, "m", "h").unwrap();
        rec.event(&text("secret answer"));
        rec.finish(State::Failed, Some("the model failed"), true);
        let run = read_run(rec.dir()).unwrap();
        assert_eq!(run.title.chars().count(), 60);
        assert_eq!(run.state, State::Failed);
        assert!(
            !rec.dir().join(EVENTS_FILE).exists(),
            "the events are dropped"
        );
        assert!(run.transcript.events.is_none());
    });
}

#[test]
fn turning_recording_off() {
    let args = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert!(recording_wanted(&args(&["cortex", "-p", "hi"])));
    assert!(!recording_wanted(&args(&[
        "cortex",
        "-p",
        "hi",
        "--no-record"
    ])));
}

#[test]
fn an_incomplete_last_line_waits_for_the_next_read() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(EVENTS_FILE);
    let line = |n: u64| {
        format!(
            r#"{{"v":1,"seq":{n},"at":"2026-12-18T10:00:00Z","event":{{"type":"text","conversationId":"c","text":"{n}"}}}}"#
        )
    };
    let half = line(2);
    std::fs::write(&path, format!("{}\n{}", line(1), &half[..20])).unwrap();
    let (got, offset) = read_events(&path, 0);
    assert_eq!(got.len(), 1);
    std::fs::write(&path, format!("{}\n{}\n{{\"v\":9}}\n", line(1), half)).unwrap();
    let (got, end) = read_events(&path, offset);
    assert_eq!(
        got.iter().map(|l| l.seq).collect::<Vec<_>>(),
        [2],
        "another version is skipped"
    );
    assert_eq!(read_events(&path, end).0.len(), 0);
}

#[test]
fn heartbeats_decide_whether_a_run_lives() {
    let dir = tempfile::tempdir().unwrap();
    let now = Utc::now();
    let fresh = read_run(&planted(dir.path(), "a", |_| {})).unwrap();
    assert_eq!(health(&fresh, now), Health::Alive);
    let silent = read_run(&planted(dir.path(), "b", |r| {
        r.heartbeat_at = now - Span::seconds(90)
    }))
    .unwrap();
    assert_eq!(health(&silent, now), Health::Interrupted);
    let ended = read_run(&planted(dir.path(), "c", |r| r.state = State::Done)).unwrap();
    assert_eq!(health(&ended, now), Health::Ended);
}

#[cfg(unix)]
#[test]
fn a_gone_process_or_a_reused_pid_interrupts_the_run() {
    let dir = tempfile::tempdir().unwrap();
    let now = Utc::now();
    let dead = dead_pid();
    let gone = read_run(&planted(dir.path(), "d", |r| {
        r.pid = dead;
        r.pid_started_at = None;
    }))
    .unwrap();
    assert_eq!(health(&gone, now), Health::Interrupted);
    if cfg!(target_os = "linux") {
        // A living process whose start time is not the run's: the number was reused.
        let mut other = std::process::Command::new("sleep")
            .arg("5")
            .spawn()
            .unwrap();
        let reused = read_run(&planted(dir.path(), "e", |r| {
            r.pid = other.id();
            r.pid_started_at = Some(now - Span::days(3));
        }))
        .unwrap();
        assert_eq!(health(&reused, now), Health::Interrupted);
        let same = read_run(&planted(dir.path(), "f", |r| {
            r.pid = other.id();
            r.pid_started_at = super::process_start(other.id());
        }))
        .unwrap();
        assert_eq!(health(&same, now), Health::Alive);
        let _ = other.kill();
        let _ = other.wait();
    }
}

#[test]
fn clean_up_marks_interrupted_runs_and_drops_day_old_ones() {
    let dir = tempfile::tempdir().unwrap();
    let now = Utc::now();
    let old = planted(dir.path(), "old", |r| {
        r.state = State::Done;
        r.ended_at = Some(now - Span::hours(25));
    });
    let recent = planted(dir.path(), "recent", |r| {
        r.state = State::Done;
        r.ended_at = Some(now - Span::hours(2));
    });
    let live = planted(dir.path(), "live", |_| {});
    let crashed = planted(dir.path(), "crashed", |r| {
        r.heartbeat_at = now - Span::minutes(5)
    });
    assert_eq!(clean(dir.path(), now), 1);
    assert!(!old.exists() && recent.exists() && live.exists());
    let crashed = read_run(&crashed).unwrap();
    assert!(crashed.interrupted && crashed.state == State::Failed && crashed.ended_at.is_some());
}

#[test]
fn clean_up_deletes_nothing_while_the_key_is_missing() {
    use crate::chat::at_rest;
    if !crate::chat::audit::isolated("clean_up_deletes_nothing_while_the_key_is_missing") {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let now = Utc::now();
    let key = at_rest::new_key();
    at_rest::enable_with(dir.path(), key).unwrap();
    let old = planted(dir.path(), "old", |r| {
        r.state = State::Done;
        r.ended_at = Some(now - Span::hours(25));
    });
    // Two days on, its record cannot be read without the key.
    let later = now + Span::hours(48);
    at_rest::unlock(dir.path().to_path_buf(), None);
    assert!(read_run(&old).is_none());
    assert_eq!(clean(dir.path(), later), 0);
    assert!(old.join("run.json").exists());
    at_rest::unlock(dir.path().to_path_buf(), Some(key));
    assert_eq!(clean(dir.path(), later), 1);
    assert!(!old.exists());
}

#[test]
fn the_app_starting_keeps_a_live_runs_temporary_conversation() {
    let dir = tempfile::tempdir().unwrap();
    let temporary = |id: &str| {
        let mut c = crate::chat::store::Conversation::new(id.into(), None, None);
        c.temporary = true;
        crate::chat::store::save_conversation(dir.path(), &c).unwrap();
    };
    for id in ["conv-live", "conv-crashed", "conv-left"] {
        temporary(id);
    }
    planted(dir.path(), "live", |_| {});
    let dead = dead_pid();
    planted(dir.path(), "crashed", |r| {
        r.pid = dead;
        r.heartbeat_at = Utc::now() - Span::minutes(5);
    });
    purge_temporary(dir.path());
    let exists = |id: &str| crate::chat::store::load_conversation(dir.path(), id).is_ok();
    assert!(exists("conv-live"), "a running -p keeps its conversation");
    assert!(!exists("conv-crashed") && !exists("conv-left"));
}

#[test]
fn events_are_sealed_line_by_line_and_read_back() {
    if !crate::chat::audit::isolated("events_are_sealed_line_by_line_and_read_back") {
        return;
    }
    tauri::async_runtime::block_on(async {
        let dir = tempfile::tempdir().unwrap();
        let root_dir = dir.path().to_path_buf();
        crate::chat::at_rest::enable_with(&root_dir, [11u8; 32]).unwrap();
        let rec = start(&root_dir, "headless-1");
        let control = rec.dir().join(control::FILE);
        control::append(
            &control,
            control::Command::Steer {
                text: "private direction".into(),
            },
        )
        .unwrap();
        assert!(!std::fs::read_to_string(&control)
            .unwrap()
            .contains("private direction"));
        rec.event(&text("a secret plan"));
        rec.finish(State::Done, None, false);
        let raw = std::fs::read_to_string(rec.dir().join(EVENTS_FILE)).unwrap();
        let run_raw = std::fs::read(rec.dir().join(RUN_FILE)).unwrap();
        let (lines, _) = read_events(&rec.dir().join(EVENTS_FILE), 0);
        let back = read_run(rec.dir());
        crate::chat::at_rest::disable_files(&root_dir).unwrap();
        assert!(
            !raw.contains("secret") && raw.lines().all(|l| !l.starts_with('{')),
            "{raw}"
        );
        assert!(
            run_raw.starts_with(crate::chat::at_rest::MAGIC),
            "run.json is sealed whole"
        );
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[1].event["text"], "a secret plan");
        assert!(back.is_some_and(|r| r.state == State::Done));
    });
}

/// The child half of the two-process test: with `CORTEX_LIVE_RUN_CHILD` set to a folder, it
/// records a run there slowly, as a `-p` in another process would. Without it, nothing.
#[test]
fn child_writes_a_run_for_the_two_process_test() {
    let Ok(dir) = std::env::var("CORTEX_LIVE_RUN_CHILD") else {
        return;
    };
    tauri::async_runtime::block_on(async move {
        let rec = start(Path::new(&dir), "headless-child");
        rec.listen();
        let mut reader = control::Reader::default();
        let mut steered = false;
        for n in 0..8 {
            reader.poll(&rec, |command| {
                steered = matches!(command,control::Command::Steer{text} if text=="shorter");
                steered
            });
            rec.event(&text(&format!("{n} ")));
            rec.event(&ChatEvent::ToolStart {
                conversation_id: "headless-child".into(),
                call_id: format!("c{n}"),
                name: "web_search".into(),
                arguments: serde_json::json!({}),
            });
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
        assert!(steered);
        rec.finish(State::Done, None, false);
    });
}

#[test]
fn another_process_writes_while_this_one_follows() {
    let dir = tempfile::tempdir().unwrap();
    let mut child = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "chat::automation::live_runs::tests::child_writes_a_run_for_the_two_process_test",
            "--nocapture",
        ])
        .env("CORTEX_LIVE_RUN_CHILD", dir.path())
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let watched = Watched::default();
    let me = std::process::id();
    let mut events = Vec::new();
    let mut busy_seen = false;
    let mut listed = None;
    let mut sent = false;
    let writer = control::Writer::default();
    let deadline = std::time::Instant::now() + Duration::from_secs(60);
    loop {
        let scan = watched.scan(dir.path(), me, Utc::now());
        busy_seen |= scan.busy;
        if let Some(list) = scan.list {
            listed = list.first().cloned().or(listed);
            if let Some(run) = listed.as_ref().filter(|r| r.control && !sent) {
                writer
                    .send(
                        dir.path(),
                        &run.id,
                        control::Command::Steer {
                            text: "shorter".into(),
                        },
                    )
                    .unwrap();
                sent = true;
            }
        }
        let ended = scan.events.iter().any(|e| e["type"] == "done");
        events.extend(scan.events);
        if ended || std::time::Instant::now() > deadline {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(child.wait().unwrap().success());
    let run = listed.expect("the other process's run was listed");
    assert_ne!(run.pid, me);
    assert!(busy_seen, "the run was seen while it ran");
    let id = format!("run:{}", run.id);
    assert!(events.iter().all(|e| e["conversationId"] == id.as_str()));
    let k = kinds(&events);
    assert!(!k.iter().any(|kind| kind == "control_applied"));
    let (log, _) = read_events(&root(dir.path()).join(&run.id).join(EVENTS_FILE), 0);
    assert_eq!(
        log.iter()
            .filter(|line| line.event["type"] == "control_applied")
            .count(),
        1
    );
    assert_eq!(k.first().map(String::as_str), Some("started"));
    assert_eq!(k.last().map(String::as_str), Some("done"));
    assert_eq!(
        k.iter().filter(|k| *k == "toolStart").count(),
        8,
        "every step, once: {k:?}"
    );
    let text: String = events
        .iter()
        .filter(|e| e["type"] == "text")
        .filter_map(|e| e["text"].as_str())
        .collect();
    assert_eq!(text, "0 1 2 3 4 5 6 7 ");
    // Ended now: read whole again for a window that opens it, it ends with its end.
    let again = events_so_far(dir.path(), &run.id);
    assert_eq!(kinds(&again).last().map(String::as_str), Some("done"));
}

#[test]
fn a_run_that_was_taken_up_again_and_finished_is_no_longer_listed_as_interrupted() {
    let dir = tempfile::tempdir().unwrap();
    let dead = dead_pid();
    planted(dir.path(), "a", |r| {
        r.pid = dead;
        r.pid_started_at = None;
        r.conversation_id = Some("letter".into());
        r.started_at = Utc::now() - Span::minutes(2);
    });
    let listed = || super::watch::outside_runs(dir.path());
    assert!(listed().iter().any(|r| r.id == "a" && r.interrupted));
    // This window goes on with it; its own runs are not in the list.
    let folder = planted(dir.path(), "b", |r| {
        r.conversation_id = Some("letter".into());
    });
    assert_eq!(listed().len(), 1, "still going: the first end stands");
    let mut again = read_run(&folder).unwrap();
    again.state = State::Done;
    write_run(&folder, &again).unwrap();
    assert_eq!(listed(), Vec::new());
}

/// A temporary chat that was left and is confidential leaves its id; while that cannot be written, it
/// stays.
#[test]
fn a_temporary_chat_that_was_left_leaves_its_id() {
    use crate::chat::{kept_here::Chats, store};
    let folder = tempfile::tempdir().unwrap();
    let dir = folder.path();
    for (id, confidential) in [("secret", true), ("open", false)] {
        let mut chat = store::Conversation::new(id.into(), None, None);
        (chat.temporary, chat.confidential) = (true, confidential);
        store::save_conversation(dir, &chat).unwrap();
    }
    let list = dir.join("chat/canvases/confidential-chats.json");
    std::fs::create_dir_all(&list).unwrap();
    purge_temporary(dir);
    assert!(!store::is_gone(dir, "secret"));
    std::fs::remove_dir(&list).unwrap();
    purge_temporary(dir);
    assert!(store::is_gone(dir, "secret") && store::is_gone(dir, "open"));
    assert!(Chats::now(dir).stay(["secret"]) && !Chats::now(dir).stay(["open"]));
}
