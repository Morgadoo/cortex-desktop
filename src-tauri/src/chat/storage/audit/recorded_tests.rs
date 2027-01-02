//! What a request that leaves records about itself, and what a temporary chat does not.

use rig_core::completion::{CompletionRequest, Message};

use super::*;

fn with_file() -> CompletionRequest {
    CompletionRequest::new(Message::user(
        "Total this.\n\n<attachment name=\"q1.csv\">\na,b\n</attachment>",
    ))
}

#[tokio::test]
async fn a_background_request_is_logged_for_its_chat_with_its_files() {
    let dir = tempfile::tempdir().unwrap();
    from("follow_ups", "c1", Some("run-1"), async {
        egress(
            dir.path(),
            "errand",
            "",
            None,
            ("anthropic/claude-haiku", None),
            &with_file(),
            Vec::new(),
        );
    })
    .await;
    let entry = entries(dir.path(), None).remove(0);
    assert_eq!(entry.conversation, "c1");
    assert_eq!(entry.run.as_deref(), Some("run-1"));
    assert_eq!(entry.about.as_deref(), Some("follow_ups"));
    assert_eq!(entry.files, Some(vec!["q1.csv".to_string()]));
    assert_eq!(entry.images, Some(0));
}

#[tokio::test]
async fn a_temporary_chat_leaves_no_words_and_no_file_names() {
    let dir = tempfile::tempdir().unwrap();
    let chat = "c-temporary-words";
    mark_temporary(dir.path(), chat);
    let worker = crate::chat::store::worker_id(chat);
    record(
        dir.path(),
        Entry {
            arguments: r#"{"query":"private words"}"#.into(),
            detail: "private result".into(),
            ..Entry::new(Kind::Tool, Outcome::Ok, &worker, "web_search")
        },
    );
    egress(
        dir.path(),
        "turn",
        chat,
        Some("r"),
        ("anthropic/claude-haiku", None),
        &with_file(),
        Vec::new(),
    );
    let all = entries(dir.path(), None);
    assert_eq!(all.len(), 2);
    assert!(all.iter().all(|e| e.temporary));
    let text = serde_json::to_string(&all).unwrap();
    assert!(!text.contains("private"), "{text}");
    assert!(!text.contains("q1.csv"), "{text}");
}

/// A worker's own chat is always temporary, which says nothing of the chat it works for.
#[test]
fn a_worker_marks_itself_only_when_its_chat_is_not_known() {
    let dir = tempfile::tempdir().unwrap();
    let marked = |id: &str| is_temporary(dir.path(), id);
    let worker = crate::chat::store::worker_id("c1");
    mark_temporary(dir.path(), &worker);
    assert!(!marked("c1") && !marked(&worker));
    mark_temporary(dir.path(), "c1");
    assert!(marked("c1") && marked(&worker));
    // The id of a long chat does not fit in its worker's, so nothing leads to that chat.
    let long = "c".repeat(60);
    let worker = crate::chat::store::worker_id(&long);
    mark_temporary(dir.path(), &worker);
    assert!(marked(&worker) && !marked(&long));
}

/// A mark as earlier versions made it, also for an ordinary chat whose worker ran.
fn marked_before(dir: &std::path::Path, chat: &str) {
    mark_temporary(dir, chat);
    std::fs::write(super::dir(dir).join("temporary").join(chat), b"").unwrap();
}

fn logs(dir: &std::path::Path, chat: &str) {
    record(dir, Entry::new(Kind::Tool, Outcome::Ok, chat, "web_search"));
}

fn saves(dir: &std::path::Path, id: &str, temporary: bool, confidential: bool) {
    let mut chat = crate::chat::store::Conversation::new(id.into(), None, None);
    (chat.temporary, chat.confidential) = (temporary, confidential);
    crate::chat::store::save_conversation(dir, &chat).unwrap();
}

#[test]
fn only_a_chat_that_never_was_temporary_loses_its_mark() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    // Marked by a worker, after its own first entry.
    for id in ["ordinary", "confidential", "gone", "still-temporary"] {
        logs(d, id);
    }
    let stay = ["confidential", "gone", "still-temporary", "kept", "silent"];
    for id in stay.into_iter().chain(["ordinary"]) {
        marked_before(d, id);
        if id != "silent" {
            logs(d, id);
        }
    }
    saves(d, "ordinary", false, false);
    saves(d, "confidential", false, true);
    saves(d, "still-temporary", true, false);
    // Temporary from its first message, and then kept by the person.
    saves(d, "kept", false, false);
    saves(d, "silent", false, false);
    for _ in 0..2 {
        unmark_ordinary(d);
        assert!(!is_temporary(d, "ordinary"));
        for id in stay {
            assert!(is_temporary(d, id), "{id}");
        }
    }
}

/// The error that would write private words to the log: whatever the log holds of it, a chat that is
/// temporary now keeps its mark, and so does one whose file cannot be read or is not there yet.
#[test]
fn a_chat_that_is_temporary_now_never_loses_its_mark() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    for id in ["before", "now", "unread", "unsaved"] {
        logs(d, id);
    }
    marked_before(d, "before");
    marked_before(d, "unread");
    marked_before(d, "unsaved");
    saves(d, "before", true, false);
    saves(d, "unread", true, false);
    let file = crate::chat::store::chat_dir(d).join("conversations/unread.json");
    assert!(file.exists());
    std::fs::write(file, "{ cut off").unwrap();
    // Marked by this version, as a turn does it: not looked at, even where its file says ordinary.
    mark_temporary(d, "now");
    saves(d, "now", false, false);
    for _ in 0..2 {
        unmark_ordinary(d);
        for id in ["before", "now", "unread", "unsaved"] {
            assert!(is_temporary(d, id), "{id}");
        }
    }
    let secret = Entry {
        arguments: "private words".into(),
        ..Entry::new(Kind::Tool, Outcome::Ok, "before", "web_search")
    };
    record(d, secret);
    let text = serde_json::to_string(&entries(d, None)).unwrap();
    assert!(!text.contains("private"), "{text}");
}

/// The mark of a chat that the person kept is settled once: the log is read whole for it, and that
/// must not happen at every start. A log that says nothing settles nothing.
#[test]
fn a_mark_that_stays_is_looked_at_once() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    marked_before(d, "kept");
    saves(d, "kept", false, false);
    let mark = || std::fs::read(super::dir(d).join("temporary/kept")).unwrap();
    unmark_ordinary(d);
    assert!(mark().is_empty(), "no log to tell by");
    logs(d, "kept");
    unmark_ordinary(d);
    assert!(!mark().is_empty());
    // Were it looked at again, this entry would take it back.
    let line = Entry::new(Kind::Tool, Outcome::Ok, "kept", "web_search");
    super::chain::append(d, line).unwrap();
    unmark_ordinary(d);
    assert!(is_temporary(d, "kept"));
}

/// What the first start after the update costs with a large log, and every other one. Prints one
/// JSON line.
#[test]
#[ignore = "a measurement: run it with --release, CORTEX_PERF_DIR and CORTEX_PERF_ENTRIES"]
fn perf_old_marks_with_a_large_log() {
    let root = std::env::var_os("CORTEX_PERF_DIR").expect("a folder on a real disk");
    let entries = std::env::var("CORTEX_PERF_ENTRIES").map_or(10_000, |n| n.parse().unwrap());
    let dir = tempfile::tempdir_in(root).unwrap();
    let d = dir.path();
    marked_before(d, "kept");
    saves(d, "kept", false, false);
    for i in 0..entries {
        let entry = Entry {
            arguments: format!("{{\"query\":\"{}\"}}", "word ".repeat(40)),
            detail: "result ".repeat(40),
            ..Entry::new(
                Kind::Tool,
                Outcome::Ok,
                &format!("c{}", i % 50),
                "web_search",
            )
        };
        record(d, entry);
    }
    let timed = || {
        let started = std::time::Instant::now();
        unmark_ordinary(d);
        started.elapsed().as_secs_f64() * 1000.0
    };
    let (first, later) = (timed(), timed());
    let files = walkdir::WalkDir::new(super::dir(d)).into_iter().flatten();
    let bytes: u64 = files
        .filter_map(|f| f.metadata().ok())
        .map(|m| m.len())
        .sum();
    println!(
        "{}",
        serde_json::json!({ "entries": entries, "bytes": bytes, "first_ms": first, "later_ms": later })
    );
}

#[tokio::test]
async fn a_search_service_is_logged_with_its_chat_and_run() {
    let dir = tempfile::tempdir().unwrap();
    from("turn", "c1", None, async {
        in_run("run-1".into(), async { searching(dir.path(), "Bing") }).await;
    })
    .await;
    let entry = entries(dir.path(), None).remove(0);
    assert_eq!(entry.conversation, "c1");
    assert_eq!(entry.run.as_deref(), Some("run-1"));
    assert_eq!(entry.arguments, "Bing");
}
