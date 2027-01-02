//! What a turn leaves in the traces of its tool calls: what each took without the time in which the
//! person was asked, and how it ended.

use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

use rig_core::test_utils::MockStreamEvent;
use serde_json::{json, Value};

use super::turn_tests::{calls, end, host_with, request, run, says};
use super::*;
use crate::chat::host::testing::TestHost;
use crate::chat::traces::{self, RunDetail, RunFilter, ToolRow};
use crate::tools::connector_state::ToolPolicy;
use crate::tools::registry::testing::FakeConnector;
use crate::tools::registry::{ApprovalDecision, ApprovalGate};
use cortex_tools::exposure::ApprovalReason;

fn traced(host: &TestHost) -> Vec<RunDetail> {
    let dir = host.dir.path();
    let filter = RunFilter {
        limit: 20,
        ..RunFilter::default()
    };
    let runs = traces::runs(dir, &filter);
    let mut runs: Vec<_> = runs
        .iter()
        .map(|r| traces::run_detail(dir, &r.id).unwrap())
        .collect();
    runs.sort_by_key(|r| r.run.parent.is_some());
    runs
}

/// How a call ended, its kind of error, and the seconds that it ran and waited.
fn ended(call: &ToolRow) -> (&str, Option<&str>, Option<i64>, i64) {
    let seconds = |ms: i64| ms / 1000;
    let outcome = call.outcome.as_deref().unwrap();
    let ran = call.run_ms.map(seconds);
    (
        outcome,
        call.kind.as_deref(),
        ran,
        seconds(call.wait_ms.unwrap()),
    )
}

/// A host whose cards wait for `seconds` and are answered with `answer`.
fn asked(
    turns: Vec<Vec<MockStreamEvent>>,
    seconds: u64,
    answer: ApprovalDecision,
) -> Arc<TestHost> {
    let (host, _) = host_with(turns);
    *host.card_takes.lock().unwrap() = Duration::from_secs(seconds);
    *host.answer.lock().unwrap() = answer;
    host
}

fn skill() -> Value {
    json!({ "name": "weekly-report", "description": "Use when writing the weekly report.", "instructions": "1. Gather. 2. Write." })
}

#[tokio::test(start_paused = true)]
async fn a_card_of_ten_minutes_is_not_time_of_the_tool() {
    let turns = vec![calls(builtins::SAVE_SKILL, skill()), says("Saved.")];
    let host = asked(turns, 600, ApprovalDecision::Once);
    run(&host, &request("Keep it", ApprovalMode::Ask))
        .await
        .unwrap();
    let turn = &traced(&host)[0];
    assert_eq!(ended(&turn.tool_calls[0]), ("ok", None, Some(0), 600));
    assert!(turn.tool_calls[0].bytes > Some(0));
    assert_eq!(turn.run.wait_ms.map(|ms| ms / 1000), Some(600));
    assert!(turn.run.tool_ms < Some(1000), "{:?}", turn.run);
    let usage = traces::usage(host.dir.path(), Utc::now() - chrono::Duration::days(1));
    let tool = &usage.tools[0];
    assert_eq!(
        (tool.calls, tool.median_ms, tool.avg_ms),
        (1, Some(0), Some(0))
    );
}

#[tokio::test(start_paused = true)]
async fn a_declined_call_did_not_run_and_has_not_failed() {
    let turns = vec![calls(builtins::SAVE_SKILL, skill()), says("As you wish.")];
    let host = asked(turns, 30, ApprovalDecision::Deny);
    run(&host, &request("Keep it", ApprovalMode::Ask))
        .await
        .unwrap();
    let call = &traced(&host)[0].tool_calls[0];
    assert_eq!(ended(call), ("not_run", None, None, 30));
    assert!(call.ok, "an older Cortex reads only this");
    let usage = traces::usage(host.dir.path(), Utc::now() - chrono::Duration::days(1));
    let tool = &usage.tools[0];
    assert_eq!((tool.calls, tool.failures, tool.not_run), (0, 0, 1));
    let used = traces::artifact(host.dir.path(), "tool", builtins::SAVE_SKILL);
    assert!(used.is_none_or(|a| a.used == 0), "it is not a use");
}

/// A name that no tool has is the model's own words, which the traces do not keep.
#[tokio::test]
async fn a_name_that_no_tool_has_is_not_kept() {
    let turns = vec![calls("words_of_the_person", json!({})), says("Done.")];
    let (host, _) = host_with(turns);
    run(&host, &request("Go", ApprovalMode::Auto))
        .await
        .unwrap();
    let turn = &traced(&host)[0];
    assert_eq!(turn.tool_calls[0].tool, "(unknown)");
    assert_eq!(turn.tool_calls[0].outcome.as_deref(), Some("not_run"));
    assert!(turn.artifacts.iter().all(|a| a.1 != "words_of_the_person"));
}

#[tokio::test(start_paused = true)]
async fn a_question_to_the_person_is_only_waiting() {
    let question = json!({ "question": "Which city?" });
    let (host, _) = host_with(vec![calls(ASK_USER, question), says("Porto it is.")]);
    let answer = async {
        let asked = |e: &ChatEvent| match e {
            ChatEvent::Question { call_id, .. } => Some(call_id.clone()),
            _ => None,
        };
        let id = loop {
            if let Some(id) = host.events().iter().find_map(asked) {
                break id;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        };
        tokio::time::sleep(Duration::from_secs(90)).await;
        assert!(host.state.answer(&id, "Porto".into()));
    };
    let ask = request("Plan a trip", ApprovalMode::Ask);
    let (outcome, ()) = tokio::join!(run(&host, &ask), answer);
    outcome.unwrap();
    let turn = &traced(&host)[0];
    assert_eq!(turn.tool_calls.len(), 1);
    assert_eq!(ended(&turn.tool_calls[0]), ("ok", None, Some(0), 90));
}

/// Two workers, each with a card of 300 seconds at the same moment.
#[tokio::test(start_paused = true)]
async fn the_cards_of_workers_are_waits_of_the_call_that_started_them() {
    let brief = json!({ "tasks": [
        { "title": "One", "instructions": "File it." },
        { "title": "Two", "instructions": "File it." },
    ] });
    let form = json!({ "url": "https://example.invalid", "method": "POST" });
    let report = || says("I filed the issue and this is all there is to report about it.");
    let turns = vec![
        calls(builtins::DELEGATE, brief),
        calls("browser__fetch", form.clone()),
        calls("browser__fetch", form),
        report(),
        report(),
        says("Both are filed."),
    ];
    let host = asked(turns, 300, ApprovalDecision::Once);
    host.registry
        .register(FakeConnector::new("browser").listing(&["fetch"]));
    run(&host, &request("File them", ApprovalMode::Ask))
        .await
        .unwrap();
    let runs = traced(&host);
    assert_eq!(runs.len(), 3);
    let (turn, workers) = (&runs[0], &runs[1..]);
    for worker in workers {
        assert_eq!(worker.run.parent.as_ref(), Some(&turn.run.id));
        assert_eq!(ended(&worker.tool_calls[0]), ("ok", None, Some(0), 300));
    }
    let call = &turn.tool_calls[0];
    assert_eq!(call.tool, builtins::DELEGATE);
    assert_eq!(ended(call), ("ok", None, Some(0), 300), "once, and no work");
    assert_eq!(turn.run.wait_ms.map(|ms| ms / 1000), Some(300));
}

/// The registry's own card, which waits for 300 seconds.
struct Slow;

#[async_trait::async_trait]
impl ApprovalGate for Slow {
    async fn request(
        &self,
        _: &str,
        _: &str,
        _: &Value,
        _: Option<&ApprovalReason>,
        _: Option<&str>,
        _: bool,
    ) -> ApprovalDecision {
        tokio::time::sleep(Duration::from_secs(300)).await;
        ApprovalDecision::Once
    }
}

#[tokio::test(start_paused = true)]
async fn the_registry_s_own_card_is_a_wait_too() {
    let (host, _) = host_with(vec![calls("echo__look", json!({})), says("Read.")]);
    super::stopped_tests::declared_ask(&host);
    host.registry.set_approval_gate(Arc::new(Slow));
    run(&host, &request("Look", ApprovalMode::Ask))
        .await
        .unwrap();
    assert!(host.approvals.lock().unwrap().is_empty(), "only that one");
    let call = &traced(&host)[0].tool_calls[0];
    assert_eq!(ended(call), ("ok", None, Some(0), 300));
}

#[tokio::test(start_paused = true)]
async fn choosing_ask_moves_the_wait_to_the_first_gate() {
    let host = asked(
        vec![calls("echo__look", json!({})), says("Read.")],
        300,
        ApprovalDecision::Once,
    );
    super::stopped_tests::desk(&host, true, &[]);
    host.registry
        .set_tool_policy("echo", "look", ToolPolicy::Ask);
    host.registry.set_approval_gate(Arc::new(Slow));
    run(&host, &request("Look", ApprovalMode::Ask))
        .await
        .unwrap();
    assert_eq!(host.approvals.lock().unwrap().len(), 1);
    let call = &traced(&host)[0].tool_calls[0];
    assert_eq!(ended(call), ("ok", None, Some(0), 300));
}

/// Stop, with one call running and the card of another open.
#[tokio::test]
async fn a_stopped_call_has_not_failed() {
    use super::stopped_tests::{chat, stopped_once};
    let (host, reached) = chat(&["echo__look", "echo__slow_write"], &["slow_write"]);
    stopped_once(&host, || reached.lock().unwrap().len() == 2).await;
    let turn = &traced(&host)[0];
    let mut ends: Vec<_> = turn
        .tool_calls
        .iter()
        .map(|c| (c.tool.as_str(), c.outcome.as_deref().unwrap(), c.ok))
        .collect();
    ends.sort();
    let expected = [
        ("echo__look", "ok", true),
        ("echo__slow_write", "stopped", true),
    ];
    assert_eq!(ends, expected);
    assert!(turn.tool_calls.iter().all(|c| c.run_ms.is_some()));

    // The first one's card waits, and the second was never made.
    let (host, _) = chat(&["echo__write", "echo__slow_write"], &[]);
    host.card_stays.store(true, Ordering::SeqCst);
    stopped_once(&host, || !host.approvals.lock().unwrap().is_empty()).await;
    let turn = &traced(&host)[0];
    assert_eq!(turn.tool_calls.len(), 1, "{:?}", turn.tool_calls);
    let call = &turn.tool_calls[0];
    assert_eq!(
        (call.outcome.as_deref(), call.run_ms),
        (Some("not_run"), None)
    );
    assert!(call.wait_ms > Some(0));
}

#[tokio::test]
async fn a_tool_that_a_tool_calls_is_marked_and_a_refused_one_did_not_run() {
    use crate::chat::script_tools;
    let (host, _) = host_with(vec![calls("script__outer", json!({})), says("Done.")]);
    let d = host.dir.path();
    let inner = json!({ "name": "inner", "description": "Inner step.", "script": "function main() { return 1; }" });
    let outer = json!({ "name": "outer", "description": "Outer step.", "script": "function main() { return tool('inner', {}); }", "tools": ["inner"] });
    for (name, tool) in [("inner", inner), ("outer", outer)] {
        script_tools::create(d, "", &tool).await.unwrap();
        script_tools::promote(d, name, None).await.unwrap();
    }
    run(&host, &request("Use it", ApprovalMode::Auto))
        .await
        .unwrap();
    let turn = &traced(&host)[0];
    let mut seen: Vec<_> = turn
        .tool_calls
        .iter()
        .map(|c| (c.tool.as_str(), c.nested, c.outcome.as_deref()))
        .collect();
    seen.sort();
    let ok = Some("ok");
    let expected = [
        ("script__inner", Some(true), ok),
        ("script__outer", Some(false), ok),
    ];
    assert_eq!(seen, expected, "each once");

    // Retired: refused before it runs, which is no failure of the tool.
    script_tools::retire(d, "inner").unwrap();
    script_tools::call(d, "inner", &json!({}), None)
        .await
        .unwrap_err();
    let since = Utc::now() - chrono::Duration::days(1);
    let stat = traces::tool_stat(
        d,
        "script__inner",
        since,
        Utc::now() + chrono::Duration::hours(1),
    );
    assert_eq!((stat.calls, stat.failures, stat.not_run), (1, 0, 1));
}

/// The place is known for what runs commands or code, and the kind of an error for a connection's.
#[tokio::test]
async fn the_place_is_only_of_what_runs_here() {
    let step = [
        MockStreamEvent::tool_call("call-1", "echo__look", json!({})),
        MockStreamEvent::tool_call(
            "call-2",
            sandbox::RUN_CODE,
            json!({ "language": "bash", "code": "true" }),
        ),
        end(),
    ];
    let (host, _) = host_with(vec![step.to_vec(), says("Done.")]);
    super::stopped_tests::desk(&host, true, &[]);
    *host.answer.lock().unwrap() = ApprovalDecision::Once;
    run(&host, &request("Go", ApprovalMode::Auto))
        .await
        .unwrap();
    let turn = &traced(&host)[0];
    let of = |name: &str| turn.tool_calls.iter().find(|c| c.tool == name).unwrap();
    assert_eq!(of("echo__look").place, None);
    let place = of(sandbox::RUN_CODE).place.as_deref();
    assert!(matches!(place, Some("computer" | "isolated")), "{place:?}");
}

/// What is dropped because Cortex waited long enough has failed, with every call made in it.
#[tokio::test(start_paused = true)]
async fn a_call_that_cortex_gives_up_on_has_failed() {
    use cortex_tools::progress::{begins, Progress};
    let dir = tempfile::tempdir().unwrap();
    traces::start_run(dir.path(), "r1", "chat-1", None, "m");
    for gives_up in [true, false] {
        let check = Progress::default();
        let mut work = Box::pin(check.of(async {
            let clock = Progress::default();
            let run = Some("r1".to_string());
            let _record = traces::CallRecord::open(dir.path(), run, "t", Some(clock.clone()));
            let call = async {
                begins();
                std::future::pending::<()>().await;
            };
            clock.of(call).await;
        }));
        let limit = Duration::from_secs(120);
        assert!(tokio::time::timeout(limit, &mut work).await.is_err());
        if gives_up {
            check.gives_up();
        }
        drop(work);
    }
    let calls = traces::run_detail(dir.path(), "r1").unwrap().tool_calls;
    let ends: Vec<_> = calls.iter().map(ended).collect();
    let expected = [
        ("failed", Some("timeout"), Some(120), 0),
        ("stopped", None, Some(120), 0),
    ];
    assert_eq!(ends, expected);
}
