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

#[test]
fn only_a_chat_that_never_was_temporary_loses_its_mark() {
    use crate::chat::store::{save_conversation, Conversation};
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let logs = |chat: &str| record(d, Entry::new(Kind::Tool, Outcome::Ok, chat, "web_search"));
    let chat = |id: &str, temporary: bool, confidential: bool| {
        let mut chat = Conversation::new(id.into(), None, None);
        (chat.temporary, chat.confidential) = (temporary, confidential);
        save_conversation(d, &chat).unwrap();
    };
    // Marked by a worker, after its own first entry.
    for id in ["ordinary", "confidential", "gone", "still-temporary"] {
        logs(id);
    }
    for id in [
        "ordinary",
        "confidential",
        "gone",
        "still-temporary",
        "kept",
        "silent",
    ] {
        mark_temporary(d, id);
        if id != "silent" {
            logs(id);
        }
    }
    chat("ordinary", false, false);
    chat("confidential", false, true);
    chat("still-temporary", true, false);
    // Temporary from its first message, and then kept by the person.
    chat("kept", false, false);
    chat("silent", false, false);
    for _ in 0..2 {
        unmark_ordinary(d);
        assert!(!is_temporary(d, "ordinary"));
        for id in ["confidential", "gone", "still-temporary", "kept", "silent"] {
            assert!(is_temporary(d, id), "{id}");
        }
    }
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
