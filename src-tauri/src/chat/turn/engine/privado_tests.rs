//! Privado in a chat (R5.8): a model picked by name that runs elsewhere is refused before
//! anything is sent, with no way around it; a model here answers as usual.

use std::sync::Arc;

use rig_core::test_utils::MockCompletionModel;

use super::turn_tests::{request, run, says};
use super::*;
use crate::chat::host::testing::TestHost;

fn privado(host: &TestHost, on: bool) {
    let mut file = providers::ProvidersFile::default();
    file.profiles.private = on;
    file.backup_model = Some("openai/gpt-5-nano".into());
    providers::save(host.dir.path(), &file).unwrap();
}

/// One turn on `model` (served by a mock) with Privado `on`: the outcome and the requests the
/// mock got.
async fn turn_on(model: &str, on: bool) -> (Result<bool, String>, usize) {
    let host = Arc::new(TestHost::new());
    privado(&host, on);
    let mock = MockCompletionModel::from_stream_turns(vec![says("Hello.")]);
    host.model(model, mock.clone().erase());
    let mut turn = request("Hi", ApprovalMode::Ask);
    turn.model = model.into();
    let outcome = run(&host, &turn).await;
    (outcome, mock.requests().len())
}

#[tokio::test]
async fn a_cloud_model_picked_by_name_is_refused_with_privado_on() {
    for cloud in [
        "anthropic/claude-haiku-5-5",
        "openai/gpt-5-mini",
        "mock/main",
    ] {
        let (outcome, sent) = turn_on(cloud, true).await;
        assert_eq!(
            outcome.unwrap_err(),
            crate::chat::connect::PRIVATE_CHAT,
            "{cloud}"
        );
        assert_eq!(sent, 0, "{cloud} got a request");
    }
}

#[tokio::test]
async fn a_model_here_answers_with_privado_on() {
    let (outcome, sent) = turn_on("ollama/qwen3.5-4b", true).await;
    assert_eq!(outcome, Ok(false));
    assert_eq!(sent, 1);
}

#[tokio::test]
async fn without_privado_a_cloud_model_answers_as_before() {
    let (outcome, sent) = turn_on("mock/main", false).await;
    assert_eq!(outcome, Ok(false));
    assert_eq!(sent, 1);
}

#[tokio::test]
async fn a_refusal_is_logged_as_a_denied_route_and_never_as_a_request_that_left() {
    use crate::chat::audit::{Kind, Outcome};
    let host = Arc::new(TestHost::new());
    privado(&host, true);
    let mut turn = request("Payroll for SALARY-4711", ApprovalMode::Ask);
    turn.model = "anthropic/claude-haiku-5-5".into();
    assert!(run(&host, &turn).await.is_err());
    let entries = crate::chat::audit::entries(host.dir.path(), None);
    assert!(
        entries.iter().all(|e| e.kind != Kind::Egress),
        "{entries:?}"
    );
    let route = entries
        .iter()
        .find(|e| e.kind == Kind::Route)
        .expect("the refusal is in the log");
    assert_eq!(route.outcome, Outcome::Denied);
    let model = route.model.as_ref().unwrap();
    assert_eq!(
        (model.local, model.reason.as_deref()),
        (false, Some("private"))
    );
    // No content: the message is not in the log.
    assert!(!format!("{entries:?}").contains("SALARY-4711"));
}
