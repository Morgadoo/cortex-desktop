//! Turns that make an app (change `one-prompt-loop`): before the turn ends the app is opened out
//! of sight, and what it showed goes back to the model with a question about what is missing.

use std::sync::Arc;

use rig_core::completion::message::{ToolFunction, ToolName};
use rig_core::test_utils::{MockCompletionModel, MockStreamEvent};
use serde_json::json;

use super::turn_tests::{calls, request, run, says};
use super::*;
use crate::chat::canvas::trial::Look;
use crate::chat::host::testing::TestHost;

const COMPARE: &str = "what would the person who wrote them miss first?";
const AGAIN: &str = "how the app opens now, after your changes";

/// What an app that throws as it opens gives.
fn broken(error: &str) -> Look {
    Look {
        reports: vec![json!({ "error": error, "line": 3 })],
        ..Look::default()
    }
}

fn edit(id: &str, find: &str, with: &str) -> Vec<MockStreamEvent> {
    let edit = json!({ "op": "replace", "find": find, "with": with });
    calls(builtins::CANVAS, json!({ "id": id, "edits": [edit] }))
}

/// A chat that already has an app, with a number to change.
fn with_app(host: &TestHost) -> String {
    let dir = host.config_dir().unwrap();
    let (chat, title) = ("chat-1", Some("Clock"));
    let app = canvas::write_kind(
        &dir,
        chat,
        None,
        title,
        "<b>0</b>",
        "assistant",
        Some("app"),
    );
    app.unwrap().id
}

/// A host where `looks` trials work, and whose model makes `turns`.
fn host(
    looks: Vec<Look>,
    turns: Vec<Vec<MockStreamEvent>>,
) -> (Arc<TestHost>, MockCompletionModel) {
    let host = Arc::new(TestHost::new());
    *host.looks.lock().unwrap() = looks;
    let model = MockCompletionModel::from_stream_turns(turns);
    host.model("mock/main", model.clone().erase());
    (host, model)
}

fn seen(model: &MockCompletionModel, request: usize) -> String {
    serde_json::to_string(&model.requests()[request].chat_history).unwrap()
}

fn clock() -> Vec<MockStreamEvent> {
    let page = json!({ "kind": "app", "title": "Clock", "content": "<html><b id=t>12</b></html>" });
    calls(builtins::CANVAS, page)
}

/// The id the engine gave the one app of the chat.
fn made(host: &TestHost) -> String {
    crate::chat::outputs::all(host.dir.path())[0].id.clone()
}

const FIRST: &str = "The clock shows the hour in large figures and the date below it, and it changes by itself every \
    second. I have not opened it, so look at it once before you put it on the wall of the kitchen. It keeps the \
    choice of 12 or 24 hours.";
const LAST: &str =
    "The clock shows the hour in large figures and the date below it. It changes by itself every \
    second and keeps the choice of 12 or 24 hours.";

#[tokio::test]
async fn an_app_is_looked_at_and_held_against_the_request_before_the_turn_ends() {
    let look = Look {
        pictures: vec![vec![1, 2, 3]],
        ..broken("tick is not defined")
    };
    let turns = vec![clock(), says(FIRST), says(LAST)];
    let (host, model) = host(vec![look], turns);
    let ask = request("Make me a clock for the kitchen.", ApprovalMode::Auto);
    assert_eq!(run(&host, &ask).await, Ok(false));
    assert_eq!(*host.tried.lock().unwrap(), vec![Vec::<Value>::new()]);
    // The last request is the reading against the request, which finds no model here.
    assert_eq!(model.requests().len(), 4, "one more reply, once");
    let last = seen(&model, 2);
    assert!(last.contains("tick is not defined (line 3)"), "{last}");
    assert!(last.contains(COMPARE), "{last}");
    assert_eq!(
        last.matches("Make me a clock for the kitchen.").count(),
        2,
        "the request is quoted beside what the app shows"
    );
    assert!(last.contains("AQID"), "the picture goes with the result");
    assert!(host.approvals.lock().unwrap().is_empty(), "nobody is asked");
    // Both replies say what was made: the chat shows the last one, with the first among the steps.
    let c = store::load_conversation(host.dir.path(), &ask.conversation_id).unwrap();
    let said: Vec<_> = store::turns(&c).pop().unwrap().parts;
    let has = |part: store::Part| said.contains(&part);
    assert!(has(store::Part::Draft { text: FIRST.into() }));
    assert!(has(store::Part::Text { text: LAST.into() }));
}

/// A turn that changes the chat's app once for every one of `looks`, which say how it opens after
/// each change. The app's content at the end, with the model and the host.
async fn changed(looks: Vec<Look>) -> (Arc<TestHost>, MockCompletionModel, canvas::Canvas) {
    let times = looks.len();
    let (host, _) = host(looks, Vec::new());
    let id = with_app(&host);
    let mut turns = Vec::new();
    for n in 0..times {
        let (from, to) = (format!("<b>{n}</b>"), format!("<b>{}</b>", n + 1));
        turns.push(edit(&id, &from, &to));
        turns.push(says("Changed."));
    }
    let model = MockCompletionModel::from_stream_turns(turns);
    host.model("mock/main", model.clone().erase());
    let ask = request("Make the number bigger.", ApprovalMode::Auto);
    assert_eq!(run(&host, &ask).await, Ok(false));
    let app = canvas::load(&host.config_dir().unwrap(), &id).unwrap();
    (host, model, app)
}

#[tokio::test]
async fn a_small_change_that_opens_well_costs_no_reply() {
    let (host, model, app) = changed(vec![Look::default()]).await;
    assert_eq!(host.tried.lock().unwrap().len(), 1);
    assert_eq!(model.requests().len(), 2);
    assert_eq!(app.versions.len(), 2);
}

#[tokio::test]
async fn a_change_that_opens_worse_does_not_stay() {
    // How it opens after each change, and once more each time the model is shown it.
    let two = || Look {
        reports: vec![json!({ "error": "a" }), json!({ "error": "b" })],
        ..Look::default()
    };
    let looks = vec![broken("a"), broken("a"), two(), two(), two()];
    let (host, _) = host(looks, Vec::new());
    let id = with_app(&host);
    let model = MockCompletionModel::from_stream_turns(vec![
        edit(&id, "<b>0</b>", "<b>1</b>"),
        says("Changed."),
        edit(&id, "<b>1</b>", "<b>2</b>"),
        says("Changed again."),
        edit(&id, "<b>2</b>", "<b>3</b>"),
        says("And again."),
    ]);
    host.model("mock/main", model.clone().erase());
    let ask = request("Make the number bigger.", ApprovalMode::Auto);
    assert_eq!(run(&host, &ask).await, Ok(false));
    let shown = seen(&model, 2);
    assert!(shown.contains(AGAIN) && !shown.contains(COMPARE), "{shown}");
    assert_eq!(model.requests().len(), 6, "two rounds and no more");
    let app = canvas::load(&host.config_dir().unwrap(), &id).unwrap();
    assert_eq!(app.content(), "<b>1</b>", "the version that opened best");
    assert_eq!(app.versions.len(), 5, "and every other one is kept");
    let events = host.events.lock().unwrap();
    let said = |event: &ChatEvent| matches!(event, ChatEvent::Notice { text, .. } if text.contains("the version from before it is back"));
    assert!(events.iter().any(said), "the chat says so");
}

/// The question outlives the steps the model makes to answer it: without it, a try that went well
/// read as the end of the task, and what was missing stayed missing.
#[tokio::test]
async fn the_question_is_still_there_after_the_model_used_the_app() {
    let turns = vec![
        clock(),
        says("Here is it."),
        calls("get_datetime", json!({})),
        calls("get_datetime", json!({})),
        says("Ready."),
    ];
    let (host, model) = host(vec![Look::default()], turns);
    let ask = request("Make me a clock.", ApprovalMode::Auto);
    run(&host, &ask).await.unwrap();
    assert_eq!(model.requests().len(), 6);
    for request in 2..5 {
        let sent = seen(&model, request);
        assert_eq!(
            sent.matches(COMPARE).count(),
            1,
            "request {request}: {sent}"
        );
    }
    let saved = store::load_conversation(host.dir.path(), "chat-1").unwrap();
    let saved = serde_json::to_string(&saved.messages).unwrap();
    assert!(!saved.contains(COMPARE), "it is not part of the chat");
}

#[tokio::test]
async fn the_model_uses_the_app_with_its_own_steps() {
    let (host, model) = host(
        (0..2).map(|_| Look::default()).collect(),
        vec![clock(), says("Here is it."), says("Ready.")],
    );
    let ask = request("Make me a clock.", ApprovalMode::Auto);
    run(&host, &ask).await.unwrap();
    let id = made(&host);
    drop(model);
    // A later turn did not make this app: it cannot be tried there.
    let steps = json!({ "id": id, "try": [{ "click": "Start" }] });
    let model = MockCompletionModel::from_stream_turns(vec![
        calls(builtins::CANVAS, steps),
        says("It cannot be tried."),
    ]);
    host.model("mock/main", model.clone().erase());
    run(&host, &request("Try it.", ApprovalMode::Auto))
        .await
        .unwrap();
    assert!(seen(&model, 1).contains("Only an app made or changed in this turn"));
    assert_eq!(host.tried.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn nothing_is_looked_at_where_no_app_was_made_or_none_can_be_opened() {
    let note = json!({ "kind": "document", "title": "Notes", "content": "# Notes" });
    let turns = vec![calls(builtins::CANVAS, note), says("Written.")];
    let (written, model) = host(vec![Look::default()], turns);
    let ask = request("Write my notes.", ApprovalMode::Auto);
    run(&written, &ask).await.unwrap();
    assert_eq!(model.requests().len(), 2);
    assert!(written.tried.lock().unwrap().is_empty());

    let (elsewhere, model) = host(Vec::new(), vec![clock(), says("Here is it.")]);
    let ask = request("Make me a clock.", ApprovalMode::Auto);
    run(&elsewhere, &ask).await.unwrap();
    assert_eq!(
        model.requests().len(),
        2,
        "the turn ends as before where apps cannot be tried"
    );
}

/// A turn whose model goes on using tools after it was shown its app, and the first look at the
/// app takes `minutes`.
async fn a_long_check(minutes: u64) -> (Arc<TestHost>, MockCompletionModel) {
    let mut turns = vec![clock(), says("Here is it.")];
    turns.extend((0..3).map(|_| calls("get_datetime", json!({}))));
    turns.push(says("Ready."));
    let (host, model) = host(vec![Look::default()], turns);
    *host.look_takes.lock().unwrap() = std::time::Duration::from_secs(minutes * 60);
    let ask = request("Make me a clock.", ApprovalMode::Auto);
    run(&host, &ask).await.unwrap();
    (host, model)
}

const FINISH: &str = "This check has had its time";

#[tokio::test(start_paused = true)]
async fn a_check_that_had_its_share_is_told_to_finish_and_then_gets_no_tools() {
    let (host, model) = a_long_check(6).await;
    let requests = model.requests();
    assert_eq!(requests.len(), 6);
    assert!(!seen(&model, 1).contains(FINISH));
    for request in 2..6 {
        assert_eq!(seen(&model, request).matches(FINISH).count(), 1);
    }
    assert!(!requests[4].tools.is_empty(), "three replies to finish in");
    assert!(requests[5].tools.is_empty(), "and then the answer");
    let saved = store::load_conversation(host.dir.path(), "chat-1").unwrap();
    assert!(
        saved.limit_stop.is_none(),
        "the turn stopped at no limit of the person's"
    );
    assert!(serde_json::to_string(&saved.messages)
        .unwrap()
        .contains("Ready."));
}

#[tokio::test(start_paused = true)]
async fn a_check_has_five_minutes_before_it_is_told_anything() {
    let (_, model) = a_long_check(4).await;
    assert_eq!(model.requests().len(), 7);
    assert!(!seen(&model, 5).contains(FINISH));
    assert!(!model.requests()[5].tools.is_empty());
}

const READER: &str = "You review work that an assistant is about to hand over";
const NOT_DONE: &str = "You are not done yet.";
const NOT_SHOWN: &str = "The request says itself when the work is ready";

/// A turn that makes an app, answers, and then goes on with `more`.
async fn read(more: Vec<Vec<MockStreamEvent>>) -> (Arc<TestHost>, MockCompletionModel) {
    let mut turns = vec![
        clock(),
        says("Here is it."),
        says("One room; two are missing."),
    ];
    turns.extend(more);
    let (host, model) = host((0..6).map(|_| Look::default()).collect(), turns);
    let ask = request("Make a game with three rooms.", ApprovalMode::Auto);
    assert_eq!(run(&host, &ask).await, Ok(false));
    (host, model)
}

fn notices(host: &TestHost) -> Vec<String> {
    let saved = store::load_conversation(host.dir.path(), "chat-1").unwrap();
    saved.notices.into_iter().map(|(_, text)| text).collect()
}

#[tokio::test]
async fn a_part_the_answer_says_is_missing_is_built_before_the_turn_ends() {
    let missing = r#"{"missing":["rooms 2 and 3"],"unproven":["finishing all three"]}"#;
    let more = vec![
        says(missing),
        clock(),
        says("Three rooms."),
        says("{\"missing\":[]}"),
    ];
    let (host, model) = read(more).await;
    let asked = seen(&model, 3);
    for part in [
        READER,
        "Make a game with three rooms.",
        "One room; two are missing.",
    ] {
        assert!(asked.contains(part), "{part}: {asked}");
    }
    assert!(model.requests()[3].tools.is_empty());
    assert_eq!(
        model.requests()[3].chat_history.len(),
        1,
        "none of the work"
    );
    let told = seen(&model, 4);
    assert!(
        told.contains(NOT_DONE) && told.contains("- rooms 2 and 3"),
        "{told}"
    );
    assert!(!told.contains(READER) && !told.contains("finishing all three"));
    assert!(seen(&model, 5).contains(NOT_DONE), "until the turn ends");
    assert!(
        notices(&host).contains(&"Still missing: rooms 2 and 3. Cortex goes on with it.".into())
    );
    let saved = store::load_conversation(host.dir.path(), "chat-1").unwrap();
    let saved = serde_json::to_string(&saved.messages).unwrap();
    assert!(!saved.contains(NOT_DONE) && !saved.contains(READER) && saved.contains("Three rooms."));
}

#[tokio::test]
async fn a_condition_no_trial_has_shown_is_tried_once_and_an_unchanged_app_is_not_read_again() {
    let unproven = r#"{"missing":[],"unproven":["finishing all three"],"untested":["sound"]}"#;
    let (host, model) = read(vec![says(unproven), says("It can be finished.")]).await;
    assert_eq!(model.requests().len(), 5);
    let told = seen(&model, 4);
    assert!(
        told.contains(NOT_SHOWN) && told.contains("- finishing all three"),
        "{told}"
    );
    assert!(!told.contains("sound"));
    assert_eq!(
        notices(&host),
        ["Not tried yet: finishing all three. Cortex tries it now."]
    );
}

#[tokio::test]
async fn an_app_with_nothing_missing_ends_the_turn() {
    for reply in [
        r#"{"missing":[],"unproven":[],"untested":["sound"]}"#,
        "It looks fine.",
    ] {
        let (host, model) = read(vec![says(reply)]).await;
        assert_eq!(model.requests().len(), 4);
        assert!(notices(&host).is_empty());
    }
}

/// A measured run answered beside its last call and then said nothing, and nobody read the answer.
#[tokio::test]
async fn an_answer_given_beside_the_last_call_is_read_too() {
    let mut answer = says("One room; two are missing.");
    answer.pop();
    answer.extend(calls("get_datetime", json!({})));
    let missing = r#"{"missing":["rooms 2 and 3"]}"#;
    let turns = vec![
        clock(),
        says("Here is it."),
        answer,
        says(""),
        says(missing),
        says("I cannot."),
    ];
    let (host, model) = host((0..6).map(|_| Look::default()).collect(), turns);
    let ask = request("Make a game with three rooms.", ApprovalMode::Auto);
    assert_eq!(run(&host, &ask).await, Ok(false));
    let asked = seen(&model, 4);
    assert!(
        asked.contains(READER) && asked.contains("One room; two are missing."),
        "{asked}"
    );
    assert!(seen(&model, 5).contains(NOT_DONE));
}

#[tokio::test]
async fn a_plain_question_is_not_read_against_anything() {
    let (host, model) = host(vec![Look::default()], vec![says("Canberra.")]);
    let ask = request("What is the capital of Australia?", ApprovalMode::Auto);
    run(&host, &ask).await.unwrap();
    assert_eq!(model.requests().len(), 1);
    assert!(notices(&host).is_empty());
}

/// A turn that shows `plan`, answers without an app, and then goes on with `more`.
async fn planned(
    status: &str,
    mode: ApprovalMode,
    more: Vec<Vec<MockStreamEvent>>,
) -> MockCompletionModel {
    let steps =
        json!([{ "text": "Rules", "status": "done" }, { "text": "Screens", "status": status }]);
    let mut turns = vec![
        calls(builtins::UPDATE_PLAN, json!({ "steps": steps })),
        says("The rules work. Shall I go on with the screens?"),
    ];
    turns.extend(more);
    let (host, model) = host((0..6).map(|_| Look::default()).collect(), turns);
    let ask = request("Make a game with three rooms.", mode);
    assert_eq!(run(&host, &ask).await, Ok(false));
    model
}

#[tokio::test]
async fn a_turn_that_leaves_its_plan_open_goes_on_until_there_is_an_app() {
    let missing = r#"{"missing":["the screens"],"unproven":["finishing all three"]}"#;
    let nothing = r#"{"missing":[]}"#;
    let more = vec![
        says(missing),
        clock(),
        says("Made."),
        says("Ready."),
        says(nothing),
    ];
    let model = planned("pending", ApprovalMode::Auto, more).await;
    assert_eq!(model.requests().len(), 7);
    assert!(seen(&model, 2).contains(READER));
    let told = seen(&model, 3);
    assert!(
        told.contains("your plan has open steps") && told.contains("- the screens"),
        "{told}"
    );
    assert!(
        seen(&model, 5).contains(COMPARE),
        "the app is looked at like any other"
    );
    assert!(
        seen(&model, 6).contains(READER),
        "and read against the request"
    );
}

#[tokio::test]
async fn a_plan_that_is_done_or_only_asked_for_and_a_turn_that_stays_idle_end() {
    let done = planned("done", ApprovalMode::Auto, Vec::new()).await;
    assert_eq!(done.requests().len(), 2);
    let plan = planned("pending", ApprovalMode::Plan, Vec::new()).await;
    assert_eq!(plan.requests().len(), 2);
    let missing = r#"{"missing":["the screens"]}"#;
    let idle = planned(
        "pending",
        ApprovalMode::Auto,
        vec![says(missing), says("I need your logo.")],
    )
    .await;
    assert_eq!(idle.requests().len(), 4, "asked once, and not again");
}

/// A program that writes a page, the call that opens the page as an app and a try of it, all in
/// one step: each finds what the one before it left.
#[tokio::test]
async fn the_calls_of_a_step_that_make_something_run_in_their_order() {
    if crate::chat::sandbox::bubblewrap().is_none() {
        return;
    }
    let write = "sleep 0.5; echo '<html><b>new</b></html>' > page.html";
    let step = vec![
        MockStreamEvent::tool_call(
            "write",
            crate::chat::sandbox::RUN_CODE,
            json!({ "language": "bash", "code": write }),
        ),
        MockStreamEvent::tool_call(
            "open",
            builtins::CANVAS,
            json!({ "kind": "app", "title": "Clock", "page": "page.html" }),
        ),
        super::turn_tests::end(),
    ];
    let turns = vec![step, says("Here it is."), says("Ready.")];
    let (host, model) = host(vec![Look::default()], turns);
    let ask = request("Make me a clock.", ApprovalMode::Auto);
    assert_eq!(run(&host, &ask).await, Ok(false));
    let app = canvas::load(host.dir.path(), &made(&host)).unwrap();
    assert!(app.content().contains("new"), "{}", seen(&model, 1));
}

/// A model that saves the app and sends steps for it in one call gets both answers.
#[tokio::test]
async fn an_app_saved_with_steps_is_tried_at_once() {
    let steps = json!([{ "wait": 1 }]);
    let page = json!({ "kind": "app", "title": "Clock", "content": "<b>12</b>", "try": steps });
    let turns = vec![
        calls(builtins::CANVAS, page),
        says("Here it is."),
        says("Ready."),
        says("It fails late."),
    ];
    let (host, model) = host(vec![broken("late is null"), Look::default()], turns);
    let ask = request("Make me a clock.", ApprovalMode::Auto);
    assert_eq!(run(&host, &ask).await, Ok(false));
    assert_eq!(
        *host.tried.lock().unwrap(),
        vec![vec![json!({ "wait": 1 })], vec![]]
    );
    let told = seen(&model, 1);
    assert!(
        told.contains("late is null") && told.contains(&made(&host)),
        "{told}"
    );
}

#[test]
fn what_follows_a_call_that_waits_on_the_person_waits_too() {
    let call = |name: &str| {
        let name = ToolName::new(name).unwrap();
        ToolCall::from_wire("id", ToolFunction::new(name, json!({})))
    };
    let step = [
        call(builtins::WEB_SEARCH),
        call(builtins::CANVAS),
        call(crate::chat::sandbox::RUN_CODE),
        call(builtins::CANVAS),
        call(builtins::WEB_SEARCH),
    ];
    let waits = [false, false, true, false, false];
    let after = runner::after_the_rest(&step, &waits);
    assert_eq!(after, [false, false, true, true, false]);
}

/// The last request of a check offers no tools, and there a model copies the calls it sees as text.
#[tokio::test(start_paused = true)]
async fn a_check_that_ends_in_a_written_call_leaves_the_answer_before_it() {
    let written = "[called tool canvas with {\"id\":\"a\"}]";
    let mut turns = vec![clock(), says(FIRST)];
    turns.extend((0..3).map(|_| calls("get_datetime", json!({}))));
    turns.extend([says(written), says(written)]);
    let (host, model) = host(vec![Look::default()], turns);
    *host.look_takes.lock().unwrap() = std::time::Duration::from_secs(6 * 60);
    let ask = request("Make me a clock.", ApprovalMode::Auto);
    run(&host, &ask).await.unwrap();
    assert_eq!(model.requests().len(), 7);
    let saved = store::load_conversation(host.dir.path(), "chat-1").unwrap();
    let last = context::message_text(saved.messages.last().unwrap());
    assert!(last.contains("“Clock”") && last.ends_with(FIRST), "{last}");
}

const MEND: &str = "Your last trial of the app showed this";

/// A turn that makes an app, uses it with a step, and goes on with `then`, which is given its id.
async fn used(
    looks: Vec<Look>,
    minutes: u64,
    then: impl Fn(&str) -> Vec<Vec<MockStreamEvent>>,
) -> (Arc<TestHost>, MockCompletionModel) {
    let (host, _) = host(looks, Vec::new());
    *host.look_takes.lock().unwrap() = std::time::Duration::from_secs(minutes * 60);
    let id = with_app(&host);
    let model = MockCompletionModel::from_stream_turns(then(&id));
    host.model("mock/main", model.clone().erase());
    let ask = request("Make the number bigger.", ApprovalMode::Auto);
    assert_eq!(run(&host, &ask).await, Ok(false));
    (host, model)
}

/// A change with a step that uses the app.
fn edit_and_use(id: &str, from: &str, to: &str) -> Vec<MockStreamEvent> {
    let edit = json!({ "op": "replace", "find": from, "with": to });
    let steps = json!([{ "click": "Go" }]);
    calls(
        builtins::CANVAS,
        json!({ "id": id, "edits": [edit], "try": steps }),
    )
}

#[tokio::test]
async fn a_fault_the_last_trial_showed_is_mended_before_the_answer() {
    let looks = vec![broken("far is undefined"), Look::default(), Look::default()];
    let (_, model) = used(looks, 0, |id| {
        vec![
            edit_and_use(id, "<b>0</b>", "<b>1</b>"),
            says("Done. It may stop at the end."),
            edit_and_use(id, "<b>1</b>", "<b>2</b>"),
            says("Done."),
        ]
    })
    .await;
    assert!(!seen(&model, 1).contains(MEND));
    let told = seen(&model, 2);
    assert!(
        told.contains(MEND) && told.contains("- far is undefined"),
        "{told}"
    );
    assert_eq!(seen(&model, 3).matches(MEND).count(), 1);
    assert_eq!(model.requests().len(), 4);
}

#[tokio::test]
async fn a_fault_that_stays_or_was_changed_since_is_not_told_again() {
    let stays = vec![
        broken("far is undefined"),
        Look::default(),
        broken("far is undefined"),
        Look::default(),
    ];
    let (_, model) = used(stays, 0, |id| {
        vec![
            edit_and_use(id, "<b>0</b>", "<b>1</b>"),
            says("Done."),
            edit_and_use(id, "<b>1</b>", "<b>2</b>"),
            says("It fails at the end."),
        ]
    })
    .await;
    assert_eq!(model.requests().len(), 4, "told once");
    let changed = vec![broken("far is undefined"), Look::default()];
    let (_, model) = used(changed, 0, |id| {
        vec![
            edit_and_use(id, "<b>0</b>", "<b>1</b>"),
            edit(id, "<b>1</b>", "<b>2</b>"),
            says("Done."),
        ]
    })
    .await;
    assert_eq!(model.requests().len(), 3);
    assert!(!seen(&model, 2).contains(MEND));
}

/// The check had its share and its time: the fault that its last trial showed still gets three replies.
#[tokio::test(start_paused = true)]
async fn a_check_that_ends_on_a_fault_has_its_tools_once_more() {
    let use_it = json!({ "try": [{ "click": "Go" }] });
    let mend = json!({ "op": "replace", "find": "id=t>12", "with": "id=t>13" });
    let turns = vec![
        clock(),
        says("Here is it."),
        calls("get_datetime", json!({})),
        calls(builtins::CANVAS, use_it),
        calls(builtins::CANVAS, json!({ "edits": [mend] })),
        says("Ready."),
    ];
    let looks = vec![Look::default(), broken("far is undefined"), Look::default()];
    let (host, model) = host(looks, turns);
    *host.look_takes.lock().unwrap() = std::time::Duration::from_secs(6 * 60);
    let ask = request("Make me a clock.", ApprovalMode::Auto);
    run(&host, &ask).await.unwrap();
    let after = seen(&model, 4);
    assert!(after.contains(FINISH) && after.contains(MEND), "{after}");
    assert!(!model.requests()[4].tools.is_empty());
    let app = canvas::load(&host.config_dir().unwrap(), &made(&host)).unwrap();
    assert_eq!(app.versions.len(), 2, "it was mended");
}
