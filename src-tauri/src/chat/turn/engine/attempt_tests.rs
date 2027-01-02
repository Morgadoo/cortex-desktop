//! What a turn leaves in the traces of its model calls: each attempt by itself, what came between
//! them, and every cost that its chat counts.

use std::sync::Arc;
use std::time::Duration;

use rig_core::completion::{CompletionRequest, Usage};
use rig_core::driver::{Exchange, Model, Opening, Transport};
use rig_core::test_utils::{
    mock_final, MockCompletionModel, MockRuntime, MockScript, MockStreamEvent, MockTurn,
};
use rig_core::wire::Wire;
use serde_json::json;

use super::steps::Attempt;
use super::turn_tests::{calls, host_with, refused, request, run, saved, says, silence, BACKUP};
use super::*;
use crate::chat::host::testing::TestHost;
use crate::chat::traces::{self, AttemptRow, RunDetail, RunFilter};

const MODEL: &str = "mock/main";

/// The traced runs: those that nothing started first, and then the workers'.
fn traced(host: &TestHost) -> Vec<RunDetail> {
    let dir = host.dir.path();
    let filter = RunFilter {
        limit: 20,
        ..RunFilter::default()
    };
    let mut runs: Vec<RunDetail> = traces::runs(dir, &filter)
        .iter()
        .map(|r| traces::run_detail(dir, &r.id).unwrap())
        .collect();
    runs.sort_by_key(|r| r.run.parent.is_some());
    runs
}

fn ended(row: &AttemptRow) -> (&str, Option<&str>, Option<i64>) {
    let outcome = row.outcome.as_deref().unwrap();
    (outcome, row.error.as_deref(), row.wait_before_ms)
}

#[tokio::test(start_paused = true)]
async fn each_attempt_is_recorded_without_the_wait_before_it() {
    let (host, _) = host_with(vec![silence(), refused(429), says("Done.")]);
    run(&host, &request("Work", ApprovalMode::Ask))
        .await
        .unwrap();
    let runs = traced(&host);
    let attempts: Vec<_> = runs[0].model_calls.iter().map(ended).collect();
    let expected = [
        ("failed", Some("unreachable"), Some(0)),
        ("failed", Some("busy"), Some(2000)),
        ("ok", None, Some(4000)),
    ];
    assert_eq!(attempts, expected);
    // On a paused clock a model takes no time: none of the six seconds may be its.
    assert!(runs[0].model_calls.iter().all(|a| a.millis == 0));
    let firsts: Vec<_> = runs[0].model_calls.iter().map(|a| a.first_ms).collect();
    assert_eq!(firsts, [None, None, Some(0)]);
    assert_eq!(runs[0].run.retry_ms, Some(6000));
    assert!(runs[0].run.millis >= Some(6000));
    // Nobody said how many tokens it took: that is not zero tokens.
    assert!(runs[0].model_calls.iter().all(|a| a.counted.is_none()));
}

#[tokio::test(start_paused = true)]
async fn the_backup_s_attempt_is_its_own() {
    let (host, _) = host_with(vec![silence(), silence(), silence()]);
    let second = MockCompletionModel::from_stream_turns(vec![says("From the backup.")]);
    host.model(BACKUP, second.erase());
    let file = providers::ProvidersFile {
        backup_model: Some(BACKUP.into()),
        ..Default::default()
    };
    providers::save(host.dir.path(), &file).unwrap();
    run(&host, &request("Work", ApprovalMode::Ask))
        .await
        .unwrap();
    let runs = traced(&host);
    let models: Vec<_> = runs[0]
        .model_calls
        .iter()
        .map(|a| a.model.as_str())
        .collect();
    assert_eq!(models, [MODEL, MODEL, MODEL, BACKUP]);
    assert_eq!(ended(&runs[0].model_calls[3]), ("ok", None, Some(0)));
}

#[tokio::test(start_paused = true)]
async fn an_attempt_that_is_dropped_was_stopped() {
    let dir = tempfile::tempdir().unwrap();
    traces::start_run(dir.path(), "r1", "chat-1", None, MODEL);
    let mut attempt = Attempt::begin(dir.path(), ("r1", 0), MODEL, None);
    tokio::time::advance(Duration::from_millis(700)).await;
    attempt.piece(tokio::time::Instant::now());
    tokio::time::advance(Duration::from_millis(300)).await;
    attempt.piece(tokio::time::Instant::now());
    drop(attempt);
    let rows = traces::run_detail(dir.path(), "r1").unwrap().model_calls;
    assert_eq!(rows.len(), 1);
    assert_eq!(ended(&rows[0]), ("stopped", None, Some(0)));
    assert_eq!((rows[0].millis, rows[0].first_ms), (1000, Some(700)));
    assert_eq!(rows[0].counted, None);
    let usage = traces::usage(dir.path(), Utc::now() - chrono::Duration::days(1));
    let model = &usage.models[0];
    assert_eq!((model.calls, model.failures, model.stopped), (0, 0, 1));
}

/// The wait that the person ended is time of the service too, and no attempt followed it.
#[tokio::test(start_paused = true)]
async fn a_wait_that_was_stopped_is_counted_as_far_as_it_went() {
    let plan = json!({ "steps": [{ "text": "Read", "status": "done" }] });
    let work = calls(builtins::UPDATE_PLAN, plan);
    let (host, _) = host_with(vec![work, silence(), silence(), silence()]);
    let long = |e: &ChatEvent| matches!(e, ChatEvent::Retrying { since: Some(_), .. });
    let stop = async {
        while !host.events().iter().any(long) {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        tokio::time::sleep(Duration::from_secs(3)).await;
        assert!(host.state.cancel("chat-1"));
    };
    let ask = request("Build it", ApprovalMode::Ask);
    let (outcome, ()) = tokio::join!(run(&host, &ask), stop);
    assert_eq!(outcome, Ok(true));
    let run = &traced(&host)[0];
    assert_eq!(run.run.outcome.as_deref(), Some("cancelled"));
    // 2 and 4 seconds before the long wait, and 3 of its 8.
    let waited = run.run.retry_ms.unwrap();
    assert!((9_000..9_100).contains(&waited), "{waited}");
    assert_eq!(run.model_calls.len(), 4);
}

fn spent() -> Usage {
    let mut usage = Usage::new();
    usage.input_tokens = Some(10_000);
    usage.output_tokens = Some(1_000);
    usage
}

fn costing(mut turn: Vec<MockStreamEvent>) -> Vec<MockStreamEvent> {
    turn.pop();
    turn.push(MockStreamEvent::FinalResponse(mock_final(spent())));
    turn
}

/// A chat whose context is full, so that it is summarized before the next request.
fn full() -> Conversation {
    let mut chat = Conversation::new("chat-1".into(), None, Some(MODEL.into()));
    for i in 0..3 {
        chat.messages.push(Message::user(format!("question {i}")));
        chat.messages
            .push(Message::assistant(format!("answer {i}")));
    }
    chat.usage.context_tokens = 5_000_000;
    chat
}

/// Has `chat` summarized by a model that writes `text`, as part of the run `id`.
async fn summarized(host: &TestHost, chat: &mut Conversation, id: &str, text: &str) -> Compaction {
    let dir = host.dir.path();
    let writer = MockCompletionModel::from_turns([MockTurn::text(text).with_usage(spent())]);
    let model = writer.clone().erase();
    traces::start_run(dir, id, "chat-1", None, MODEL);
    let ask = request("And now?", ApprovalMode::Auto);
    let model = (&model, MODEL, (id, 0));
    let done = compact_if_needed(host, model, chat, 128_000, dir, &ask, 0).await;
    assert_eq!(writer.requests().len(), 1);
    done
}

/// Every place where a chat's cost grows: a summary, and a turn with a reply that broke off, a
/// worker, a step and a question beside the chat.
#[tokio::test(start_paused = true)]
async fn the_traces_hold_every_cost_that_the_chat_counts() {
    for priced in [true, false] {
        let words = MockStreamEvent::text("word".repeat(2_000));
        let broken = [vec![words], silence()].concat();
        let brief = json!({ "tasks": [{ "title": "Date", "instructions": "Look it up." }] });
        let written = "I go on:[called tool canvas with {\"id\":\"a\"}]";
        let report = "The release is planned for March, according to the project's own roadmap.";
        let (host, model) = host_with(vec![
            // A reply that broke off is started again only with work done.
            costing(calls(builtins::UPDATE_PLAN, json!({ "steps": [] }))),
            broken,
            costing(calls(builtins::DELEGATE, brief)),
            costing(says(report)),
            costing(says(written)),
            costing(says(
                "It ships in March, as the roadmap of the project says.",
            )),
        ]);
        let dir = host.dir.path();
        if priced {
            let price = crate::chat::pricing::ModelPrice {
                input: 3.0,
                output: 15.0,
                cache_read: None,
            };
            crate::chat::pricing::set(dir, MODEL, Some(price)).unwrap();
        }
        let mut chat = full();
        let done = summarized(&host, &mut chat, "summary", "They spoke of the release.").await;
        assert_eq!(done, Compaction::Done);
        let mut ask = request("When is it out?", ApprovalMode::Auto);
        ask.max_steps = Some(3);
        run(&host, &ask).await.unwrap();
        assert_eq!(model.requests().len(), 6);

        let runs = traced(&host);
        assert_eq!(runs.len(), 3);
        let of = |id: &str| runs.iter().find(|r| r.run.id == id).unwrap();
        assert_eq!(ended(&of("summary").model_calls[0]), ("ok", None, Some(0)));
        let (turn, worker) = (of(runs[2].run.parent.as_ref().unwrap()), &runs[2]);
        assert_eq!((&turn.run.parent, worker.model_calls.len()), (&None, 1));
        let attempts: Vec<_> = turn.model_calls.iter().map(|a| ended(a).1).collect();
        assert_eq!(attempts, [None, Some("broke_off"), None, None, None]);
        let counted: Vec<_> = turn.model_calls.iter().map(|a| a.counted).collect();
        let (yes, no) = (Some(true), Some(false));
        assert_eq!(counted, [yes, no, yes, yes, yes]);

        let traced = traces::usage(dir, Utc::now() - chrono::Duration::days(1));
        let usage = saved(&host).usage;
        let same = |a: f64, b: f64| assert!((a - b).abs() < 1e-9, "{traced:?} {usage:?}");
        same(traced.cost, usage.cost);
        same(traced.estimate, usage.estimated_cost);
        same(traced.models[0].cost, traced.cost);
        same(traced.models[0].estimate, traced.estimate);
        assert_eq!(
            (usage.cost > 0.0, usage.estimated_cost > 0.0),
            (priced, true)
        );
        let tokens = traced.models[0].input_tokens as u64;
        assert!(
            tokens > usage.input_tokens,
            "with those of the reply that broke off"
        );
    }
}

/// A summary that came back empty was paid for all the same.
#[tokio::test]
async fn an_empty_summary_costs_what_it_cost() {
    let host = TestHost::new();
    let mut chat = full();
    let done = summarized(&host, &mut chat, "summary", " ").await;
    assert_eq!(done, Compaction::Failed);
    assert!(chat.summary.is_none());
    assert_eq!(
        chat.usage.context_tokens, 5_000_000,
        "the chat is as full as it was"
    );
    let traced = traces::usage(host.dir.path(), Utc::now() - chrono::Duration::days(1));
    let cost = chat.usage.estimated_cost;
    assert!(cost > 0.0 && (traced.estimate - cost).abs() < 1e-9);
}

/// In a turn, the summary is an attempt of that turn. This model has no whole reply to give.
#[tokio::test]
async fn a_summary_that_failed_is_in_its_turn() {
    let (host, _) = host_with(vec![says("Hello.")]);
    store::save_conversation(host.dir.path(), &full()).unwrap();
    run(&host, &request("Hi", ApprovalMode::Auto))
        .await
        .unwrap();
    let runs = traced(&host);
    let attempts: Vec<_> = runs[0].model_calls.iter().map(ended).collect();
    let expected = [("failed", Some("failed"), Some(0)), ("ok", None, Some(0))];
    assert_eq!(attempts, expected);
}

/// A service that answers `answers` times and then says nothing at all.
#[derive(Clone)]
struct FallsSilent {
    script: MockRuntime,
    answers: Arc<std::sync::atomic::AtomicUsize>,
}

impl Transport<MockScript> for FallsSilent {
    fn send(
        &self,
        request: CompletionRequest,
        exchange: Exchange,
    ) -> Opening<<MockScript as Wire>::Frame> {
        use std::sync::atomic::Ordering::SeqCst;
        let left = self
            .answers
            .try_update(SeqCst, SeqCst, |n| n.checked_sub(1));
        match left {
            Ok(_) => self.script.send(request, exchange),
            Err(_) => Opening::new(std::future::pending()),
        }
    }
}

fn silent_after(turns: Vec<Vec<MockStreamEvent>>) -> DynModel<Completion> {
    let answers = Arc::new(turns.len().into());
    let script = MockCompletionModel::from_stream_turns(turns);
    let transport = FallsSilent {
        script: script.transport.clone(),
        answers,
    };
    Model::new(script.wire.clone(), transport).erase()
}

/// Cortex gives up on a summary after two minutes. Nobody stopped it: the service failed.
#[tokio::test(start_paused = true)]
async fn a_summary_that_cortex_gives_up_on_has_failed() {
    let host = TestHost::new();
    let dir = host.dir.path();
    let mut chat = full();
    traces::start_run(dir, "r1", "chat-1", None, MODEL);
    let ask = request("And now?", ApprovalMode::Auto);
    let model = (&silent_after(vec![]), MODEL, ("r1", 0));
    let done = compact_if_needed(&host, model, &mut chat, 128_000, dir, &ask, 0).await;
    assert_eq!(done, Compaction::Failed);
    let call = &traces::run_detail(dir, "r1").unwrap().model_calls[0];
    assert_eq!(ended(call), ("failed", Some("timeout"), Some(0)));
    assert_eq!((call.millis, call.counted), (120_000, None));
    let since = Utc::now() - chrono::Duration::days(1);
    let usage = traces::usage(dir, since);
    let model = &usage.models[0];
    assert_eq!((model.calls, model.failures, model.stopped), (1, 1, 0));
    let kinds = traces::failure_kinds(dir, since);
    assert_eq!(kinds, [(MODEL.into(), "timeout".into(), 1)]);
}

/// The same for a question beside the chat; the person's Stop during one is still a stop.
#[tokio::test(start_paused = true)]
async fn a_question_that_cortex_gives_up_on_has_failed_and_a_stopped_one_has_not() {
    for stops in [false, true] {
        let written = "I go on:[called tool canvas with {\"id\":\"a\"}]";
        let plan = calls(builtins::UPDATE_PLAN, json!({ "steps": [] }));
        let host = Arc::new(TestHost::new());
        host.model(MODEL, silent_after(vec![plan, says(written)]));
        let mut ask = request("Go on", ApprovalMode::Auto);
        ask.max_steps = Some(2);
        let stop = async {
            if stops {
                tokio::time::sleep(Duration::from_secs(5)).await;
                assert!(host.state.cancel("chat-1"));
            }
        };
        let (outcome, ()) = tokio::join!(run(&host, &ask), stop);
        outcome.unwrap();
        let runs = traced(&host);
        let last = runs[0].model_calls.last().unwrap();
        let expected = match stops {
            false => ("failed", Some("timeout"), Some(0)),
            true => ("stopped", None, Some(0)),
        };
        assert_eq!(runs[0].model_calls.len(), 3);
        assert_eq!(ended(last), expected);
    }
}
