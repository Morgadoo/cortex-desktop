//! What a turn does differently on a built-in model, whose server has a context of its own and
//! whose thinking takes the place of a short answer.

use std::sync::Arc;

use rig_core::test_utils::MockCompletionModel;
use serde_json::json;

use super::turn_tests::{request, run, says};
use super::*;
use crate::chat::host::testing::TestHost;

const HERE: &str = "local/qwen3.5-9b";
const CLOUD: &str = "mock/main";

/// A chat of three turns whose last request took 25,000 tokens: three quarters of a built-in
/// model's 32,768, and a fifth of what is assumed for a model nobody knows.
async fn after_a_long_chat(reference: &str) -> (Arc<TestHost>, MockCompletionModel) {
    let host = Arc::new(TestHost::new());
    let model = MockCompletionModel::from_stream_turns(vec![says("The summary."), says("Done.")]);
    host.model(reference, model.clone().erase());
    let mut c = Conversation::new("chat-1".into(), None, Some(reference.into()));
    for i in 0..3 {
        c.messages.push(Message::user(format!("question {i}")));
        c.messages.push(Message::assistant(format!("answer {i}")));
    }
    c.usage.context_tokens = 25_000;
    store::save_conversation(host.dir.path(), &c).unwrap();
    let request = TurnRequest {
        model: reference.into(),
        ..request("And now?", ApprovalMode::Ask)
    };
    run(&host, &request).await.unwrap();
    (host, model)
}

fn summarized(host: &TestHost) -> bool {
    host.events()
        .iter()
        .any(|e| matches!(e, ChatEvent::Compacting { .. }))
}

#[tokio::test]
async fn a_chat_is_summarized_before_the_built_in_models_server_refuses_it() {
    let (host, model) = after_a_long_chat(HERE).await;
    assert!(summarized(&host));
    // The note is written without thinking first: that would take the room it has. The reply is
    // asked for as always.
    let sent = model.requests();
    assert_eq!(
        sent[0].additional_params,
        Some(json!({ "chat_template_kwargs": { "enable_thinking": false } }))
    );
    assert_eq!(sent.last().unwrap().additional_params, None);

    let (host, _) = after_a_long_chat(CLOUD).await;
    assert!(!summarized(&host));
}

#[test]
fn an_errand_on_a_built_in_model_goes_without_thinking() {
    let errand = |reference: &str| {
        let mut request = CompletionRequest::new(Message::user("A title, please."));
        request.additional_params = Some(json!({ "seed": 1 }));
        crate::chat::connect::as_errand(reference, request).additional_params
    };
    assert_eq!(
        errand(HERE),
        Some(json!({ "seed": 1, "chat_template_kwargs": { "enable_thinking": false } }))
    );
    for elsewhere in [CLOUD, "llamacpp/qwen3.5-9b", "localai/x"] {
        assert_eq!(errand(elsewhere), Some(json!({ "seed": 1 })), "{elsewhere}");
    }
}
