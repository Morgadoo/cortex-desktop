//! What the app's log keeps of a failure: what kind it was, and not the words of the chat that a
//! service or a hook repeats.

use super::perf_tests::{capture, logged_here};
use super::turn_tests::{host_with, request, BACKUP};
use super::*;
use crate::chat::hooks::{self, Hook};
use crate::chat::host::testing::TestHost;
use rig_core::test_utils::{MockCompletionModel, MockError, MockStreamEvent};
use serde_json::json;

const WORDS: &str = "the garden plan for Tuesday";

/// A service that answers with `status`, and repeats what it was asked beside its own message.
fn repeats(status: u16) -> Vec<MockStreamEvent> {
    let status = reqwest::StatusCode::from_u16(status).unwrap();
    let body = json!({ "error": { "message": "It did not work." }, "request": WORDS });
    vec![MockStreamEvent::Error(MockError::ProviderResponse(
        rig_core::ProviderResponseError::new(status, body.to_string()),
    ))]
}

/// Runs a whole turn: the error the person is shown, and what was logged.
async fn failed_turn(host: Arc<TestHost>) -> (String, String) {
    capture();
    let before = logged_here().len();
    run_turn_on(
        host.clone(),
        request("Hi", ApprovalMode::Ask),
        watch::channel(false).1,
    )
    .await;
    let shown = host.events().into_iter().find_map(|e| match e {
        ChatEvent::Error { message, .. } => Some(message),
        _ => None,
    });
    (shown.unwrap(), logged_here()[before..].join("\n"))
}

#[tokio::test(start_paused = true)]
async fn the_log_keeps_the_kind_of_a_services_error_without_its_answer() {
    let (host, _) = host_with(vec![repeats(503), repeats(400)]);
    let backup = MockCompletionModel::from_stream_turns(vec![repeats(400)]);
    host.model(BACKUP, backup.erase());
    let file = providers::ProvidersFile {
        backup_model: Some(BACKUP.into()),
        ..Default::default()
    };
    providers::save(host.dir.path(), &file).unwrap();
    let (_, log) = failed_turn(host).await;
    assert!(!log.contains(WORDS), "{log}");
    for said in [
        "HTTP 503: It did not work.); retrying",
        "HTTP 400: It did not work.); switching to",
        "chat turn failed: ",
    ] {
        assert!(log.contains(said), "{said}\n{log}");
    }
}

fn hook(event: &str, code: u8) -> Hook {
    Hook {
        event: event.into(),
        matcher: String::new(),
        command: format!("echo '{WORDS}'; exit {code}"),
        enabled: true,
        source: None,
        stop_on_failure: false,
    }
}

#[cfg(unix)]
#[tokio::test]
async fn the_log_says_which_hook_ended_how_and_not_what_it_printed() {
    capture();
    let before = logged_here().len();
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    let set = ["before_tool", "turn_end", "after_answer"].map(|event| hook(event, 3));
    hooks::save(dir, &set).unwrap();
    hooks::before_tool(dir, "c1", "run_code", &json!({}), None).await;
    hooks::turn_end(dir, "c1", "Done.", false, None).await;
    let kept = hooks::shape_text(dir, "c1", "after_answer", "m", "Done.", None).await;
    assert_eq!(kept.unwrap(), "Done.");
    hooks::save(dir, &[hook("before_tool", 2)]).unwrap();
    let blocked = hooks::before_tool(dir, "c1", "run_code", &json!({}), None).await;
    assert_eq!(blocked.as_deref(), Some(WORDS), "the model is told why");
    let log = logged_here()[before..].join("\n");
    assert!(!log.contains(WORDS), "{log}");
    for said in [
        "a before_tool hook for run_code failed (Some(3))",
        "a turn_end hook failed (Some(3))",
        "a after_answer hook failed (Some(3))",
        "a before_tool hook blocked run_code",
    ] {
        assert!(log.contains(said), "{said}\n{log}");
    }
}

#[cfg(unix)]
#[tokio::test]
async fn a_message_that_a_hook_refuses_is_not_told_to_the_log() {
    let (host, _) = host_with(Vec::new());
    hooks::save(host.dir.path(), &[hook("before_send", 2)]).unwrap();
    let (shown, log) = failed_turn(host).await;
    assert!(shown.contains(WORDS), "the person is told why: {shown}");
    assert!(log.contains("chat turn failed: "), "{log}");
    assert!(!log.contains(WORDS), "{log}");
}
