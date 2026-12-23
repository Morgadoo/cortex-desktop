//! An agent's turn stops at what is left of its monthly budget (change `agent-computer-ux`): a
//! model nobody prices is counted at the conservative estimate, so even an unpriced gateway
//! model cannot spend past the cap, and the next turn is refused.

use std::sync::Arc;

use rig_core::completion::Usage;
use rig_core::test_utils::{mock_final, MockCompletionModel, MockStreamEvent};
use serde_json::json;

use super::turn_tests::{request, run, saved, says, silence};
use super::*;
use crate::chat::host::testing::TestHost;
use crate::chat::search;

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
async fn interactive_cost_notices_continue_until_the_answer() {
    let (host, model) = task_with_cap(140, vec![dear_call(), dear_call(), says("Finished.")]);
    run(&host, &request("Work", ApprovalMode::Auto))
        .await
        .unwrap();
    let saved = store::load_conversation(host.dir.path(), "chat-1").unwrap();
    assert!(saved.limit_stop.is_none());
    assert_eq!(model.requests().len(), 3);
    assert_eq!(
        crate::chat::context::message_text(saved.messages.last().unwrap()),
        "Finished."
    );
    let shown = notices(&host);
    assert_eq!(shown.len(), 2);
    assert!(shown[0].contains("$1.40 (spent $1.50)") && shown[0].contains("Esc"));
    assert!(shown[1].contains("$2.80 (spent $3.00)"));
    assert_eq!(saved.notices.len(), 2);
}

#[tokio::test]
async fn routines_keep_the_hard_stop() {
    for mode in [ApprovalMode::Unattended, ApprovalMode::Autonomous] {
        let (host, model) = task_with_cap(100, vec![dear_call(), says("unreachable")]);
        run(&host, &request("Work", mode)).await.unwrap();
        let saved = store::load_conversation(host.dir.path(), "chat-1").unwrap();
        assert_eq!(saved.limit_stop.unwrap().limit, store::TurnLimit::Cost);
        assert_eq!(model.requests().len(), 1);
    }
}

#[tokio::test]
async fn warnings_keep_tools_until_the_fifth_interval() {
    let mut turns: Vec<_> = (0..49)
        .map(|i| {
            call_costing(
                10,
                builtins::UPDATE_PLAN,
                json!({"steps": [format!("Step {i}")]}),
            )
        })
        .collect();
    turns.push(says("Summary."));
    let (host, model) = task_with_cap(0, turns);
    let dir = host.dir.path();
    let mut settings = crate::chat::code::load_settings(dir);
    settings.turn_limits.max_steps = 10;
    crate::chat::code::save_settings(dir, settings).unwrap();
    run(&host, &request("Work", ApprovalMode::Auto))
        .await
        .unwrap();
    let saved = store::load_conversation(dir, "chat-1").unwrap();
    assert_eq!(saved.limit_stop.unwrap().limit, store::TurnLimit::Steps);
    assert_eq!(model.requests().len(), 50);
    assert!(!model.requests()[9].tools.is_empty());
    assert!(model.requests()[49].tools.is_empty());
    assert_eq!(
        notices(&host)
            .iter()
            .filter(|s| s.contains("steps. Still working"))
            .count(),
        4
    );
}

#[tokio::test]
async fn a_cost_stop_can_resume_with_a_fresh_budget() {
    let host = Arc::new(TestHost::new());
    let model =
        MockCompletionModel::from_stream_turns(vec![dear_call(), dear_call(), says("Finished.")]);
    host.model(MODEL, model.clone().erase());
    let dir = host.dir.path();
    let mut chat = Conversation::new("chat-1".into(), None, Some(MODEL.into()));
    chat.code_task_id = Some("task".into());
    store::save_conversation(dir, &chat).unwrap();
    let mut settings = crate::chat::code::TaskSettings::default();
    settings.turn_limits.max_cost_cents = 100;
    settings.turn_limits.on_limit = crate::chat::code::OnLimit::Stop;
    crate::chat::code::save_settings(dir, settings).unwrap();
    run(&host, &request("Keep working", ApprovalMode::Auto))
        .await
        .unwrap();
    let saved = store::load_conversation(dir, "chat-1").unwrap();
    let stop = saved.limit_stop.unwrap();
    assert_eq!(stop.limit, store::TurnLimit::Cost);
    assert_eq!(stop.at, store::view(&saved).turns.last().unwrap().index);
    assert!(saved
        .notices
        .iter()
        .any(|(_, text)| text.contains("$1.00; spent $1.50")));
    // The stop is not a paid answer: no call after the money ran out.
    assert_eq!(model.requests().len(), 1);
    assert!(store::view(&saved).turns.last().is_some());
    // F28: Continue reads the current settings, even when the previous cap is now off.
    let mut current = crate::chat::code::load_settings(dir);
    current.turn_limits.max_cost_cents = 0;
    crate::chat::code::save_settings(dir, current).unwrap();
    let mut resume = request("", ApprovalMode::Auto);
    resume.resume = true;
    resume.stop_key = stop_key(&saved);
    assert!(!resume_limits(dir, &saved).unwrap().contains("$1.00"));
    run(&host, &resume).await.unwrap();
    assert_eq!(model.requests().len(), 3);
    assert!(store::load_conversation(dir, "chat-1")
        .unwrap()
        .limit_stop
        .is_none());
    assert!(!model.requests()[1].tools.is_empty());
    assert!(begin_send(&host.state, dir, &resume).is_err());
    assert!(!host.state.is_running("chat-1"));
}

#[tokio::test]
async fn concurrent_continue_requests_admit_one_attempt_and_a_retry_cannot_take_the_next_stop() {
    let (host, model) = task_with_cap(100, vec![dear_call(), dear_call(), says("Done.")]);
    let dir = host.dir.path();
    let mut settings = crate::chat::code::load_settings(dir);
    settings.turn_limits.on_limit = crate::chat::code::OnLimit::Stop;
    settings.turn_limits.max_steps = 30;
    crate::chat::code::save_settings(dir, settings).unwrap();
    run(&host, &request("Keep working", ApprovalMode::Auto))
        .await
        .unwrap();
    let saved = store::load_conversation(dir, "chat-1").unwrap();
    let preview = resume_limits(dir, &saved).unwrap();
    assert!(
        preview.contains("30 steps") && preview.contains("$1.00"),
        "{preview}"
    );
    let mut resume = request("", ApprovalMode::Auto);
    resume.resume = true;
    resume.stop_key = stop_key(&saved);
    let barrier = std::sync::Barrier::new(2);
    let race = || {
        barrier.wait();
        begin_send(&host.state, dir, &resume)
    };
    let (a, b) = std::thread::scope(|s| {
        let other = s.spawn(race);
        (race(), other.join().unwrap())
    });
    assert_ne!(a.is_ok(), b.is_ok());
    let engine: Arc<dyn Host> = host.clone();
    turn(&engine, &resume, a.or(b).unwrap()).await.unwrap();
    host.state.finish("chat-1");
    let next = store::load_conversation(dir, "chat-1").unwrap();
    assert_eq!(next.code_task_id, saved.code_task_id);
    assert_eq!(
        store::view(&next)
            .turns
            .iter()
            .filter(|t| t.role == "user")
            .count(),
        1
    );
    assert!(begin_send(&host.state, dir, &resume).is_err());
    assert_eq!(model.requests().len(), 2);
    resume.stop_key = stop_key(&next);
    assert!(resume.stop_key.is_some());
    run(&host, &resume).await.unwrap();
    assert_eq!(model.requests().len(), 3);
}

#[tokio::test]
async fn a_run_stops_at_the_agents_monthly_budget() {
    let host = Arc::new(TestHost::new());
    let model = MockCompletionModel::from_stream_turns(vec![dear_call(), dear_call()]);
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
    assert_eq!(model.requests().len(), 1, "no call starts after the cap");
    let saved = store::load_conversation(d, "chat-1").unwrap();
    let last = crate::chat::context::message_text(saved.messages.last().unwrap());
    assert!(
        last.contains("budget ran out"),
        "a fixed answer says why: {last}"
    );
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
    assert!(
        notice.contains("$1.00") && notice.contains("$1.50"),
        "{notice}"
    );
    assert_eq!(limits::stop_key(&saved), None);
    assert_eq!(
        host.events()
            .iter()
            .filter(|e| matches!(e, ChatEvent::Notice { text, .. } if text == notice))
            .count(),
        1
    );
    // The next turn is refused.
    let mut resume = request("", ApprovalMode::Auto);
    resume.resume = true;
    resume.stop_key = Some("stale".into());
    assert!(begin_send(&host.state, d, &resume).is_err());
    assert_eq!(model.requests().len(), 1);
    let again = run(&host, &request("More", ApprovalMode::Auto)).await;
    assert!(again.is_err_and(|e| e.contains("monthly budget")));
    agent.monthly_budget = Some(10.0);
    crate::chat::agents::save(d, agent).unwrap();
    let reopened = store::load_conversation(d, "chat-1").unwrap();
    assert_eq!(&reopened.notices.last().unwrap().1, notice);
    assert_eq!(model.requests().len(), 1);
}

#[tokio::test]
async fn a_priced_monthly_stop_keeps_the_remaining_allowance_and_this_turns_cost() {
    let host = Arc::new(TestHost::new());
    let model = MockCompletionModel::from_stream_turns(vec![dear_call(), says("unreachable")]);
    host.model(MODEL, model.clone().erase());
    let d = host.dir.path();
    let price = crate::chat::pricing::ModelPrice {
        input: 12.5,
        ..Default::default()
    };
    crate::chat::pricing::set(d, MODEL, Some(price)).unwrap();
    let mut agent = crate::chat::agents::templates().remove(0);
    agent.id = "priced".into();
    agent.tools = Vec::new();
    agent.monthly_budget = Some(10.0);
    crate::chat::agents::save(d, agent.clone()).unwrap();
    let mut chat = Conversation::new("chat-1".into(), None, Some(MODEL.into()));
    chat.agent_id = Some(agent.id.clone());
    chat.usage.cost = 9.0;
    store::save_conversation(d, &chat).unwrap();
    run(&host, &request("Review", ApprovalMode::Auto))
        .await
        .unwrap();
    agent.monthly_budget = Some(20.0);
    crate::chat::agents::save(d, agent).unwrap();
    let reopened = store::load_conversation(d, "chat-1").unwrap();
    assert_eq!(
        reopened.limit_stop.unwrap().limit,
        store::TurnLimit::Monthly
    );
    assert_eq!(reopened.usage.cost, 10.25);
    let notice = &reopened.notices.last().unwrap().1;
    assert!(
        notice.contains("$1.00") && notice.contains("$1.25"),
        "{notice}"
    );
    assert!(!notice.contains("estimate"));
    assert_eq!(model.requests().len(), 1);
}

/// A tool call priced at the estimate's fixed rate: USD 15 a million input tokens.
fn call_costing(tokens: u64, name: &str, arguments: serde_json::Value) -> Vec<MockStreamEvent> {
    let mut usage = Usage::new();
    usage.input_tokens = Some(tokens);
    usage.output_tokens = Some(0);
    vec![
        MockStreamEvent::tool_call("call-1", name, arguments),
        MockStreamEvent::FinalResponse(mock_final(usage)),
    ]
}

/// A code task's chat with a cost cap of `cents`, served `turns`.
fn task_with_cap(
    cents: u32,
    turns: Vec<Vec<MockStreamEvent>>,
) -> (Arc<TestHost>, MockCompletionModel) {
    let host = Arc::new(TestHost::new());
    let model = MockCompletionModel::from_stream_turns(turns);
    host.model(MODEL, model.clone().erase());
    let dir = host.dir.path();
    let mut chat = Conversation::new("chat-1".into(), None, Some(MODEL.into()));
    chat.code_task_id = Some("task".into());
    store::save_conversation(dir, &chat).unwrap();
    let mut settings = crate::chat::code::TaskSettings::default();
    settings.turn_limits.max_cost_cents = cents;
    crate::chat::code::save_settings(dir, settings).unwrap();
    (host, model)
}

fn notices(host: &TestHost) -> Vec<String> {
    host.events()
        .into_iter()
        .filter_map(|e| match e {
            ChatEvent::Notice { text, .. } => Some(text),
            _ => None,
        })
        .collect()
}

/// A finished step that cost nothing, then a reply of `tokens` tokens that breaks off.
fn broken_reply(tokens: usize) -> Vec<Vec<MockStreamEvent>> {
    let words = MockStreamEvent::text("word".repeat(tokens));
    let step = call_costing(0, builtins::UPDATE_PLAN, json!({ "steps": [] }));
    vec![step, [vec![words], silence()].concat()]
}

/// The service charges for what arrived before it broke off, whatever it reported.
#[tokio::test(start_paused = true)]
async fn a_reply_that_broke_off_is_counted_as_an_estimate() {
    let turns = || [broken_reply(100_000), vec![says("Finished.")]].concat();
    let work = request("Work", ApprovalMode::Auto);
    // At the high price of a model nobody prices: $75 a million tokens written.
    let (host, _) = task_with_cap(100_000, turns());
    run(&host, &work).await.unwrap();
    let usage = saved(&host).usage;
    assert!((7.5..7.7).contains(&usage.estimated_cost), "{usage:?}");
    assert_eq!((usage.cost, usage.broken_cost), (0.0, 0.0));
    // The window, and a batch of sub-agents, hear of it before the next answer.
    let told = host.events().into_iter().find_map(|e| match e {
        ChatEvent::Usage { usage, .. } if usage.estimated_cost > 0.0 => Some(usage),
        _ => None,
    });
    assert_eq!(told.map(|u| u.output_tokens), Some(0), "none was reported");
    // At the model's own price, where it has one.
    let (host, _) = task_with_cap(100_000, turns());
    let price = |input, output| crate::chat::pricing::ModelPrice {
        input,
        output,
        cache_read: None,
    };
    crate::chat::pricing::set(host.dir.path(), MODEL, Some(price(3.0, 15.0))).unwrap();
    run(&host, &work).await.unwrap();
    let usage = saved(&host).usage;
    assert!((1.5..1.55).contains(&usage.broken_cost), "{usage:?}");
    assert_eq!(usage.unpriced(), 0.0);
}

/// A program half written is most of what such a reply cost, and counting its lines for the window
/// must not take it out of the estimate.
#[tokio::test(start_paused = true)]
async fn a_call_that_broke_off_while_written_is_counted_too() {
    let half = MockStreamEvent::tool_call_arguments_delta("call-2", "word".repeat(100_000));
    let name = MockStreamEvent::tool_call_name_delta("call-2", builtins::UPDATE_PLAN);
    let step = call_costing(0, builtins::UPDATE_PLAN, json!({ "steps": [] }));
    let broken = [vec![name, half], silence()].concat();
    let (host, _) = task_with_cap(100_000, vec![step, broken, says("Finished.")]);
    run(&host, &request("Work", ApprovalMode::Auto))
        .await
        .unwrap();
    let usage = saved(&host).usage;
    assert!((7.5..7.7).contains(&usage.estimated_cost), "{usage:?}");
}

#[tokio::test(start_paused = true)]
async fn a_reply_that_broke_off_counts_towards_the_limit() {
    let turns = || [broken_reply(20_000), vec![says("Finished.")]].concat();
    // $1.50 written, under a limit of $1.
    let (host, model) = task_with_cap(100, turns());
    run(&host, &request("Work", ApprovalMode::Unattended))
        .await
        .unwrap();
    let chat = saved(&host);
    assert_eq!(chat.limit_stop.unwrap().limit, store::TurnLimit::Cost);
    assert_eq!(model.requests().len(), 2, "it was not paid for again");
    let said = crate::chat::context::message_text(chat.messages.last().unwrap());
    assert!(said.contains("budget ran out"), "{said}");
    // Where the limit only warns, the work goes on.
    let (host, model) = task_with_cap(100, turns());
    run(&host, &request("Work", ApprovalMode::Auto))
        .await
        .unwrap();
    assert!(saved(&host).limit_stop.is_none());
    assert_eq!(model.requests().len(), 3);
}

#[tokio::test]
async fn a_batch_with_no_money_left_also_stops_the_parent() {
    let delegate = json!({ "tasks": [
        { "title": "Read the parser", "instructions": "Read it." },
        { "title": "Read the printer", "instructions": "Read it." },
    ] });
    let (host, model) = task_with_cap(
        20,
        vec![
            call_costing(20_000, builtins::DELEGATE, delegate),
            says("unreachable"),
        ],
    );
    run(&host, &request("Read both", ApprovalMode::Auto))
        .await
        .unwrap();
    assert_eq!(model.requests().len(), 1);
    let saved = store::load_conversation(host.dir.path(), "chat-1").unwrap();
    assert_eq!(saved.limit_stop.unwrap().limit, store::TurnLimit::Cost);
}

/// The web search of `host`'s chats is a SearXNG on this computer, with one answer for everything.
async fn answer_searches(host: &TestHost) {
    let answer = json!({ "results": [
        { "title": "Parsers", "url": "https://example.org/parsers", "content": "About parsers." },
    ] });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let settings = search::SearchSettings {
        engine: "searxng".into(),
        base_url: format!("http://{}", listener.local_addr().unwrap()),
        ..Default::default()
    };
    search::save_settings(host.dir.path(), &settings).unwrap();
    let site = axum::Router::new().route(
        "/search",
        axum::routing::get(move || async move { axum::Json(answer) }),
    );
    tokio::spawn(async move { axum::serve(listener, site).await.unwrap() });
}

/// F10 again, with fixed prices and two workers (change `shared-turn-budget`): the workers draw
/// on what the parent has left, the parent's total grows live as each of their calls completes,
/// no call starts once the money is gone (the overshoot is at most the calls in flight, one per
/// worker), and the stop is not a paid answer.
#[tokio::test]
async fn parallel_workers_share_the_parents_budget() {
    let delegate = json!({ "tasks": [
        { "title": "Read the parser", "instructions": "Read it." },
        { "title": "Read the printer", "instructions": "Read it." },
    ] });
    // The parent delegates for $0.30 of its $1.00, so the workers share $0.70.
    let mut turns = vec![call_costing(20_000, builtins::DELEGATE, delegate)];
    // Every worker call costs $0.30; more are served than a worker may make.
    for i in 0..20 {
        turns.push(call_costing(
            20_000,
            builtins::WEB_SEARCH,
            json!({ "query": format!("q{i}") }),
        ));
    }
    let (host, model) = task_with_cap(100, turns);
    answer_searches(&host).await;
    run(&host, &request("Read both", ApprovalMode::Auto))
        .await
        .unwrap();

    let sent = model.requests().len();
    let saved = store::load_conversation(host.dir.path(), "chat-1").unwrap();
    let spent = saved.usage.charged();
    // One call per worker may be in flight when the sum reaches what was left.
    assert!(
        spent > 1.0 && spent <= 1.0 + 2.0 * 0.30 + 1e-9,
        "spent {spent}"
    );
    assert!(sent <= 1 + 4, "{sent} calls: none after the money ran out");
    assert!(
        (spent - 0.30 * sent as f64).abs() < 1e-9,
        "every call counted once"
    );
    // Both workers stopped, and so did the parent, with no paid answer.
    let failed: Vec<usize> = host
        .events()
        .iter()
        .filter_map(|e| match e {
            ChatEvent::Subagent { index, status, .. }
                if *status == crate::chat::events::RunStatus::Failed =>
            {
                Some(*index)
            }
            _ => None,
        })
        .collect();
    assert!(failed.contains(&0) && failed.contains(&1), "{failed:?}");
    assert_eq!(
        saved.limit_stop.map(|s| s.limit),
        Some(store::TurnLimit::Cost)
    );
    let last = crate::chat::context::message_text(saved.messages.last().unwrap());
    assert!(last.contains("budget ran out"), "{last}");
    let notice = &saved.notices.last().unwrap().1;
    let real = format!("spent ${spent:.2}");
    assert!(
        notice.contains("$1.00") && notice.contains(&real),
        "{notice}"
    );
    // The parent's total grew as the workers spent, before the batch ended.
    let live: Vec<f64> = host
        .events()
        .iter()
        .filter_map(|e| match e {
            ChatEvent::Usage {
                conversation_id,
                usage,
                ..
            } if conversation_id == "chat-1" => Some(usage.charged()),
            _ => None,
        })
        .collect();
    assert!(
        live.iter().any(|c| *c > 0.31 && *c < spent - 0.01),
        "{live:?}"
    );
}

/// One notice the first time the turn passes 80% of its cost cap, and no more after it.
#[tokio::test]
async fn a_turn_warns_once_at_80_percent() {
    let plan = || json!({ "steps": [] });
    let (host, model) = task_with_cap(
        100,
        vec![
            call_costing(30_000, builtins::UPDATE_PLAN, plan()),
            call_costing(30_000, builtins::UPDATE_PLAN, plan()),
            call_costing(1_000, builtins::UPDATE_PLAN, plan()),
            says("Done."),
        ],
    );
    run(&host, &request("Work", ApprovalMode::Auto))
        .await
        .unwrap();
    assert_eq!(model.requests().len(), 4);
    let shown = notices(&host);
    assert_eq!(shown.len(), 1, "{shown:?}");
    assert!(shown[0].contains("80%") && shown[0].contains("$0.90 of $1.00"));
    let saved = store::load_conversation(host.dir.path(), "chat-1").unwrap();
    assert_eq!(saved.notices.len(), 1);
    assert!(saved.limit_stop.is_none());
}

/// A turn well under its cap is as it was: no notice, no stop, the model's own answer.
#[tokio::test]
async fn a_turn_under_budget_is_unchanged() {
    let (host, model) = task_with_cap(
        100,
        vec![
            call_costing(10_000, builtins::UPDATE_PLAN, json!({ "steps": [] })),
            says("Done."),
        ],
    );
    run(&host, &request("Work", ApprovalMode::Auto))
        .await
        .unwrap();
    assert_eq!(model.requests().len(), 2);
    assert!(notices(&host).is_empty());
    let saved = store::load_conversation(host.dir.path(), "chat-1").unwrap();
    assert!(saved.limit_stop.is_none() && saved.notices.is_empty());
    assert_eq!(
        crate::chat::context::message_text(saved.messages.last().unwrap()),
        "Done."
    );
}
