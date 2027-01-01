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

/// Ollama at an address that counts as another machine. Nothing listens there: a mock answers.
fn ollama_elsewhere(host: &TestHost) {
    let mut file = providers::load(host.dir.path());
    file.set_provider_address("ollama", Some("http://0.0.0.0:9".into()));
    providers::save(host.dir.path(), &file).unwrap();
}

const OLLAMA: &str = "ollama/qwen3.5-4b";

#[tokio::test]
async fn a_server_of_ones_own_on_another_machine_is_refused_with_privado_on() {
    let host = Arc::new(TestHost::new());
    privado(&host, true);
    ollama_elsewhere(&host);
    let mock = MockCompletionModel::from_stream_turns(vec![says("Hello.")]);
    host.model(OLLAMA, mock.clone().erase());
    let mut turn = request("Hi", ApprovalMode::Ask);
    turn.model = OLLAMA.into();
    let refused = run(&host, &turn).await.unwrap_err();
    assert_eq!(refused, crate::chat::connect::PRIVATE_CHAT);
    assert!(mock.requests().is_empty());
    let dir = host.dir.path();
    assert!(!crate::chat::connect::may_take_over(dir, OLLAMA));
    // Whatever this machine has installed, an errand does not go there either.
    let errand = crate::chat::connect::errand(dir, OLLAMA).await;
    assert!(errand.map_or(true, |m| m != OLLAMA));
}

#[tokio::test]
async fn a_server_on_another_machine_gets_no_personal_data_and_is_logged() {
    use crate::chat::audit::Kind;
    let host = Arc::new(TestHost::new());
    privado(&host, false);
    let on = privacy::PrivacySettings {
        enabled: true,
        ..Default::default()
    };
    privacy::save(host.dir.path(), &on).unwrap();
    let left = |host: &TestHost| {
        let entries = crate::chat::audit::entries(host.dir.path(), None);
        entries.iter().filter(|e| e.kind == Kind::Egress).count()
    };
    for elsewhere in [false, true] {
        if elsewhere {
            ollama_elsewhere(&host);
        }
        let mock = MockCompletionModel::from_stream_turns(vec![says("Done.")]);
        host.model(OLLAMA, mock.clone().erase());
        let mut turn = request("Write to ana@example.org", ApprovalMode::Ask);
        turn.model = OLLAMA.into();
        // A backup elsewhere would be given the same request.
        let mut file = providers::load(host.dir.path());
        file.backup_model = None;
        providers::save(host.dir.path(), &file).unwrap();
        run(&host, &turn).await.unwrap();
        let sent = format!("{:?}", mock.requests()[0]);
        assert_eq!(sent.contains("ana@example.org"), !elsewhere);
        assert_eq!(left(&host) > 0, elsewhere);
    }
}

/// Privado turned on while a turn runs: its next step, and another try of the same one, send
/// nothing and are not recorded as sent, though the client was made before.
#[tokio::test]
async fn privado_turned_on_during_a_turn_stops_its_next_call() {
    use super::turn_tests::{calls, refused, saved};
    let turn_it_on = |host: &TestHost, event: &ChatEvent| {
        if matches!(
            event,
            ChatEvent::ToolEnd { .. } | ChatEvent::Retrying { .. }
        ) {
            crate::chat::egress::set_private(host.dir.path(), true);
        }
    };
    for first in [
        calls("update_plan", serde_json::json!({ "steps": [] })),
        refused(503),
    ] {
        let mut host = Arc::new(TestHost::new());
        privado(&host, false);
        Arc::get_mut(&mut host).unwrap().on_emit = Some(turn_it_on);
        let mock = MockCompletionModel::from_stream_turns(vec![first, says("Leaked.")]);
        host.model("mock/main", mock.clone().erase());
        let mut turn = request("Hi", ApprovalMode::Ask);
        turn.model = "mock/main".into();
        let outcome = run(&host, &turn).await;
        assert_eq!(outcome.unwrap_err(), crate::chat::connect::PRIVATE_CHAT);
        assert_eq!(mock.requests().len(), 1);
        assert!(!host.streamed_text().contains("Leaked"));
        assert!(!saved(&host).messages.is_empty());
        let log = crate::chat::audit::entries(host.dir.path(), None);
        let left = log
            .iter()
            .filter(|e| e.kind == crate::chat::audit::Kind::Egress);
        assert_eq!(left.count(), 1);
    }
}
