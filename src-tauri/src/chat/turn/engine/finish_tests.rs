//! Whole turns whose model stops without an answer (change `harness-uplift-1`): an empty reply
//! or an announced step is not the end of a coding session's turn, and a run nobody watches
//! checks its work once before it ends.

use std::sync::Arc;

use rig_core::test_utils::{MockCompletionModel, MockError, MockStreamEvent};
use serde_json::json;

use super::turn_tests::{calls, end, request, run, says};
use super::*;
use crate::chat::host::testing::TestHost;
use crate::tools::registry::ApprovalDecision;

const NOTE: &str = cortex_kernel::finish::NOTE;
/// A claim that the work is done, as a model makes it: several lines.
const CLAIM: &str = "Done:\n- kv.proto has the field\n- the server is running";
/// A final summary: more than a line, so it is not taken for one more announcement.
const SUMMARY: &str = "Checked each requirement against the disk:\n- kv.proto has the `value` \
    field\n- the server answers on port 5328\nNothing is left undone.";

fn plan() -> Vec<MockStreamEvent> {
    calls(builtins::UPDATE_PLAN, json!({ "steps": ["Look", "Fix"] }))
}

/// A host whose model makes `turns`, and a request for a run nobody watches.
fn unwatched(
    turns: Vec<Vec<MockStreamEvent>>,
) -> (Arc<TestHost>, MockCompletionModel, TurnRequest) {
    let host = Arc::new(TestHost::new());
    let model = MockCompletionModel::from_stream_turns(turns);
    host.model("mock/main", model.clone().erase());
    let mut asked = request("Create kv.proto with a `value` field.", ApprovalMode::Auto);
    asked.unwatched = Some(Unwatched::Worktree);
    (host, model, asked)
}

fn history(model: &MockCompletionModel, request: usize) -> String {
    serde_json::to_string(&model.requests()[request].chat_history).unwrap()
}

fn texts(host: &TestHost) -> Vec<String> {
    store::load_conversation(host.dir.path(), "chat-1")
        .unwrap()
        .messages
        .iter()
        .map(context::message_text)
        .collect()
}

/// A repository with one commit and nothing new.
fn clean_repository() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let who = ["-c", "user.name=test", "-c", "user.email=test"];
    let commit = ["commit", "-q", "--allow-empty", "-m", "seed"];
    for args in [
        &["init", "-q", "-b", "master"][..],
        &[&who[..], &commit[..]].concat(),
    ] {
        assert!(cortex_machines::task_shell::host_git_at(dir.path())
            .args(args)
            .status()
            .unwrap()
            .success());
    }
    dir
}

/// A Code chat that somebody reads, in `dir`: `prompt` asked of a model that makes `turns`.
fn watched(
    dir: &tempfile::TempDir,
    prompt: &str,
    turns: Vec<Vec<MockStreamEvent>>,
) -> (Arc<TestHost>, MockCompletionModel, TurnRequest) {
    let (host, model, mut asked) = unwatched(turns);
    *host.code_folders.lock().unwrap() = vec![dir.path().to_path_buf().into()];
    asked.text = prompt.into();
    asked.unwatched = None;
    asked.workdir = Some(dir.path().display().to_string());
    (host, model, asked)
}

#[tokio::test]
async fn a_question_in_a_code_chat_has_one_answer() {
    let dir = clean_repository();
    let answer = "O teste falha por causa do arredondamento em `dividir`.\n\nNão alterei \
        ficheiros. Se quiseres, aplico a correção.";
    let turns = vec![plan(), says(answer), says("No change needed.")];
    let (host, model, asked) = watched(&dir, "Porque é que o teste falha?", turns);
    assert_eq!(run(&host, &asked).await, Ok(false));
    assert_eq!(model.requests().len(), 2, "the answer ends the turn");
    assert_eq!(texts(&host).last().unwrap(), answer);
}

#[tokio::test]
async fn a_change_a_reply_only_claims_is_asked_about_once() {
    let dir = clean_repository();
    let claim = "Corrigi o teste em `contas.py`.";
    for tools in [false, true] {
        let mut turns = vec![says(claim), says(claim), says(claim)];
        if tools {
            turns.insert(0, plan());
        }
        let (host, model, asked) = watched(&dir, "Corrige o teste que falha.", turns);
        assert_eq!(run(&host, &asked).await, Ok(false));
        let requests = 2 + usize::from(tools);
        assert_eq!(model.requests().len(), requests, "asked once, not again");
        assert!(history(&model, requests - 1).contains("no file in this folder changed"));
        assert!(texts(&host).iter().all(|text| !text.contains(NOTE)));
    }
}

#[tokio::test]
async fn a_question_about_earlier_work_is_answered_from_it() {
    let dir = clean_repository();
    let turns = vec![
        plan(),
        says("The test failed by one cent."),
        says("I fixed `split`."),
    ];
    let (host, model, mut asked) = watched(&dir, "Why does the test fail?", turns);
    assert_eq!(run(&host, &asked).await, Ok(false));
    asked.text = "What did you change?".into();
    assert_eq!(run(&host, &asked).await, Ok(false));
    assert_eq!(model.requests().len(), 3, "{:?}", texts(&host));
}

#[test]
fn what_a_reply_made_outside_the_folder_is_no_empty_claim() {
    let tool = |name: &str, connector: Option<&str>, read_only: bool| ChatTool {
        name: name.into(),
        description: String::new(),
        parameters: json!({ "type": "object" }),
        connector_id: connector.map(str::to_string),
        tool_name: name.into(),
        read_only,
    };
    let offered = [
        tool("calendar__create", Some("calendar"), false),
        tool("calendar__list", Some("calendar"), true),
        tool("filesystem__fs_edit", Some("filesystem"), false),
        tool("bash__run", Some("bash"), false),
        tool(builtins::UPDATE_PLAN, None, false),
    ];
    let made = |name| super::finish::makes_elsewhere(name, &offered);
    assert!(made("calendar__create") && made(builtins::CANVAS));
    for name in [
        "calendar__list",
        "filesystem__fs_edit",
        "bash__run",
        builtins::UPDATE_PLAN,
    ] {
        assert!(!made(name), "{name}");
    }
}

#[tokio::test]
async fn empty_diff_gets_one_note_unless_justified_disabled_or_dirty() {
    let dir = clean_repository();
    for (answer, disabled, dirty, expected) in [
        (
            "Branch main is missing.\nStatus: not done.",
            false,
            false,
            4,
        ),
        (
            "No change needed:\nthe field already exists and tests pass.",
            false,
            false,
            3,
        ),
        (SUMMARY, true, false, 2),
        (SUMMARY, false, true, 3),
    ] {
        if dirty {
            std::fs::write(dir.path().join("kv.proto"), "field").unwrap();
        }
        let (host, model, mut asked) =
            unwatched(vec![plan(), says(CLAIM), says(answer), says(answer)]);
        *host.code_folders.lock().unwrap() = vec![dir.path().into()];
        asked.workdir = Some(dir.path().display().to_string());
        if disabled {
            asked.without.push(WITHOUT_DONE_CHECK.into());
        }
        assert_eq!(run(&host, &asked).await, Ok(false));
        assert_eq!(model.requests().len(), expected);
        assert_eq!(
            history(&model, expected - 1).contains("No changes detected"),
            expected == 4
        );
    }
}

#[tokio::test]
async fn an_announced_step_is_asked_for_and_is_not_the_answer() {
    let (host, model, asked) = unwatched(vec![
        plan(),
        says("Now the crucial test:"),
        plan(),
        says(CLAIM),
        says(SUMMARY),
    ]);
    assert_eq!(run(&host, &asked).await, Ok(false));
    assert_eq!(model.requests().len(), 5);
    // The request after the announcement said so; the one after that did not, and nothing of
    // it was saved.
    assert!(history(&model, 2).contains("announced a step"));
    assert!(!history(&model, 3).contains(NOTE));
    let saved = texts(&host);
    assert!(saved.iter().all(|text| !text.contains(NOTE)), "{saved:?}");
    assert_eq!(saved.last().unwrap(), SUMMARY);
}

#[tokio::test]
async fn an_empty_reply_is_dropped_and_the_turn_goes_on() {
    let (host, model, asked) = unwatched(vec![plan(), vec![end()], says(CLAIM), says(SUMMARY)]);
    assert_eq!(run(&host, &asked).await, Ok(false));
    assert!(history(&model, 2).contains("Your last reply was empty"));
    let saved = store::load_conversation(host.dir.path(), "chat-1").unwrap();
    // prompt, call, result, the claim, the check, the summary: no empty message between.
    assert_eq!(saved.messages.len(), 6, "{:?}", saved.messages);
    assert!(saved
        .messages
        .iter()
        .all(|m| !matches!(m, Message::Assistant(_)) || !format!("{m:?}").contains("\"\"")));
}

#[tokio::test]
async fn a_run_nobody_watches_checks_its_work_once() {
    // A line is asked about (it may be one more announcement) and does not spend the check;
    // the claim that follows gets it, and the summary after that ends the run.
    let (host, model, asked) = unwatched(vec![
        plan(),
        says("Let me look at the main loop once more."),
        says(CLAIM),
        says(SUMMARY),
    ]);
    assert_eq!(run(&host, &asked).await, Ok(false));
    assert_eq!(model.requests().len(), 4, "one check, not one per reply");
    assert!(history(&model, 2).contains("the run would end here"));
    let saved = texts(&host);
    let check = saved
        .iter()
        .find(|text| text.starts_with("[Automatic check"))
        .expect("the check was saved");
    assert_eq!(
        saved.iter().filter(|t| t.starts_with("[Automatic")).count(),
        1
    );
    assert!(check.starts_with("[Automatic check"), "{check}");
    assert!(
        check.ends_with("The task:\nCreate kv.proto with a `value` field."),
        "{check}"
    );
    assert!(history(&model, 3).contains("exactly as the task writes it"));
    assert_eq!(saved.last().unwrap(), SUMMARY);
}

#[tokio::test]
async fn a_worktree_announcement_loop_stops_before_the_end_check() {
    let dir = tempfile::tempdir().unwrap();
    let (host, model, mut asked) =
        unwatched((0..4).map(|_| says("Let me check the file:")).collect());
    asked.workdir = Some(dir.path().display().to_string());
    assert_eq!(run(&host, &asked).await, Ok(false));
    assert_eq!(model.requests().len(), 4);
    let saved = store::load_conversation(host.dir.path(), "chat-1").unwrap();
    assert_eq!(saved.limit_stop.unwrap().limit, store::TurnLimit::Loop);
    assert!(!texts(&host)
        .iter()
        .any(|text| text.contains("[Automatic check")));
}

#[tokio::test]
async fn a_model_that_keeps_announcing_ends_the_turn_all_the_same() {
    let mut turns = vec![plan()];
    turns.extend((0..6).map(|_| says("Let me look...")));
    let (host, model, mut asked) = unwatched(turns);
    asked.unwatched = None;
    asked.workdir = None;
    // In a chat the reply is the answer, whatever its last character.
    assert_eq!(run(&host, &asked).await, Ok(false));
    assert_eq!(model.requests().len(), 2);

    let mut turns = vec![plan()];
    turns.extend((0..9).map(|_| says("Let me look...")));
    let (host, model, asked) = unwatched(turns);
    assert_eq!(run(&host, &asked).await, Ok(false));
    // The call, six notes' worth of replies, each note worded apart from the one before, and
    // the seventh reply is let through.
    assert_eq!(
        model.requests().len(),
        1 + cortex_kernel::finish::UNWATCHED_NUDGES + 1
    );
    assert!(history(&model, 2).contains(&format!("{NOTE} Reminder 1: ")));
    assert!(history(&model, 3).contains(&format!("{NOTE} Reminder 2: ")));
    assert_ne!(
        history(&model, 2)
            .split("Reminder 1: ")
            .nth(1)
            .map(|t| &t[..60]),
        history(&model, 3)
            .split("Reminder 2: ")
            .nth(1)
            .map(|t| &t[..60]),
    );
}

/// A reply cut short after part of it streamed: where nobody watched it stream, the call is
/// made again and the whole reply is the answer; in a chat the person saw the part, so the
/// turn ends with the error as before.
#[tokio::test]
async fn a_reply_cut_short_is_asked_for_again_where_nobody_watched_it() {
    let cut = || vec![MockStreamEvent::text("Half of an ans")];
    let (host, model, asked) = unwatched(vec![cut(), says(CLAIM), says(SUMMARY)]);
    assert_eq!(run(&host, &asked).await, Ok(false));
    assert_eq!(model.requests().len(), 3);
    let saved = texts(&host);
    assert!(
        saved.iter().all(|text| !text.contains("Half of")),
        "{saved:?}"
    );
    assert_eq!(saved.last().unwrap(), SUMMARY);

    let (host, model, mut asked) = unwatched(vec![cut(), says("never asked for")]);
    asked.unwatched = None;
    assert!(run(&host, &asked).await.is_err());
    assert_eq!(model.requests().len(), 1);
}

/// A coding run that changes files and never runs the project's tests is told so as a fact:
/// while it works, in the check, and once more when its summary comes; and nothing of it
/// where the run leaves the support out.
#[tokio::test]
async fn changes_no_test_has_seen_are_said_before_the_run_ends() {
    let turns = || {
        let write = |n: usize| {
            calls(
                "filesystem__fs_write",
                json!({ "path": format!("f{n}.go"), "content": "package main\n" }),
            )
        };
        let mut turns: Vec<_> = (0..6).map(write).collect();
        turns.extend([says(CLAIM), says(SUMMARY), says(SUMMARY)]);
        turns
    };
    let project = || {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("go.mod"), "module x\n").unwrap();
        dir
    };
    let prepared = |dir: &tempfile::TempDir| {
        let (host, model, mut asked) = unwatched(turns());
        host.registry
            .register(crate::tools::connectors::FilesystemConnector::new(
                Vec::new(),
                false,
            ));
        *host.code_folders.lock().unwrap() = vec![dir.path().into()];
        // As in a container: no side question about each write, and what would ask is allowed.
        asked.unwatched = Some(Unwatched::Container);
        *host.answer.lock().unwrap() = ApprovalDecision::Once;
        asked.workdir = Some(dir.path().display().to_string());
        (host, model, asked)
    };

    let dir = project();
    let (host, model, asked) = prepared(&dir);
    assert_eq!(run(&host, &asked).await, Ok(false));
    assert!(
        dir.path().join("f5.go").exists(),
        "the writes ran: {:?}",
        super::turn_tests::tool_ends(&host)
    );
    assert_eq!(model.requests().len(), 9);
    // After the sixth change, the next request says so, with the project's command.
    assert!(!history(&model, 5).contains("no test has run yet"));
    let reminder = history(&model, 6);
    assert!(
        reminder.contains("6 file change(s) so far and no test has run yet. Run `go test ./...`"),
        "{reminder}"
    );
    // The check carries the fact, and the summary after it is asked for the run once.
    let saved = texts(&host);
    let check = saved.iter().find(|t| t.starts_with("[Automatic check"));
    assert!(check.unwrap().contains("Tests: 6 file change(s) so far"));
    assert!(history(&model, 8).contains("The run would end here, with 6 file change(s)"));
    assert!(saved.iter().all(|text| !text.contains(NOTE)), "{saved:?}");
    assert_eq!(saved.last().unwrap(), SUMMARY);

    // Left out, the run ends at the summary after the check.
    let dir = project();
    let (host, model, mut asked) = prepared(&dir);
    asked.without = vec![WITHOUT_TEST_GATE.to_string()];
    assert_eq!(run(&host, &asked).await, Ok(false));
    assert_eq!(model.requests().len(), 8);
    assert!(!history(&model, 6).contains("no test has run yet"));
}

/// A provider that fails inside the stream with an error it does not mark as passing
/// ("Model is not available"): where nobody watches, the call is made again; in a chat the
/// turn ends with the error, for the person to press Continue.
#[tokio::test]
async fn a_provider_failure_does_not_end_a_run_nobody_watches() {
    let fails = || vec![MockStreamEvent::error("Model is not available.")];
    let (host, model, asked) = unwatched(vec![fails(), says(CLAIM), says(SUMMARY)]);
    assert_eq!(run(&host, &asked).await, Ok(false));
    assert_eq!(model.requests().len(), 3);
    assert_eq!(texts(&host).last().unwrap(), SUMMARY);

    let (host, model, mut asked) = unwatched(vec![fails(), says("never asked for")]);
    asked.unwatched = None;
    assert!(run(&host, &asked).await.is_err());
    assert_eq!(model.requests().len(), 1);
}

/// Before a run nobody watches ends, the model reads the task against the diff with nothing
/// else in its context, and what it lists joins the check; left out, no such call is made.
#[tokio::test]
async fn the_changes_are_read_against_the_task_before_the_run_ends() {
    let repository = || {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("kv.proto"), "message Pair {}\n").unwrap();
        let git = |args: &[&str]| {
            let done = cortex_machines::task_shell::host_git_at(dir.path())
                .args(["-c", "user.name=t", "-c", "user.email=test"])
                .args(args)
                .output()
                .unwrap();
            assert!(done.status.success(), "{done:?}");
        };
        git(&["init", "-q"]);
        git(&["add", "."]);
        git(&["commit", "-q", "-m", "start"]);
        dir
    };
    let write = || {
        calls(
            "filesystem__fs_write",
            json!({ "path": "kv.proto", "content": "message Pair { string val = 1; }\n" }),
        )
    };
    let prepared = |dir: &tempfile::TempDir, turns| {
        let (host, model, mut asked) = unwatched(turns);
        host.registry
            .register(crate::tools::connectors::FilesystemConnector::new(
                Vec::new(),
                false,
            ));
        *host.code_folders.lock().unwrap() = vec![dir.path().into()];
        asked.unwatched = Some(Unwatched::Container);
        *host.answer.lock().unwrap() = ApprovalDecision::Once;
        asked.workdir = Some(dir.path().display().to_string());
        (host, model, asked)
    };

    // The review's own call is streamed like a step's, and its list joins the check.
    let dir = repository();
    let gap = "- \"repeated\": the field is not repeated";
    let turns = vec![write(), says(CLAIM), says(gap), says(SUMMARY)];
    let (host, model, mut asked) = prepared(&dir, turns);
    asked.review = true;
    assert_eq!(run(&host, &asked).await, Ok(false));
    assert_eq!(model.requests().len(), 4, "{:#?}", texts(&host));
    // The reviewer saw the task and the diff, and nothing of the work.
    let review = history(&model, 2);
    assert!(review.contains("## Task"), "{review}");
    assert!(review.contains("string val = 1"), "{review}");
    assert!(!review.contains("the server is running"), "{review}");
    let checked = history(&model, 3);
    assert!(checked.contains("the field is not repeated"), "{checked}");
    assert_eq!(texts(&host).last().unwrap(), SUMMARY);

    let dir = repository();
    let (host, model, mut asked) = prepared(&dir, vec![write(), says(CLAIM), says(SUMMARY)]);
    asked.review = false;
    assert_eq!(run(&host, &asked).await, Ok(false));
    assert_eq!(model.requests().len(), 3);
}

#[tokio::test]
async fn a_run_out_of_time_ends_with_its_answer_and_no_further_check() {
    // A limit so short that the first step is already the last one.
    let (host, model, mut asked) = unwatched(vec![says(CLAIM)]);
    asked.time_limit = Some(std::time::Duration::from_nanos(1));
    assert_eq!(run(&host, &asked).await, Ok(false));
    assert_eq!(
        model.requests().len(),
        1,
        "no check, no review, no second step"
    );
    let system = format!("{:?}", model.requests()[0]);
    assert!(
        system.contains("reached its cost or time limit"),
        "{system}"
    );
    assert_eq!(texts(&host).last().unwrap(), CLAIM);
}

#[tokio::test]
async fn a_run_with_time_to_spare_hears_nothing_of_its_limit_and_checks_as_before() {
    let (host, model, mut asked) = unwatched(vec![plan(), says(CLAIM), says(SUMMARY)]);
    asked.time_limit = Some(std::time::Duration::from_secs(3600));
    assert_eq!(run(&host, &asked).await, Ok(false));
    assert_eq!(model.requests().len(), 3);
    let requests = format!("{:?}", model.requests());
    assert!(!requests.contains("minutes are"), "{requests}");
}

#[tokio::test]
async fn a_plain_question_is_sent_nothing_more() {
    let host = Arc::new(TestHost::new());
    let model = MockCompletionModel::from_stream_turns(vec![says("Hello.")]);
    host.model("mock/main", model.clone().erase());
    run(&host, &request("Hello", ApprovalMode::Auto))
        .await
        .unwrap();
    assert_eq!(model.requests().len(), 1);
    assert!(!serde_json::to_string(&model.requests()[0])
        .unwrap()
        .contains(NOTE));
}

/// A reply of `text` that the model's output limit cut.
fn cut(text: &str) -> Vec<MockStreamEvent> {
    let mut finish = rig_core::test_utils::mock_final(Default::default());
    finish.reason = Some(FinishReason::Length);
    let text = (!text.is_empty()).then(|| MockStreamEvent::text(text));
    text.into_iter()
        .chain([MockStreamEvent::FinalResponse(finish)])
        .collect()
}

#[tokio::test]
async fn a_reply_cut_at_the_output_limit_is_not_the_answer() {
    let host = Arc::new(TestHost::new());
    let model = MockCompletionModel::from_stream_turns(vec![cut("Half of"), cut(""), says("All.")]);
    host.model("mock/main", model.clone().erase());
    assert_eq!(
        run(&host, &request("Write a list.", ApprovalMode::Auto)).await,
        Ok(false)
    );
    assert_eq!(model.requests().len(), 3);
    assert!(!history(&model, 0).contains(NOTE));
    for n in [1, 2] {
        let sent = serde_json::to_string(&model.requests()[n]).unwrap();
        assert!(sent.contains("was cut there"), "{sent}");
        assert!(sent.contains("Half of"), "what the person saw is kept");
    }
    // The tool the note names waits in a lean request, and is there once it is named.
    let has_canvas = |n: usize| {
        let tools = &model.requests()[n].tools;
        tools.iter().any(|t| t.name == *builtins::CANVAS)
    };
    assert!(!has_canvas(0) && has_canvas(1));
    // The note is not saved, and neither is the reply of which nothing arrived.
    assert_eq!(texts(&host), ["Write a list.", "Half of", "All."]);
}

/// After a tool's result the app's note is a message of its own: inside the result a model takes it
/// for the tool's words. A service that refuses that order gets the note inside, at once.
#[tokio::test]
async fn a_note_after_a_result_is_its_own_message_unless_the_service_refuses() {
    let host = Arc::new(TestHost::new());
    let refusal = "Conversation roles must alternate user/assistant/user/assistant/...";
    let refused = vec![MockStreamEvent::Error(MockError::provider(refusal))];
    let turns = vec![plan(), cut(""), refused, says("All.")];
    let model = MockCompletionModel::from_stream_turns(turns);
    host.model("mock/main", model.clone().erase());
    let asked = request("Write a list.", ApprovalMode::Auto);
    assert_eq!(run(&host, &asked).await, Ok(false));
    let last = |n: usize| model.requests()[n].chat_history.last().unwrap().clone();
    let in_own_words = |n: usize| context::message_text(&last(n)).starts_with(NOTE);
    assert!(in_own_words(2) && !in_own_words(3));
    assert!(serde_json::to_string(&last(3)).unwrap().contains(NOTE));
    assert!(!history(&model, 3).contains("Message from the user"));
    assert_eq!(texts(&host), ["Write a list.", "", "", "All."]);
}

#[tokio::test]
async fn a_turn_whose_replies_are_all_cut_says_that_the_answer_is_incomplete() {
    let host = Arc::new(TestHost::new());
    let model = MockCompletionModel::from_stream_turns((1..=4).map(|n| cut(&format!("Part {n}"))));
    host.model("mock/main", model.clone().erase());
    run(&host, &request("Write a list.", ApprovalMode::Auto))
        .await
        .unwrap();
    assert_eq!(model.requests().len(), 4);
    let events = host.events();
    let said = |event: &&ChatEvent| matches!(event, ChatEvent::Notice { text, .. } if text.contains("is incomplete"));
    assert_eq!(events.iter().filter(said).count(), 1);
}

/// The limit can fall inside a call: the model is told so and goes on in parts, and the person
/// gets what it makes then.
#[tokio::test]
async fn a_call_cut_at_the_output_limit_goes_on_in_parts() {
    let host = Arc::new(TestHost::new());
    let mut half = vec![
        MockStreamEvent::tool_call_name_delta("c1", builtins::CANVAS),
        MockStreamEvent::tool_call_arguments_delta("c1", r#"{"kind":"app","content":"<html>half"#),
        MockStreamEvent::tool_call_end("c1"),
    ];
    half.extend(cut(""));
    let small = serde_json::json!({ "kind": "app", "title": "Small", "content": "<html><body>Small</body></html>" });
    let model = MockCompletionModel::from_stream_turns(vec![
        half,
        calls(builtins::CANVAS, small),
        says("Done."),
    ]);
    host.model("mock/main", model.clone().erase());
    run(&host, &request("Make an app.", ApprovalMode::Auto))
        .await
        .unwrap();
    assert_eq!(model.requests().len(), 3);
    assert!(history(&model, 1).contains("stop before their end"));
    let kept = crate::chat::outputs::all(&host.config_dir().unwrap());
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].title, "Small");
}

/// The model sees only the start of a long app: it reads the part it wants, then changes it.
#[tokio::test]
async fn a_part_of_a_long_app_is_read_and_then_changed() {
    let host = Arc::new(TestHost::new());
    let dir = host.config_dir().unwrap();
    let lines: String = (1..=2_000).map(|n| format!("<p>row {n}</p>\n")).collect();
    let long = format!("<html><body>\n{lines}</body></html>");
    let canvas = canvas::write_kind(
        &dir,
        "chat-1",
        None,
        Some("Rows"),
        &long,
        "assistant",
        Some("app"),
    )
    .unwrap();
    let read = json!({ "id": canvas.id, "read": { "find": "row 1500<" }, "edits": [] });
    let edit = json!({ "op": "replace", "find": "row 1500<", "with": "row 1500 is new<" });
    let model = MockCompletionModel::from_stream_turns(vec![
        calls(builtins::CANVAS, read),
        calls(
            builtins::CANVAS,
            json!({ "id": canvas.id, "edits": [edit] }),
        ),
        says("Changed."),
    ]);
    host.model("mock/main", model.clone().erase());
    run(&host, &request("Change row 1500.", ApprovalMode::Auto))
        .await
        .unwrap();
    let first = serde_json::to_string(&model.requests()[0]).unwrap();
    assert!(first.contains("are not shown here") && !first.contains("row 1500<"));
    let seen = history(&model, 1);
    assert!(
        seen.contains("row 1490<") && seen.contains("row 1510<"),
        "{seen}"
    );
    let changed = canvas::load(&dir, &canvas.id).unwrap();
    assert!(changed.content().contains("row 1500 is new<"));
    assert_eq!(changed.versions.len(), 2, "reading saved no version");
}

#[tokio::test]
async fn cut_replies_do_not_go_on_for_ever() {
    let host = Arc::new(TestHost::new());
    let model = MockCompletionModel::from_stream_turns(vec![cut("Part."); 8]);
    host.model("mock/main", model.clone().erase());
    run(&host, &request("Write a list.", ApprovalMode::Auto))
        .await
        .unwrap();
    assert_eq!(model.requests().len(), 1 + cortex_kernel::finish::MAX_CUTS);
}

#[tokio::test]
async fn a_page_written_in_the_message_is_kept_as_an_app() {
    let filler = "x".repeat(4_000);
    let page = format!("<!doctype html>\n<html><script>/* {filler} */</script></html>");
    let code = format!("Copy this to a file:\n```html\n{page}\n```\n");
    let host = Arc::new(TestHost::new());
    let model = MockCompletionModel::from_stream_turns(vec![says(&code), says("It is ready.")]);
    host.model("mock/main", model.clone().erase());
    assert_eq!(
        run(&host, &request("Make me a clock.", ApprovalMode::Auto)).await,
        Ok(false)
    );
    assert_eq!(model.requests().len(), 2);
    let dir = host.config_dir().unwrap();
    let made = crate::chat::outputs::all(&dir);
    assert_eq!(made.len(), 1, "one app was made: {made:?}");
    let saved = serde_json::to_string(&model.requests()[1]).unwrap();
    assert!(saved.contains("is now the app above"), "{saved}");
    assert!(
        !texts(&host).concat().contains("```"),
        "the code left the message"
    );
    assert_eq!(texts(&host).last().unwrap(), "It is ready.");
}

#[tokio::test]
async fn a_page_left_in_the_work_folder_is_kept_as_an_app() {
    let mut host = Arc::new(TestHost::new());
    // The page is made while a tool runs, as code it ran would do.
    Arc::get_mut(&mut host).unwrap().on_emit = Some(|host, event| {
        if matches!(event, ChatEvent::ToolStart { name, .. } if name == builtins::USAGE_STATS) {
            let dir = host.config_dir().unwrap();
            let work = crate::chat::sandbox::workspace(&dir, "chat-1").unwrap();
            std::fs::create_dir_all(&work).unwrap();
            let script = format!("<script>/* {} */</script>", "x".repeat(4_000));
            let page = format!("<!doctype html><html><title>Clock</title>{script}</html>");
            std::fs::write(work.join("clock.html"), page).unwrap();
        }
    });
    let model = MockCompletionModel::from_stream_turns(vec![
        calls(builtins::USAGE_STATS, json!({})),
        says("It is in clock.html."),
        says("It is ready."),
        says("Nothing else."),
    ]);
    host.model("mock/main", model.clone().erase());
    let ask = request("Make me a clock.", ApprovalMode::Auto);
    assert_eq!(run(&host, &ask).await, Ok(false));
    assert_eq!(model.requests().len(), 3, "one more reply, once");
    let made = crate::chat::outputs::all(&host.config_dir().unwrap());
    assert!(
        made.iter().any(|o| o.kind == "app" && o.title == "Clock"),
        "{made:?}"
    );
}
