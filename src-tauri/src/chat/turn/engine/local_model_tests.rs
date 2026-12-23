//! What a turn does differently on a built-in model, whose server has a context of its own and
//! whose thinking takes the place of a short answer.

use std::sync::Arc;

use rig_core::test_utils::MockCompletionModel;
use serde_json::json;

use super::turn_tests::{refused, request, run, says, silence};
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

mod words {
    use super::super::runs_here;
    use super::*;
    use crate::chat::events::RetryReason;
    use cortex_kernel::provider_error::{Here, HERE_STOPPED, TROUBLE};

    /// What the card says when `model` fails with `error`, which no retry mends.
    async fn card(host: &Arc<TestHost>, model: &str, error: &str) -> String {
        let fails = vec![rig_core::test_utils::MockStreamEvent::error(error)];
        let mock = MockCompletionModel::from_stream_turns(vec![fails; 12]);
        host.model(model, mock.erase());
        let request = TurnRequest {
            model: model.into(),
            ..request("Hi", ApprovalMode::Ask)
        };
        let cancel = host.state.begin(&request.conversation_id).unwrap();
        run_turn_on(host.clone(), request, cancel).await;
        let failed = host.events().into_iter().rev().find_map(|e| match e {
            ChatEvent::Error { message, .. } => Some(message),
            _ => None,
        });
        failed.expect("the turn failed")
    }

    #[tokio::test(start_paused = true)]
    async fn the_card_of_a_built_in_model_has_no_provider() {
        let raw = "ProviderResponseError: status 500: {\"error\":{\"message\":\"Compute error.\"}}";
        let host = Arc::new(TestHost::new());
        let here = card(&host, "local/qwen3.5-9b", raw).await;
        assert!(here.starts_with("The model on this computer"), "{here}");
        assert!(!here.contains("provider") && here.contains("Compute error."));
        let stopped = card(&host, "local/qwen3.5-9b", "Stream ended").await;
        assert!(stopped.starts_with(HERE_STOPPED), "{stopped}");
        let away = card(&host, "openai/example", raw).await;
        assert!(away.starts_with(TROUBLE), "{away}");
    }

    /// Why each retry of `model` is made, as the window is told, when nothing answers and then
    /// the server fails.
    async fn retries(model: &str) -> Vec<RetryReason> {
        let host = Arc::new(TestHost::new());
        let calls = vec![silence(), refused(500), says("Here it is.")];
        host.model(model, MockCompletionModel::from_stream_turns(calls).erase());
        let request = TurnRequest {
            model: model.into(),
            ..request("Hi", ApprovalMode::Ask)
        };
        run(&host, &request).await.unwrap();
        let why = |event| match event {
            ChatEvent::Retrying { reason, .. } => Some(reason),
            _ => None,
        };
        host.events().into_iter().filter_map(why).collect()
    }

    #[tokio::test(start_paused = true)]
    async fn a_retry_on_this_computer_speaks_of_no_service() {
        use RetryReason::*;
        assert_eq!(retries(HERE).await, [OnThisComputer, OnThisComputer]);
        assert_eq!(retries(CLOUD).await, [Unreachable, Failing]);
        assert_eq!(
            retries("ollama/house").await,
            [OnThisComputer, OnThisComputer]
        );
    }

    /// A server the person connected may be a gateway: when it is busy the wait is the answer.
    #[test]
    fn a_busy_server_of_the_persons_own_is_said_to_be_busy() {
        use super::super::retry::reason_here;
        let answered = |status: u16| {
            let status = reqwest::StatusCode::from_u16(status).unwrap();
            rig_core::ProviderError::from_http_response(status, "{}")
        };
        for (status, own) in [
            (429, RetryReason::Busy),
            (503, RetryReason::Busy),
            (504, RetryReason::Unreachable),
            (500, RetryReason::OnThisComputer),
        ] {
            let error = answered(status);
            assert_eq!(reason_here(&error, Here::OwnServer), own, "{status}");
            let built_in = reason_here(&error, Here::BuiltIn);
            assert_eq!(built_in, RetryReason::OnThisComputer, "{status}");
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_backup_takes_over_from_this_computer_without_naming_a_provider() {
        for (model, why) in [
            (HERE, "The model on this computer"),
            (CLOUD, "The provider"),
        ] {
            let host = Arc::new(TestHost::new());
            let failing = MockCompletionModel::from_stream_turns(vec![refused(500); 12]);
            host.model(model, failing.erase());
            let backup = MockCompletionModel::from_stream_turns(vec![says("Done.")]);
            host.model("mock/spare", backup.erase());
            let mut file = providers::load(host.dir.path());
            file.backup_model = Some("mock/spare".into());
            providers::save(host.dir.path(), &file).unwrap();
            let request = TurnRequest {
                model: model.into(),
                ..request("Hi", ApprovalMode::Ask)
            };
            run(&host, &request).await.unwrap();
            let notice = host.events().into_iter().find_map(|e| match e {
                ChatEvent::Notice { text, .. } => Some(text),
                _ => None,
            });
            let notice = notice.expect("the change of model is said");
            assert!(notice.starts_with(why), "{notice}");
            assert!(notice.ends_with(". The reply is continuing with spare."));
        }
    }

    #[test]
    fn only_a_server_on_this_computer_is_here() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(
            runs_here(dir.path(), "local/qwen3.5-9b"),
            Some(Here::BuiltIn)
        );
        assert_eq!(runs_here(dir.path(), "ollama/qwen3"), Some(Here::OwnServer));
        assert_eq!(runs_here(dir.path(), "openai/example"), None);
        let mut file = providers::load(dir.path());
        let elsewhere = file.providers.entry("ollama".into()).or_default();
        elsewhere.base_url = Some("http://models.example:11434/v1".into());
        providers::save(dir.path(), &file).unwrap();
        assert_eq!(runs_here(dir.path(), "ollama/qwen3"), None);
    }
}

mod own_server {
    use super::*;
    use crate::chat::models::own_server::tests::{ollama_with, Fake};
    use crate::chat::turn::state_cache::TurnStateCache;

    const THEIRS: &str = "ollama/house";

    /// A chat of three turns that filled `used` tokens, on the person's Ollama, and one message
    /// more in it, answered by a model that writes `replies`.
    async fn asks(fake: &Fake, used: u64, replies: &[&str]) -> (Arc<TestHost>, usize) {
        let host = Arc::new(TestHost::new());
        fake.connect(host.dir.path(), "ollama");
        let replies: Vec<_> = replies.iter().map(|r| says(r)).collect();
        let model = MockCompletionModel::from_stream_turns(replies);
        host.model(THEIRS, model.clone().erase());
        let mut c = Conversation::new("chat-1".into(), None, Some(THEIRS.into()));
        for i in 0..3 {
            c.messages.push(Message::user(format!("question {i}")));
            c.messages.push(Message::assistant(format!("answer {i}")));
        }
        c.usage.context_tokens = used;
        store::save_conversation(host.dir.path(), &c).unwrap();
        send(&host).await;
        let calls = model.requests().len();
        (host, calls)
    }

    /// Times the server was asked its size; the app also asks it which models it has.
    fn sizes_asked(fake: &Fake) -> usize {
        fake.asked().iter().filter(|p| *p == "/api/ps").count()
    }

    async fn send(host: &Arc<TestHost>) {
        let request = TurnRequest {
            model: THEIRS.into(),
            ..request("And now?", ApprovalMode::Ask)
        };
        run(host, &request).await.unwrap();
    }

    fn window(host: &TestHost) -> u64 {
        let cache = host.chat_state().part::<TurnStateCache>();
        let window = cache.at(host.dir.path()).context_window(THEIRS);
        window
    }

    #[tokio::test]
    async fn a_long_chat_is_summarized_before_the_persons_server_refuses_it() {
        let fake = Fake::start(ollama_with("house:latest", 32_768)).await;
        let (host, calls) = asks(&fake, 25_000, &["The summary.", "Done."]).await;
        assert!(summarized(&host));
        assert_eq!(calls, 2);
        assert_eq!(window(&host), 32_768);
        // The window shows the chat against the size the server said.
        let shown = host.events().iter().rev().find_map(|e| match e {
            ChatEvent::Usage { context_window, .. } => Some(*context_window),
            _ => None,
        });
        assert_eq!(shown, Some(32_768));
    }

    #[tokio::test]
    async fn a_server_that_does_not_say_keeps_what_was_known() {
        let fake = Fake::start(Vec::new()).await;
        let (host, calls) = asks(&fake, 25_000, &["Done.", "Again."]).await;
        assert!(!summarized(&host));
        assert_eq!((calls, window(&host)), (1, context::DEFAULT_WINDOW));
        // Before the message and after the reply, and then no more.
        assert_eq!(sizes_asked(&fake), 2);
        send(&host).await;
        assert_eq!(sizes_asked(&fake), 2);
    }

    #[tokio::test]
    async fn the_size_is_asked_once_and_again_after_a_failure() {
        let fake = Fake::start(ollama_with("house:latest", 32_768)).await;
        let (host, _) = asks(&fake, 100, &["One.", "Two."]).await;
        send(&host).await;
        assert_eq!(sizes_asked(&fake), 1);
        // The person started it again with more; until it fails, nothing tells.
        fake.now_answers(ollama_with("house:latest", 65_536));
        let cache = host.chat_state().part::<TurnStateCache>();
        let state = cache.at(host.dir.path());
        state.learn_window(THEIRS).await;
        assert_eq!(window(&host), 32_768);
        cache.doubt_window(THEIRS);
        state.learn_window(THEIRS).await;
        assert_eq!((window(&host), sizes_asked(&fake)), (65_536, 2));
        // It unloaded the model and says nothing of it: the last size stands.
        fake.now_answers(vec![("/api/ps", json!({ "models": [] }))]);
        cache.doubt_window(THEIRS);
        state.learn_window(THEIRS).await;
        assert_eq!(window(&host), 65_536);
        // Another address is another server.
        let mut file = providers::load(host.dir.path());
        let ollama = file.providers.get_mut("ollama").unwrap();
        ollama.base_url = Some("http://127.0.0.1:9/v1".into());
        providers::save(host.dir.path(), &file).unwrap();
        assert_eq!(window(&host), context::DEFAULT_WINDOW);
    }

    #[tokio::test]
    async fn a_model_the_message_loads_is_sized_after_its_first_reply() {
        let fake = Fake::start(vec![("/api/ps", json!({ "models": [] }))]).await;
        fake.then_answers(ollama_with("house:latest", 16_384));
        let (host, _) = asks(&fake, 100, &["Done."]).await;
        assert_eq!((window(&host), sizes_asked(&fake)), (16_384, 2));
        let shown = host.events().iter().rev().find_map(|e| match e {
            ChatEvent::Usage { context_window, .. } => Some(*context_window),
            _ => None,
        });
        assert_eq!(shown, Some(16_384));
    }

    #[tokio::test]
    async fn a_window_the_instructions_fill_is_not_summarized_at_every_message() {
        let fake = Fake::start(ollama_with("house:latest", 4_096)).await;
        let (host, calls) = asks(&fake, 4_000, &["Done."]).await;
        assert!(!summarized(&host));
        assert_eq!((calls, window(&host)), (1, 4_096));
    }
}
