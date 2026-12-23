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
            "anthropic/claude-haiku",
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

#[test]
fn a_server_at_another_address_is_logged_by_its_host() {
    use crate::chat::providers::{self, ProvidersFile};
    let dir = tempfile::tempdir().unwrap();
    let mut file = ProvidersFile::default();
    file.set_provider_address("openai", Some("https://models.example.test/v1".into()));
    providers::save(dir.path(), &file).unwrap();
    for reference in ["openai/some-model", "anthropic/claude-haiku"] {
        egress(
            dir.path(),
            "turn",
            "c1",
            Some("r"),
            reference,
            &with_file(),
            Vec::new(),
        );
    }
    let hosts: Vec<Option<String>> = entries(dir.path(), None)
        .into_iter()
        .map(|e| e.model.unwrap().host)
        .collect();
    assert!(hosts.contains(&Some("models.example.test".into())));
    assert!(hosts.contains(&None));
}

#[tokio::test]
async fn a_temporary_chat_leaves_no_words_and_no_file_names() {
    let dir = tempfile::tempdir().unwrap();
    let chat = "c-temporary-words";
    mark_temporary(chat);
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
        "anthropic/claude-haiku",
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

#[tokio::test]
async fn the_services_asked_are_collected_once_each() {
    let ((), services) = collecting(async {
        asked("Bing");
        asked("DuckDuckGo");
        asked("Bing");
    })
    .await;
    assert_eq!(services, ["Bing", "DuckDuckGo"]);
}
