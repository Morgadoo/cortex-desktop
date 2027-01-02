//! A lighter request (audit M4): a plain "Olá" goes out with the core tools only, a message that
//! needs an occasional tool still reaches it through `find_tools`, and "Send every tool with
//! each request" puts everything back. The sizes are printed, so `--nocapture` gives the numbers
//! the change reports.

use std::sync::Arc;

use rig_core::completion::CompletionRequest;
use rig_core::test_utils::MockCompletionModel;
use serde_json::json;

use super::turn_tests::{calls, request, run, says};
use super::*;
use crate::chat::host::testing::TestHost;

const MODEL: &str = "mock/main";

fn host_with(
    turns: Vec<Vec<rig_core::test_utils::MockStreamEvent>>,
) -> (Arc<TestHost>, MockCompletionModel) {
    let host = Arc::new(TestHost::new());
    let model = MockCompletionModel::from_stream_turns(turns);
    host.model(MODEL, model.clone().erase());
    (host, model)
}

/// The request's size in tokens, estimated as a quarter of its characters as serialized: the
/// tool definitions, and the whole request (system prompt and message included).
fn sizes(sent: &CompletionRequest) -> (usize, usize) {
    let tools = serde_json::to_string(&sent.tools).unwrap().len() / 4;
    let whole = serde_json::to_string(sent).unwrap().len() / 4;
    (tools, whole)
}

fn names(sent: &CompletionRequest) -> Vec<String> {
    sent.tools.iter().map(|t| t.name.to_string()).collect()
}

fn send_all_tools(host: &TestHost) {
    let dir = host
        .dir
        .path()
        .join("accounts")
        .join(crate::chat::LOCAL_ACCOUNT);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("settings.json"), r#"{"send_all_tools": true}"#).unwrap();
}

#[tokio::test]
async fn a_plain_hello_goes_out_with_the_core_tools_only() {
    let (host, model) = host_with(vec![says("Olá!")]);
    run(&host, &request("Olá", ApprovalMode::Ask))
        .await
        .unwrap();
    let sent = &model.requests()[0];
    let (tools, preamble) = sizes(sent);
    println!(
        "M4 lean: {} tools, ~{tools} tool tokens, ~{preamble} request tokens: {:?}",
        sent.tools.len(),
        names(sent)
    );
    let offered = names(sent);
    // The core stays: searching the web, the plan, memory, the task list, asking the person.
    for core in [
        builtins::WEB_SEARCH,
        builtins::UPDATE_PLAN,
        builtins::REMEMBER,
        builtins::ADD_TODO,
        ASK_USER,
    ] {
        assert!(
            offered.iter().any(|n| n == core),
            "{core} missing from {offered:?}"
        );
    }
    // What a chat uses now and then waits, and the way to load it is there.
    for occasional in [
        builtins::QUERY_TRACES,
        builtins::USAGE_STATS,
        crate::chat::script_tools::CREATE_TOOL,
    ] {
        assert!(
            !offered.iter().any(|n| n == occasional),
            "{occasional} was sent"
        );
    }
    assert!(offered.iter().any(|n| n == deferred::FIND_TOOLS));
    let whole = serde_json::to_string(sent).unwrap();
    assert!(
        whole.contains("## More tools"),
        "the prompt names what can be loaded"
    );
}

#[tokio::test]
async fn every_tool_goes_out_when_the_person_asks_for_it() {
    let (host, model) = host_with(vec![says("Olá!")]);
    send_all_tools(&host);
    run(&host, &request("Olá", ApprovalMode::Ask))
        .await
        .unwrap();
    let sent = &model.requests()[0];
    let (tools, preamble) = sizes(sent);
    println!(
        "M4 all: {} tools, ~{tools} tool tokens, ~{preamble} request tokens",
        sent.tools.len()
    );
    let offered = names(sent);
    assert!(offered.iter().any(|n| n == builtins::QUERY_TRACES));
    assert!(!offered.iter().any(|n| n == deferred::FIND_TOOLS));
}

/// A message that needs an occasional tool: the model finds it, it is sent from the next step,
/// and the call runs.
#[tokio::test]
async fn a_tool_that_waits_is_found_loaded_and_called() {
    let (host, model) = host_with(vec![
        calls(
            deferred::FIND_TOOLS,
            json!({ "query": "usage statistics of tools and models" }),
        ),
        calls(builtins::USAGE_STATS, json!({})),
        says("Here is your usage."),
    ]);
    run(
        &host,
        &request("How much did I use this week?", ApprovalMode::Ask),
    )
    .await
    .unwrap();
    let requests = model.requests();
    let (first, second) = (sizes(&requests[0]).1, sizes(&requests[1]).1);
    println!("M4 tool-needing: ~{first} request tokens, then ~{second} with the tool loaded");
    assert!(!names(&requests[0])
        .iter()
        .any(|n| n == builtins::USAGE_STATS));
    assert!(
        names(&requests[1])
            .iter()
            .any(|n| n == builtins::USAGE_STATS),
        "loaded for the next step"
    );
    let saved = store::load_conversation(host.dir.path(), "chat-1").unwrap();
    assert!(saved
        .loaded_tools
        .iter()
        .any(|n| n == builtins::USAGE_STATS));
}

/// With nothing connected, the request that goes out offers a routine the web and nothing else.
#[tokio::test]
async fn a_request_offers_a_routine_only_what_is_connected() {
    let (host, model) = host_with(vec![says("Olá!")]);
    run(&host, &request("Olá", ApprovalMode::Ask))
        .await
        .unwrap();
    let sent = serde_json::to_value(&model.requests()[0].tools).unwrap();
    let mut tools = sent.as_array().unwrap().iter();
    let schedule = tools
        .find(|t| t["name"] == builtins::SCHEDULE_TASK)
        .unwrap();
    assert_eq!(
        schedule["parameters"]["properties"]["connections"]["items"]["enum"],
        json!(["web"])
    );
}

/// A message about a reminder needs no loading: the task list is core.
#[tokio::test]
async fn a_reminder_reaches_the_task_list_at_once() {
    let (host, model) = host_with(vec![
        calls(
            builtins::ADD_TODO,
            json!({ "title": "Call Ana", "remind_at": "17:00" }),
        ),
        says("Done."),
    ]);
    run(
        &host,
        &request("Remind me today at 17:00 to call Ana", ApprovalMode::Ask),
    )
    .await
    .unwrap();
    assert!(names(&model.requests()[0])
        .iter()
        .any(|n| n == builtins::ADD_TODO));
}

/// A model that calls a waiting tool by name, without loading it first, still gets it run: the
/// engine runs what was offered, not only what went out.
#[tokio::test]
async fn a_waiting_tool_called_by_name_still_runs() {
    let (host, _) = host_with(vec![calls(builtins::USAGE_STATS, json!({})), says("Done.")]);
    run(&host, &request("Usage?", ApprovalMode::Ask))
        .await
        .unwrap();
    let ends: Vec<bool> = host
        .events()
        .into_iter()
        .filter_map(|e| match e {
            ChatEvent::ToolEnd { is_error, .. } => Some(is_error),
            _ => None,
        })
        .collect();
    assert_eq!(ends, [false], "ran without an error");
}

/// Answer widgets (change `answer-widgets-core`): `show` goes out with a plain "Olá", costs at
/// most 250 tokens of the request, and nothing at all once "Widgets in answers" is off. The
/// system prompt is the same either way: the catalogue lives in the tool's description.
#[tokio::test]
async fn widgets_cost_a_lean_request_under_250_tokens_and_nothing_when_off() {
    let (on, on_model) = host_with(vec![says("Olá!")]);
    run(&on, &request("Olá", ApprovalMode::Ask)).await.unwrap();
    let (off, off_model) = host_with(vec![
        calls(builtins::SHOW, json!({"kind":"timer","seconds":60})),
        says("Olá!"),
    ]);
    let dir = off
        .dir
        .path()
        .join("accounts")
        .join(crate::chat::LOCAL_ACCOUNT);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("settings.json"), r#"{"answer_widgets_off": true}"#).unwrap();
    run(&off, &request("Olá", ApprovalMode::Ask)).await.unwrap();
    assert!(off.events().iter().any(|e| matches!(
        e,
        ChatEvent::ToolEnd {
            is_error: true,
            widget: None,
            ..
        }
    )));
    let (with, without) = (&on_model.requests()[0], &off_model.requests()[0]);
    assert!(names(with).iter().any(|n| n == builtins::SHOW));
    assert!(!names(without).iter().any(|n| n == builtins::SHOW));
    let history = |r: &CompletionRequest| serde_json::to_string(&r.chat_history).unwrap();
    assert_eq!(
        history(with),
        history(without),
        "the system prompt does not change"
    );
    let ((tools_on, whole_on), (tools_off, whole_off)) = (sizes(with), sizes(without));
    println!(
        "widgets: ~{tools_on} vs ~{tools_off} tool tokens, ~{whole_on} vs ~{whole_off} request tokens (+{})",
        whole_on - whole_off
    );
    assert!(
        whole_on - whole_off <= 250,
        "show adds {} tokens",
        whole_on - whole_off
    );
}

#[tokio::test]
async fn only_three_timer_results_confirm_the_saved_start_before_the_answer() {
    use rig_core::test_utils::MockStreamEvent;
    let mut batch = Vec::new();
    for id in ["one", "two", "three", "four"] {
        batch.push(MockStreamEvent::tool_call(
            id,
            builtins::SHOW,
            json!({"kind":"timer","seconds":60}),
        ));
    }
    batch.push(super::turn_tests::end());
    let (mut host, _) = host_with(vec![batch, says("Done.")]);
    Arc::get_mut(&mut host).unwrap().on_emit = Some(|host, event| {
        if let ChatEvent::ToolEnd {
            conversation_id,
            widget: Some(record),
            ..
        } = event
        {
            let saved = store::load_conversation(host.dir.path(), conversation_id).unwrap();
            assert!(saved.widgets.contains(record), "confirmation preceded save");
        }
    });
    run(&host, &request("Four timers", ApprovalMode::Ask))
        .await
        .unwrap();
    let saved = store::load_conversation(host.dir.path(), "chat-1").unwrap();
    assert_eq!(saved.widgets.len(), 3);
    let mut ends = 0;
    for e in host.events() {
        match e {
            ChatEvent::ToolEnd {
                call_id,
                widget,
                is_error,
                ..
            } => {
                ends += 1;
                assert_eq!(is_error, call_id == "four");
                assert_eq!(
                    widget.map(|w| w.at),
                    saved
                        .widgets
                        .iter()
                        .find(|w| w.call_id == call_id)
                        .map(|w| w.at)
                );
            }
            ChatEvent::Text { .. } => assert_eq!(ends, 4),
            _ => {}
        }
    }
    assert_eq!(ends, 4);
}

#[tokio::test]
async fn a_timer_reusing_a_removed_call_id_starts_fresh() {
    let timer = || calls(builtins::SHOW, json!({"kind":"timer","seconds":60}));
    let (host, _) = host_with(vec![timer(), says("Done."), timer(), says("Again.")]);
    // Keep the background title request from consuming the second scripted turn.
    let mut chat = store::Conversation::new("chat-1".into(), None, None);
    chat.title = "Timers".into();
    store::save_conversation(host.dir.path(), &chat).unwrap();
    run(&host, &request("New timer", ApprovalMode::Ask))
        .await
        .unwrap();
    let old = store::load_conversation(host.dir.path(), "chat-1")
        .unwrap()
        .widgets[0]
        .at;
    crate::chat::widgets::set_state(
        host.dir.path(),
        "chat-1",
        "call-1",
        json!({"status":"paused","leftMs":1000}),
    )
    .unwrap();
    run(&host, &request("", ApprovalMode::Ask)).await.unwrap();
    let saved = store::load_conversation(host.dir.path(), "chat-1").unwrap();
    assert_eq!(saved.widgets.len(), 1);
    assert_eq!(saved.widgets[0].call_id, "call-1");
    assert_ne!(saved.widgets[0].at, old);
    assert_eq!(saved.widgets[0].state, None);
}
