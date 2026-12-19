//! An agent's turn stops at what is left of its monthly budget (change `agent-computer-ux`): a
//! model nobody prices is counted at the conservative estimate, so even an unpriced gateway
//! model cannot spend past the cap, and the next turn is refused.

use std::sync::Arc;

use rig_core::completion::Usage;
use rig_core::test_utils::{mock_final, MockCompletionModel, MockStreamEvent};
use serde_json::json;

use super::turn_tests::{request, run, says};
use super::*;
use crate::chat::host::testing::TestHost;

const MODEL: &str = "mock/main";

/// A tool call that reports 100,000 input tokens: $1.50 at the estimate.
fn dear_call() -> Vec<MockStreamEvent> {
    let mut usage = Usage::new();
    usage.input_tokens = Some(100_000);
    usage.output_tokens = Some(0);
    vec![
        MockStreamEvent::tool_call("call-1", builtins::UPDATE_PLAN, json!({ "steps": [] })),
        MockStreamEvent::FinalResponse(mock_final(usage)),
    ]
}

#[tokio::test]
async fn a_cost_stop_can_resume_with_a_fresh_budget() {
    let host = Arc::new(TestHost::new());
    let model = MockCompletionModel::from_stream_turns(vec![
        dear_call(),
        says("Paused."),
        says("Finished."),
    ]);
    host.model(MODEL, model.clone().erase());
    let dir = host.dir.path();
    let mut chat = Conversation::new("chat-1".into(), None, Some(MODEL.into()));
    chat.code_task_id = Some("task".into());
    store::save_conversation(dir, &chat).unwrap();
    let mut settings = crate::chat::code::TaskSettings::default();
    settings.turn_limits.max_cost_cents = 100;
    crate::chat::code::save_settings(dir, settings).unwrap();
    run(&host, &request("Keep working", ApprovalMode::Auto))
        .await
        .unwrap();
    let saved = store::load_conversation(dir, "chat-1").unwrap();
    let stop = saved.limit_stop.unwrap();
    assert_eq!(stop.limit, store::TurnLimit::Cost);
    assert_eq!(stop.at, store::view(&saved).turns.last().unwrap().index);
    assert!(saved.notices.iter().any(|(_, text)| text.contains("$1.00")));
    let mut resume = request("", ApprovalMode::Auto);
    resume.resume = true;
    run(&host, &resume).await.unwrap();
    assert!(store::load_conversation(dir, "chat-1")
        .unwrap()
        .limit_stop
        .is_none());
    assert!(!model.requests()[2].tools.is_empty());
}

#[tokio::test]
async fn a_run_stops_at_the_agents_monthly_budget() {
    let host = Arc::new(TestHost::new());
    let model =
        MockCompletionModel::from_stream_turns(vec![dear_call(), dear_call(), says("Stopped.")]);
    host.model(MODEL, model.clone().erase());
    let d = host.dir.path();
    let mut agent = crate::chat::agents::templates().remove(0);
    agent.id = "thrifty".into();
    agent.tools = Vec::new();
    agent.monthly_budget = Some(1.0);
    crate::chat::agents::save(d, agent.clone()).unwrap();
    let mut chat = Conversation::new("chat-1".into(), None, Some(MODEL.into()));
    chat.agent_id = Some("thrifty".into());
    store::save_conversation(d, &chat).unwrap();

    run(&host, &request("Keep working", ApprovalMode::Auto))
        .await
        .unwrap();
    let sent = model.requests();
    assert_eq!(sent.len(), 2, "the step after the cap is the last");
    assert!(sent[1].tools.is_empty(), "the last step has no tools");
    assert!(
        format!("{:?}", sent[1]).contains("monthly budget"),
        "the last step says why"
    );
    let saved = store::load_conversation(d, "chat-1").unwrap();
    assert!(saved.usage.cost <= 0.0, "an estimate is never a cost");
    assert!(saved.usage.estimated_cost >= 1.5);
    assert_eq!(
        saved.limit_stop,
        Some(store::LimitStop {
            limit: store::TurnLimit::Monthly,
            at: saved.messages.len() - 1
        })
    );
    let notice = &saved.notices.last().unwrap().1;
    assert!(
        notice.contains("Monthly budget") && notice.contains("estimate"),
        "{notice}"
    );
    assert_eq!(
        host.events()
            .iter()
            .filter(|e| matches!(e, ChatEvent::Notice { text, .. } if text == notice))
            .count(),
        1
    );
    // The next turn is refused.
    let again = run(&host, &request("More", ApprovalMode::Auto)).await;
    assert!(again.is_err_and(|e| e.contains("monthly budget")));
}
