//! Whole turns against scripted models, through a test [`Host`]: what the engine streams, which
//! tools it runs, what it asks the user, and how it recovers. They pin today's behaviour so the
//! loop can be taken apart safely.

use std::sync::Arc;

use rig_core::completion::Usage;
use rig_core::test_utils::{mock_final, MockCompletionModel, MockError, MockStreamEvent};
use serde_json::json;

use super::*;
use crate::chat::events::RetryReason;
use crate::chat::host::testing::TestHost;
use crate::tools::registry::ApprovalDecision;

const MODEL: &str = "mock/main";
pub(super) const BACKUP: &str = "mock/backup";

/// A separate model reviews: `reviewer` answers every review.
pub(super) fn with_reviewer(host: &TestHost, verdict: &str) -> MockCompletionModel {
    with_reviewer_saying(host, &[verdict; 4])
}

/// [`with_reviewer`] with one answer for each time it is asked.
pub(super) fn with_reviewer_saying(host: &TestHost, answers: &[&str]) -> MockCompletionModel {
    let answers = answers.iter().copied();
    let reviewer =
        MockCompletionModel::from_turns(answers.map(rig_core::test_utils::MockTurn::text));
    host.model("mock/review", reviewer.clone().erase());
    let mut providers = crate::chat::providers::load(host.dir.path());
    providers.review_model = Some("mock/review".into());
    crate::chat::providers::save(host.dir.path(), &providers).unwrap();
    reviewer
}

pub(super) fn request(text: &str, approval: ApprovalMode) -> TurnRequest {
    TurnRequest {
        conversation_id: "chat-1".into(),
        text: text.into(),
        model: MODEL.into(),
        speed: Speed::Fast,
        approval,
        project_id: None,
        images: Vec::new(),
        edit_index: None,
        temporary: false,
        agent_id: None,
        resume: false,
        stop_key: None,
        workdir: None,
        folders: Vec::new(),
        carried: Vec::new(),
        own: false,
        connectors: None,
        project_review: None,
        project_task_id: None,
        project_agent: None,
        chosen_model: None,
        route_notes: Vec::new(),
        route: None,
        tools_off: Vec::new(),
        max_steps: None,
        only_tools: None,
        system: None,
        skills_off: Vec::new(),
        facts_off: Vec::new(),
        pages_off: Vec::new(),
        instructions_off: false,
        ui_language: None,
        unwatched: None,
        without: Vec::new(),
        time_limit: None,
        fold_at: None,
        review: false,
    }
}

pub(super) fn end() -> MockStreamEvent {
    MockStreamEvent::FinalResponse(mock_final(Usage::default()))
}

pub(super) fn says(text: &str) -> Vec<MockStreamEvent> {
    vec![MockStreamEvent::text(text), end()]
}

pub(super) fn calls(name: &str, arguments: serde_json::Value) -> Vec<MockStreamEvent> {
    vec![MockStreamEvent::tool_call("call-1", name, arguments), end()]
}

/// A host serving `turns` from the main model; the mock is returned to read what it was sent.
pub(super) fn host_with(turns: Vec<Vec<MockStreamEvent>>) -> (Arc<TestHost>, MockCompletionModel) {
    let host = Arc::new(TestHost::new());
    let model = MockCompletionModel::from_stream_turns(turns);
    host.model(MODEL, model.clone().erase());
    (host, model)
}

pub(super) async fn run(host: &Arc<TestHost>, request: &TurnRequest) -> Result<bool, String> {
    let cancel = host
        .state
        .begin(&request.conversation_id)
        .expect("no turn running");
    let dyn_host: Arc<dyn Host> = host.clone();
    let outcome = turn(&dyn_host, request, cancel).await;
    host.state.finish(&request.conversation_id);
    outcome.map_err(String::from)
}

pub(super) fn saved(host: &TestHost) -> Conversation {
    store::load_conversation(host.dir.path(), "chat-1").expect("conversation saved")
}

#[tokio::test]
async fn an_announcement_is_unverified_but_a_read_only_answer_needs_no_diff() {
    for (answer, expected) in [
        (
            "Let me check the file:",
            Finish::Unverified(crate::chat::code::Unverified::Announcement),
        ),
        ("The entry point is main.", Finish::Verified),
    ] {
        let (host, _) = host_with(vec![says(answer)]);
        let request = request("Where is the entry point?", ApprovalMode::Ask);
        let cancel = host.state.begin(&request.conversation_id).unwrap();
        assert_eq!(run_turn_on(host, request, cancel).await, expected);
    }
}

#[tokio::test]
async fn activity_days_only_records_submissions() {
    let (host, _) = host_with(vec![says("First"), says("Edited")]);
    let mut ask = request("Hello", ApprovalMode::Auto);
    run(&host, &ask).await.unwrap();
    ask.edit_index = Some(0);
    ask.text = "Changed".into();
    run(&host, &ask).await.unwrap();
    ask.edit_index = Some(999);
    assert!(run(&host, &ask).await.is_err());
    let mut chat = saved(&host);
    chat.title = "Renamed".into();
    store::save_conversation(host.dir.path(), &chat).unwrap();
    cortex_store::activity_days::change(host.dir.path(), |h| {
        assert_eq!(h.events.len(), 1);
        ((), false)
    })
    .unwrap();
}

#[tokio::test]
async fn agent_run_details_stay_with_the_first_turn() {
    let (host, _) = host_with(vec![]);
    let dir = host.dir.path();
    let mut agent = agents::templates().remove(0);
    agent.id = "careful".into();
    agent.machine = None;
    agents::save(dir, agent).unwrap();
    let mut chat = Conversation::new("chat-1".into(), None, None);
    chat.agent_id = Some("careful".into());
    store::save_conversation(dir, &chat).unwrap();
    let mut asked = request("First", ApprovalMode::Auto);
    asked.speed = Speed::Deep;
    let dyn_host: Arc<dyn Host> = host.clone();
    prepare_conversation(&dyn_host, &asked, dir).await.unwrap();
    let start = store::RunStart {
        attribution: None,
        model: MODEL.into(),
        effort: Speed::Deep,
        place: store::RunPlace::Computer,
    };
    assert_eq!(saved(&host).run_start.as_ref(), Some(&start));
    asked.model = "other/model".into();
    asked.speed = Speed::Fast;
    prepare_conversation(&dyn_host, &asked, dir).await.unwrap();
    let mut chat = saved(&host);
    assert_eq!(cortex_store::index::summarize(&chat).run_start, Some(start));

    chat.run_start = None;
    store::save_conversation(dir, &chat).unwrap();
    prepare_conversation(&dyn_host, &asked, dir).await.unwrap();
    assert!(saved(&host).run_start.is_none());
}

pub(super) fn tool_ends(host: &TestHost) -> Vec<(String, bool)> {
    host.events()
        .into_iter()
        .filter_map(|e| match e {
            ChatEvent::ToolEnd {
                output, is_error, ..
            } => Some((output, is_error)),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn a_plain_answer_streams_and_is_saved() {
    let (host, model) = host_with(vec![says("Hello there.")]);
    assert_eq!(
        run(&host, &request("Hi", ApprovalMode::Ask)).await,
        Ok(false)
    );
    assert_eq!(host.streamed_text(), "Hello there.");
    let c = saved(&host);
    assert_eq!(c.messages.len(), 2);
    assert_eq!(context::message_text(&c.messages[1]), "Hello there.");
    // The model was offered the built-in tools and told the date.
    let sent = &model.requests()[0];
    assert!(sent.tools.iter().any(|t| t.name == builtins::WEB_SEARCH));
    assert!(serde_json::to_string(sent).unwrap().contains("Today is"));
}

#[tokio::test]
async fn a_tool_call_runs_and_its_result_goes_back_to_the_model() {
    let (host, model) = host_with(vec![
        calls(builtins::UPDATE_PLAN, json!({ "steps": ["Look", "Fix"] })),
        says("Planned."),
    ]);
    assert_eq!(
        run(&host, &request("Plan it", ApprovalMode::Ask)).await,
        Ok(false)
    );
    assert_eq!(
        tool_ends(&host),
        vec![("Plan shown to the user (2 steps).".to_string(), false)]
    );
    assert_eq!(host.streamed_text(), "Planned.");
    // The second request carried the tool's result.
    let second = serde_json::to_string(&model.requests()[1].chat_history).unwrap();
    assert!(second.contains("Plan shown to the user"), "{second}");
    // prompt, call, result, answer
    assert_eq!(saved(&host).messages.len(), 4);
}

#[tokio::test]
async fn a_change_asks_in_ask_mode_and_a_declined_one_does_not_run() {
    let schedule =
        json!({ "title": "News", "prompt": "Brief me", "frequency": "daily", "time": "09:00" });
    let (host, _) = host_with(vec![
        calls(builtins::SCHEDULE_TASK, schedule),
        says("Understood."),
    ]);
    assert_eq!(
        run(&host, &request("Every day", ApprovalMode::Ask)).await,
        Ok(false)
    );
    assert_eq!(
        host.approvals.lock().unwrap().clone(),
        vec![builtins::SCHEDULE_TASK.to_string()]
    );
    let ends = tool_ends(&host);
    assert!(ends[0].1 && ends[0].0.contains("declined"), "{ends:?}");
    assert!(tasks::load(host.dir.path()).is_empty());
}

#[tokio::test]
async fn plan_mode_refuses_a_change_without_asking() {
    let schedule =
        json!({ "title": "News", "prompt": "Brief me", "frequency": "daily", "time": "09:00" });
    let (host, _) = host_with(vec![
        calls(builtins::SCHEDULE_TASK, schedule),
        says("Here is the plan."),
    ]);
    assert_eq!(
        run(&host, &request("Every day", ApprovalMode::Plan)).await,
        Ok(false)
    );
    assert!(host.approvals.lock().unwrap().is_empty());
    let ends = tool_ends(&host);
    assert!(ends[0].1 && ends[0].0.starts_with("Plan mode"), "{ends:?}");
    assert!(tasks::load(host.dir.path()).is_empty());
}

#[tokio::test]
async fn guidance_sent_during_a_turn_joins_the_conversation() {
    let (host, model) = host_with(vec![says("Noted both.")]);
    let request = request("Write a haiku", ApprovalMode::Ask);
    let cancel = host.state.begin("chat-1").unwrap();
    assert!(host.state.steer("chat-1", "about autumn".into(), true));
    let dyn_host: Arc<dyn Host> = host.clone();
    assert!(matches!(turn(&dyn_host, &request, cancel).await, Ok(false)));
    host.state.finish("chat-1");
    assert!(host
        .events()
        .iter()
        .any(|e| matches!(e, ChatEvent::Steered { text, .. } if text == "about autumn")));
    let sent = serde_json::to_string(&model.requests()[0]).unwrap();
    assert!(
        sent.contains("(Sent while you were working) about autumn"),
        "{sent}"
    );
}

#[tokio::test]
async fn a_long_call_says_how_many_lines_are_written() {
    let call = r##"{"language":"python","code":"a = 1\nb = 2\nprint(a + b)"}"##;
    let (start, rest) = call.split_at(40);
    let (host, _) = host_with(vec![vec![
        MockStreamEvent::tool_call_name_delta("call-1", builtins::UPDATE_PLAN),
        MockStreamEvent::tool_call_arguments_delta("call-1", start),
        MockStreamEvent::tool_call_arguments_delta("call-1", rest),
        MockStreamEvent::Error(MockError::provider("the provider is down")),
    ]]);
    let _ = run(&host, &request("Add them up", ApprovalMode::Auto)).await;
    let counted: Vec<_> = host
        .events()
        .into_iter()
        .filter_map(|e| match e {
            ChatEvent::ToolPending { name, lines, .. } => Some((name, lines)),
            _ => None,
        })
        .collect();
    assert_eq!(
        counted[..2],
        [
            (builtins::UPDATE_PLAN.to_string(), 1),
            (builtins::UPDATE_PLAN.to_string(), 2)
        ]
    );
    assert!(
        !serde_json::to_string(&host.events())
            .unwrap()
            .contains("print("),
        "only the number is sent"
    );
}

#[tokio::test]
async fn a_failing_model_hands_over_to_the_backup_once() {
    let (host, _) = host_with(vec![vec![MockStreamEvent::Error(MockError::provider(
        "the provider is down",
    ))]]);
    host.model(
        BACKUP,
        MockCompletionModel::from_stream_turns(vec![says("From the backup.")]).erase(),
    );
    providers::save(
        host.dir.path(),
        &providers::ProvidersFile {
            backup_model: Some(BACKUP.into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(
        run(&host, &request("Hi", ApprovalMode::Ask)).await,
        Ok(false)
    );
    assert_eq!(host.streamed_text(), "From the backup.");
    assert!(host.events().iter().any(
        |e| matches!(e, ChatEvent::Notice { text, .. } if text.contains("continuing with backup"))
    ));
}

#[tokio::test]
async fn what_a_person_changes_while_a_reply_is_written_is_not_written_over() {
    let (mut host, _) = host_with(vec![vec![MockStreamEvent::Error(MockError::provider(
        "the provider is down",
    ))]]);
    host.model(
        BACKUP,
        MockCompletionModel::from_stream_turns(vec![says("From the backup.")]).erase(),
    );
    providers::save(
        host.dir.path(),
        &providers::ProvidersFile {
            backup_model: Some(BACKUP.into()),
            ..Default::default()
        },
    )
    .unwrap();
    // As the reply moves to the backup, the person picks a model and stops sharing the chat.
    Arc::get_mut(&mut host).unwrap().on_emit = Some(|host, event| {
        if matches!(event, ChatEvent::Notice { .. }) {
            let mut chat = saved(host);
            chat.model = Some("local/picked".into());
            chat.share_with_project = false;
            chat.pinned = true;
            store::save_conversation(host.dir.path(), &chat).unwrap();
        }
    });
    run(&host, &request("Hi", ApprovalMode::Ask)).await.unwrap();
    assert_eq!(host.streamed_text(), "From the backup.");
    let chat = saved(&host);
    assert_eq!(chat.model.as_deref(), Some("local/picked"));
    assert!(chat.pinned && !chat.share_with_project);
    assert_eq!(chat.messages.len(), 2);
}

#[tokio::test]
async fn a_folder_taken_off_during_a_reply_is_not_read_at_the_next_call() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("notes.txt");
    std::fs::write(&file, "the numbers").unwrap();
    let read = || calls("filesystem__fs_read", json!({ "path": file }));
    let (mut host, _) = host_with(vec![read(), read(), read(), says("Done.")]);
    host.registry
        .register(crate::tools::connectors::FilesystemConnector::new(
            Vec::new(),
            false,
        ));
    let mut chat = Conversation::new("chat-1".into(), None, None);
    chat.folders = vec![folder.path().to_str().unwrap().into()];
    store::save_conversation(host.dir.path(), &chat).unwrap();
    // Taken off once the first read is over.
    Arc::get_mut(&mut host).unwrap().on_emit = Some(|host, event| {
        if let (ChatEvent::ToolEnd { .. }, Some(dir)) = (event, saved(host).folders.first()) {
            crate::chat::code::remove_from_chat(host.dir.path(), "chat-1", dir).unwrap();
        }
    });
    run(&host, &request("Read my notes", ApprovalMode::Ask))
        .await
        .unwrap();
    let ends = tool_ends(&host);
    assert!(ends[0].0.contains("the numbers"), "{ends:?}");
    // The second and third read: the reply's own saves do not bring the folder back.
    for (output, is_error) in &ends[1..] {
        assert!(*is_error && !output.contains("the numbers"), "{output}");
    }
    assert_eq!(ends.len(), 3);
    assert!(saved(&host).folders.is_empty());
}

#[tokio::test]
async fn a_failing_model_without_a_backup_ends_the_turn_with_its_error() {
    let (host, _) = host_with(vec![vec![MockStreamEvent::Error(MockError::provider(
        "the provider is down",
    ))]]);
    let outcome = run(&host, &request("Hi", ApprovalMode::Ask)).await;
    assert!(
        outcome
            .as_ref()
            .is_err_and(|e| e.contains("the provider is down")),
        "{outcome:?}"
    );
    // The user's message is kept, so the turn can be resumed.
    assert_eq!(saved(&host).messages.len(), 1);
}

/// A model call the service answers with `status`.
pub(super) fn refused(status: u16) -> Vec<MockStreamEvent> {
    let status = reqwest::StatusCode::from_u16(status).unwrap();
    vec![MockStreamEvent::Error(MockError::ProviderResponse(
        rig_core::ProviderResponseError::new(status, "https://models.example/v1: raw detail"),
    ))]
}

/// A model call nothing answers.
pub(super) fn silence() -> Vec<MockStreamEvent> {
    vec![MockStreamEvent::Error(MockError::Stalled(
        std::time::Duration::from_secs(30),
    ))]
}

/// The retries told to the window, as (reason, attempt, attempts),
/// and `None` where the notice was taken back.
fn retries(events: &[ChatEvent]) -> Vec<Option<(RetryReason, u32, u32)>> {
    events
        .iter()
        .filter_map(|e| match e {
            ChatEvent::Retrying {
                reason,
                attempt,
                attempts,
                ..
            } => Some(Some((*reason, *attempt, *attempts))),
            ChatEvent::RetryEnded { .. } => Some(None),
            _ => None,
        })
        .collect()
}

#[tokio::test(start_paused = true)]
async fn a_retry_is_told_until_the_service_answers() {
    let (host, _) = host_with(vec![silence(), refused(429), says("Here it is.")]);
    let before = Utc::now().timestamp_millis();
    assert_eq!(
        run(&host, &request("Hi", ApprovalMode::Ask)).await,
        Ok(false)
    );
    let events = host.events();
    assert_eq!(
        retries(&events),
        [
            Some((RetryReason::Unreachable, 2, 3)),
            Some((RetryReason::Busy, 3, 3)),
            None
        ]
    );
    // The window counts down to a moment, not from when it heard.
    let until = events.iter().find_map(|e| match e {
        ChatEvent::Retrying { until, .. } => Some(*until),
        _ => None,
    });
    assert!(until.is_some_and(|at| at >= before + 2_000));
    // Nothing the provider said, nor where it is, goes with the notice.
    let told = events
        .iter()
        .filter(|e| matches!(e, ChatEvent::Retrying { .. }))
        .map(|e| serde_json::to_string(e).unwrap())
        .collect::<String>();
    assert!(!told.contains("example") && !told.contains("raw"), "{told}");
    // It is taken back before the first word.
    let ended = events
        .iter()
        .position(|e| matches!(e, ChatEvent::RetryEnded { .. }));
    let words = events
        .iter()
        .position(|e| matches!(e, ChatEvent::Text { .. }));
    assert!(ended < words, "{events:?}");
}

#[tokio::test]
async fn an_answer_at_once_tells_of_no_retry() {
    let (host, _) = host_with(vec![says("Here it is.")]);
    run(&host, &request("Hi", ApprovalMode::Ask)).await.unwrap();
    assert_eq!(retries(&host.events()), []);
}

#[tokio::test(start_paused = true)]
async fn the_last_failure_ends_the_turn_with_its_error() {
    let (host, model) = host_with(vec![refused(500), refused(502), refused(500)]);
    let outcome = run(&host, &request("Hi", ApprovalMode::Ask)).await;
    assert!(outcome.is_err(), "{outcome:?}");
    assert_eq!(model.requests().len(), 3);
    assert_eq!(
        retries(&host.events()),
        [
            Some((RetryReason::Failing, 2, 3)),
            Some((RetryReason::Unreachable, 3, 3))
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn the_backup_taking_over_ends_the_notice() {
    let (host, _) = host_with(vec![refused(503), refused(503), refused(503)]);
    host.model(
        BACKUP,
        MockCompletionModel::from_stream_turns(vec![says("From the backup.")]).erase(),
    );
    let file = providers::ProvidersFile {
        backup_model: Some(BACKUP.into()),
        ..Default::default()
    };
    providers::save(host.dir.path(), &file).unwrap();
    run(&host, &request("Hi", ApprovalMode::Ask)).await.unwrap();
    assert_eq!(host.streamed_text(), "From the backup.");
    assert_eq!(
        retries(&host.events()),
        [
            Some((RetryReason::Busy, 2, 3)),
            Some((RetryReason::Busy, 3, 3)),
            None
        ]
    );
}

/// A service's refusal that says the account is empty, as OpenAI words it on a 429.
fn empty_account() -> Vec<MockStreamEvent> {
    vec![MockStreamEvent::Error(MockError::ProviderResponse(
        rig_core::ProviderResponseError::new(
            reqwest::StatusCode::TOO_MANY_REQUESTS,
            r#"{"error":{"code":"insufficient_quota","message":"You exceeded your current quota"}}"#,
        ),
    ))]
}

/// The models the turn's error event names.
fn failed_models(events: &[ChatEvent]) -> Option<Vec<String>> {
    events.iter().find_map(|e| match e {
        ChatEvent::Error { failed, .. } => Some(failed.clone()),
        _ => None,
    })
}

#[tokio::test(start_paused = true)]
async fn an_empty_account_is_not_asked_again() {
    let (host, model) = host_with(vec![empty_account(), says("Never asked.")]);
    let request = request("Hi", ApprovalMode::Ask);
    run_turn_on(host.clone(), request.clone(), watch::channel(false).1).await;
    assert_eq!(model.requests().len(), 1);
    assert_eq!(retries(&host.events()), []);
    assert_eq!(failed_models(&host.events()), Some(vec![request.model]));
}

#[tokio::test(start_paused = true)]
async fn an_empty_account_goes_straight_to_the_backup() {
    let (host, model) = host_with(vec![empty_account()]);
    host.model(
        BACKUP,
        MockCompletionModel::from_stream_turns(vec![empty_account()]).erase(),
    );
    let file = providers::ProvidersFile {
        backup_model: Some(BACKUP.into()),
        ..Default::default()
    };
    providers::save(host.dir.path(), &file).unwrap();
    let request = request("Hi", ApprovalMode::Ask);
    run_turn_on(host.clone(), request.clone(), watch::channel(false).1).await;
    assert_eq!(model.requests().len(), 1);
    assert_eq!(retries(&host.events()), []);
    assert_eq!(
        failed_models(&host.events()),
        Some(vec![request.model, BACKUP.to_string()])
    );
}

/// Stop does not sit out the wait: the paused clock would jump past it only if nothing else
/// could run, and the second call is never made.
#[tokio::test(start_paused = true)]
async fn stop_during_the_wait_ends_the_turn_at_once() {
    let (host, model) = host_with(vec![silence(), says("Too late.")]);
    let request = request("Hi", ApprovalMode::Ask);
    let cancel = host.state.begin("chat-1").unwrap();
    let started = tokio::time::Instant::now();
    let dyn_host: Arc<dyn Host> = host.clone();
    let stop = async {
        while retries(&host.events()).is_empty() {
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        assert!(host.state.cancel("chat-1"));
    };
    let (outcome, ()) = tokio::join!(turn(&dyn_host, &request, cancel), stop);
    host.state.finish("chat-1");
    assert!(matches!(outcome, Ok(true)));
    assert!(started.elapsed() < std::time::Duration::from_secs(1));
    assert_eq!(model.requests().len(), 1);
    assert_eq!(host.streamed_text(), "");
    // The question is kept, to be answered later.
    assert_eq!(saved(&host).messages.len(), 1);
}

/// A chat opened again says how its last turn ended, and a message the turn never took is not
/// picked up by the next one.
#[tokio::test(start_paused = true)]
async fn a_turn_without_an_answer_keeps_how_it_ended() {
    let (host, _) = host_with(vec![
        refused(429),
        refused(429),
        refused(429),
        silence(),
        says("Here."),
    ]);
    let dyn_host: Arc<dyn Host> = host.clone();
    let ended = || store::view(&saved(&host)).unanswered;

    let cancel = host.state.begin("chat-1").unwrap();
    let request = request("Hi", ApprovalMode::Ask);
    let first = run_turn_on(dyn_host.clone(), request.clone(), cancel);
    // The last call fails at once, so the guidance goes in just before it.
    tokio::join!(first, async {
        while retries(&host.events()).len() < 2 {
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        assert!(host.state.steer("chat-1", "in French".into(), true));
    });
    let shown = host.events().into_iter().find_map(|e| match e {
        ChatEvent::Error { message, .. } => Some(message),
        _ => None,
    });
    assert_eq!(
        ended(),
        shown.map(|message| store::Unanswered::Failed {
            message,
            models: vec![MODEL.into()]
        })
    );

    let resume = TurnRequest {
        text: String::new(),
        resume: true,
        ..request
    };
    let cancel = host.state.begin("chat-1").unwrap();
    let stop = async {
        while retries(&host.events()).len() < 3 {
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        host.state.cancel("chat-1");
    };
    tokio::join!(run_turn_on(dyn_host.clone(), resume.clone(), cancel), stop);
    assert_eq!(ended(), Some(store::Unanswered::Stopped));

    let cancel = host.state.begin("chat-1").unwrap();
    run_turn_on(dyn_host, resume, cancel).await;
    assert_eq!(ended(), None);
    let chat = serde_json::to_string(&saved(&host).messages).unwrap();
    assert!(
        chat.contains("Here.") && !chat.contains("in French"),
        "{chat}"
    );
}

/// The window drops its copy when it hears that guidance was delivered: the disk has it by then.
#[tokio::test]
async fn delivered_guidance_is_already_saved() {
    let (host, _) = host_with(vec![]);
    let dyn_host: Arc<dyn Host> = host.clone();
    let _turn = host.state.begin("chat-1").unwrap();
    assert!(host.state.steer("chat-1", "about autumn".into(), true));
    let mut chat = Conversation::new("chat-1".into(), None, None);
    chat.messages.push(Message::user("Write a haiku"));
    take_steering(&dyn_host, "chat-1", &mut chat, host.dir.path()).unwrap();
    assert_eq!(saved(&host).messages.len(), 2);
    assert!(matches!(&host.events()[..], [ChatEvent::Steered { .. }]));
}

/// A worker's retries show on its row, which then says again what the worker was doing.
#[tokio::test(start_paused = true)]
async fn a_worker_tells_of_its_retry_on_its_row() {
    let delegate = json!({ "tasks": [{ "title": "Dates", "instructions": "Look it up." }] });
    let (host, _) = host_with(vec![
        calls(builtins::DELEGATE, delegate),
        refused(429),
        says("The release is planned for March, according to the project's own roadmap page."),
        says("In March."),
    ]);
    run(&host, &request("When is it out?", ApprovalMode::Ask))
        .await
        .unwrap();
    let events = host.events();
    let rows: Vec<&str> = events
        .iter()
        .filter_map(|e| match e {
            ChatEvent::Subagent { activity, .. } => Some(activity.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(
        rows,
        [
            "Starting",
            "The model’s service is busy. Trying again (2 of 3)…",
            "Starting",
            "Done"
        ]
    );
    // The chat's own line is not the worker's.
    assert_eq!(retries(&events), []);
}

#[test]
fn a_failed_call_is_told_apart_by_what_the_person_can_expect() {
    use rig_core::{ProviderError, ProviderResponseError};
    let status = |code: u16| {
        ProviderError::from_http_response(reqwest::StatusCode::from_u16(code).unwrap(), "{}")
    };
    let coded = |code: &str| {
        ProviderError::ProviderResponse(
            ProviderResponseError::without_status("{}").with_code(Some(code.into())),
        )
    };
    for (error, reason) in [
        (ProviderError::Truncated, RetryReason::Unreachable),
        (status(504), RetryReason::Unreachable),
        (status(429), RetryReason::Busy),
        (status(529), RetryReason::Busy),
        (coded("rate_limit_exceeded"), RetryReason::Busy),
        (coded("overloaded_error"), RetryReason::Busy),
        (coded("ThrottlingException"), RetryReason::Busy),
        (coded("server_error"), RetryReason::Failing),
        (status(500), RetryReason::Failing),
    ] {
        assert_eq!(super::retry::retry_reason(&error), reason, "{error}");
    }
}

/// A conversation past the compaction threshold whose summary fails is not summarized again on
/// every step of the same turn.
#[tokio::test]
async fn a_failed_summary_is_tried_once_per_turn() {
    let (host, _) = host_with(vec![
        calls(builtins::UPDATE_PLAN, json!({ "steps": ["One"] })),
        says("Done."),
    ]);
    let mut c = Conversation::new("chat-1".into(), None, Some(MODEL.into()));
    for i in 0..3 {
        c.messages.push(Message::user(format!("question {i}")));
        c.messages.push(Message::assistant(format!("answer {i}")));
    }
    c.usage.context_tokens = 10_000_000;
    store::save_conversation(host.dir.path(), &c).unwrap();
    assert_eq!(
        run(&host, &request("And now?", ApprovalMode::Ask)).await,
        Ok(false)
    );
    let compactions = host
        .events()
        .iter()
        .filter(|e| matches!(e, ChatEvent::Compacting { .. }))
        .count();
    assert_eq!(compactions, 1);
    assert_eq!(host.streamed_text(), "Done.");
}

/// A `delegate` worker runs through the same loop as the chat: its tool calls pass the same
/// hooks and land in the activity log, and its report comes back to the main model.
#[tokio::test]
async fn a_delegate_worker_runs_through_the_same_loop() {
    let delegate =
        json!({ "tasks": [{ "title": "Find the release date", "instructions": "Look it up." }] });
    let mut usage = Usage::new();
    usage.input_tokens = Some(100_000);
    usage.cached_input_tokens = Some(50_000);
    usage.output_tokens = Some(10);
    let (host, model) = host_with(vec![
        // The chat delegates...
        calls(builtins::DELEGATE, delegate),
        // ...the worker calls a tool, then reports...
        calls(builtins::USE_SKILL, json!({ "name": "nope" })),
        vec![
            MockStreamEvent::text(
                "The release is planned for March, according to the project's own roadmap page.",
            ),
            MockStreamEvent::FinalResponse(mock_final(usage)),
        ],
        // ...and the chat answers from the report.
        says("It ships in March."),
    ]);
    assert_eq!(
        run(&host, &request("When is it out?", ApprovalMode::Ask)).await,
        Ok(false)
    );
    assert_eq!(host.streamed_text(), "It ships in March.");
    let report = serde_json::to_string(&model.requests()[3].chat_history).unwrap();
    assert!(report.contains("planned for March"), "{report}");
    let logged: Vec<String> = crate::chat::audit::entries(host.dir.path(), None)
        .into_iter()
        .map(|e| e.tool)
        .collect();
    assert!(
        logged.contains(&builtins::USE_SKILL.to_string()),
        "{logged:?}"
    );
    assert!(host
        .events()
        .iter()
        .any(|e| matches!(e, ChatEvent::Subagent { status, .. } if *status == crate::chat::events::RunStatus::Done)));
    let parent = store::load_conversation(host.dir.path(), "chat-1").unwrap();
    assert_eq!(parent.usage.cached_tokens, 50_000);
    assert_eq!(parent.usage.input_tokens, 100_000);
    assert_eq!(parent.usage.output_tokens, 10);
    assert!((parent.usage.charged() - 0.82575).abs() < 1e-8);
    // The worker's conversation is not kept.
    let kept = std::fs::read_dir(store::chat_dir(host.dir.path()).join("conversations"))
        .unwrap()
        .count();
    assert_eq!(kept, 1);
}

/// A call without an `id` means the chat's only canvas, and with two of them nothing is guessed.
#[tokio::test]
async fn an_edit_without_an_id_is_made_in_the_only_canvas() {
    let edit = || {
        calls(
            builtins::CANVAS,
            json!({ "edits": [{ "op": "replace", "find": "Monday", "with": "Tuesday" }] }),
        )
    };
    for canvases in [1, 2] {
        let (host, _) = host_with(vec![edit(), says("Done.")]);
        let write = |text: &str| {
            canvas::write(host.dir.path(), "chat-1", None, None, text, "assistant").unwrap()
        };
        let doc = write("We leave on Monday.");
        if canvases == 2 {
            write("Another one.");
        }
        run(&host, &request("Make it Tuesday", ApprovalMode::Auto))
            .await
            .unwrap();
        let ends = tool_ends(&host);
        let text = canvas::load(host.dir.path(), &doc.id)
            .unwrap()
            .content()
            .to_string();
        assert_eq!(text.contains("Tuesday"), canvases == 1, "{ends:?}");
        assert_eq!(
            ends[0].0.contains("give its `id`"),
            canvases == 2,
            "{ends:?}"
        );
    }
}

/// A canvas edit whose anchor is missing fails as a tool error, saves nothing, and the model can
/// retry within the same turn; the retry saves one version.
#[tokio::test]
async fn a_failed_edit_returns_an_error_and_the_turn_goes_on() {
    let host = Arc::new(TestHost::new());
    let doc = canvas::write(
        host.dir.path(),
        "chat-1",
        None,
        None,
        "# Trip\nWe leave on Monday.",
        "assistant",
    )
    .unwrap();
    let edit = |find: &str| json!({ "id": doc.id, "edits": [{ "op": "replace", "find": find, "with": "Tuesday" }] });
    let model = MockCompletionModel::from_stream_turns(vec![
        calls(builtins::CANVAS, edit("Sunday")),
        calls(builtins::CANVAS, edit("Monday")),
        says("Changed the day."),
    ]);
    host.model(MODEL, model.erase());
    assert_eq!(
        run(&host, &request("Make it Tuesday", ApprovalMode::Ask)).await,
        Ok(false)
    );
    let ends = tool_ends(&host);
    assert_eq!(ends.len(), 2, "{ends:?}");
    assert!(ends[0].1, "{ends:?}");
    assert!(ends[0].0.contains("found 0 times"), "{ends:?}");
    assert!(!ends[1].1, "{ends:?}");
    assert!(ends[1].0.contains("\"edits\":1"), "{ends:?}");
    assert_eq!(host.streamed_text(), "Changed the day.");
    let saved = canvas::load(host.dir.path(), &doc.id).unwrap();
    assert_eq!(saved.versions.len(), 2);
    assert_eq!(saved.content(), "# Trip\nWe leave on Tuesday.");
}

/// Each turn leaves a trace: the run, its model calls and its tool calls, which the model can
/// read back with `usage_stats`.
#[tokio::test]
async fn a_turn_is_traced_and_the_model_can_read_the_trace() {
    let (host, _) = host_with(vec![
        calls(builtins::UPDATE_PLAN, json!({ "steps": ["One"] })),
        calls(builtins::USAGE_STATS, json!({ "days": 1 })),
        calls(builtins::FAILURE_SUMMARY, json!({ "days": 1 })),
        says("Done."),
    ]);
    assert_eq!(
        run(&host, &request("Plan, then check", ApprovalMode::Ask)).await,
        Ok(false)
    );
    let usage = crate::chat::traces::usage(host.dir.path(), Utc::now() - chrono::Duration::days(1));
    assert_eq!(usage.runs, 1);
    assert_eq!(usage.models[0].model, MODEL);
    assert_eq!(usage.models[0].calls, 4);
    assert!(usage
        .tools
        .iter()
        .any(|t| t.tool == builtins::UPDATE_PLAN && t.calls == 1));
    // The usage_stats call itself read the trace, which by then held the plan's call.
    let ends = tool_ends(&host);
    assert!(ends[1].0.contains("update_plan"), "{ends:?}");
    // failure_summary reads the same trace: a run with no failed tools so far.
    assert!(
        !ends[2].1 && ends[2].0.contains("\"failedRuns\": 0"),
        "{ends:?}"
    );
}

/// The human channel: `ask_user` puts a question to the user and the turn waits for the answer,
/// which comes back as the tool's result.
#[tokio::test]
async fn ask_user_waits_for_the_answer_and_returns_it() {
    let (host, model) = host_with(vec![
        calls(
            ASK_USER,
            json!({ "question": "Which city?", "options": ["Porto", "Lisbon"] }),
        ),
        says("Porto it is."),
    ]);
    let turn = {
        let host = host.clone();
        tokio::spawn(async move { run(&host, &request("Plan a trip", ApprovalMode::Ask)).await })
    };
    let call_id = loop {
        let asked = host.events().into_iter().find_map(|e| match e {
            ChatEvent::Question {
                call_id,
                question,
                options,
                ..
            } => Some((call_id, question, options)),
            _ => None,
        });
        if let Some((call_id, question, options)) = asked {
            assert_eq!(question, "Which city?");
            assert_eq!(options, vec!["Porto".to_string(), "Lisbon".to_string()]);
            break call_id;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    };
    assert!(host.state.answer(&call_id, "Porto".into()));
    assert_eq!(turn.await.unwrap(), Ok(false));
    assert_eq!(tool_ends(&host)[0], ("Porto".to_string(), false));
    let history = format!("{:?}", model.requests()[1].chat_history);
    assert!(history.contains("Porto"), "{history}");
}

/// 19/12: a ~9,000-character answer pasted into `ask_user` reached the model cut, its note
/// pointing at a `read_tool_output` id that was never saved. The person's answer is their own
/// input, like a message, so every later request carries it whole.
#[tokio::test]
async fn a_long_answer_to_ask_user_reaches_the_model_whole() {
    let mut turns = vec![calls(ASK_USER, json!({ "question": "Paste the notes" }))];
    // More tool calls after it than the results a request sends in full.
    for i in 0..context::KEEP_FULL_RESULTS + 2 {
        turns.push(vec![
            MockStreamEvent::tool_call(
                format!("plan-{i}"),
                builtins::UPDATE_PLAN,
                json!({ "steps": [format!("Step {i}")] }),
            ),
            end(),
        ]);
    }
    turns.push(says("Done."));
    let (host, model) = host_with(turns);
    let turn = {
        let host = host.clone();
        tokio::spawn(async move { run(&host, &request("Read my notes", ApprovalMode::Ask)).await })
    };
    let call_id = loop {
        let asked = host.events().into_iter().find_map(|e| match e {
            ChatEvent::Question { call_id, .. } => Some(call_id),
            _ => None,
        });
        if let Some(call_id) = asked {
            break call_id;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    };
    let pasted: String = (0..600)
        .map(|i| format!("Nota {i:03}: texto colado.\n"))
        .collect::<String>()
        + "THE END";
    assert!(pasted.chars().count() > 9_000);
    assert!(host.state.answer(&call_id, pasted.clone()));
    assert_eq!(turn.await.unwrap(), Ok(false));
    let requests = model.requests();
    assert_eq!(requests.len(), context::KEEP_FULL_RESULTS + 4);
    let whole = |r: &rig_core::completion::CompletionRequest| {
        r.chat_history.iter().any(|m| {
            let Message::User { content } = &**m else {
                return false;
            };
            content.iter().any(|c| match c {
                rig_core::completion::message::UserContent::ToolResult(r) => r
                    .content
                    .iter()
                    .any(|p| matches!(p, ToolResultContent::Text(t) if t.text == pasted)),
                _ => false,
            })
        })
    };
    assert!(whole(&requests[1]), "the request right after the answer");
    assert!(
        whole(requests.last().unwrap()),
        "the last request, many results later"
    );
}

/// The call id and offset a result's note sends the model to, if any.
fn read_back_note(shown: &str) -> Option<(String, usize)> {
    let at = shown.find("read_tool_output(call_id=\"")? + "read_tool_output(call_id=\"".len();
    let id: String = shown[at..].chars().take_while(|c| *c != '"').collect();
    let rest = &shown[at + id.len()..];
    let offset = rest.split("offset=").nth(1)?;
    let offset: String = offset.chars().take_while(char::is_ascii_digit).collect();
    Some((id, offset.parse().ok()?))
}

/// Whenever a result's note tells the model to use `read_tool_output`, the id it names is saved
/// and reads back the rest; an `ask_user` answer is never cut at all.
#[test]
fn every_read_tool_output_note_names_a_saved_output() {
    let dyn_host: Arc<dyn Host> = Arc::new(TestHost::new());
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let mut conversation = Conversation::new("chat-1".into(), None, None);
    let call = |id: &str, name: &str| {
        ToolCall::from_wire(
            id,
            rig_core::completion::message::ToolFunction::new(
                rig_core::completion::message::ToolName::new(name).unwrap(),
                json!({}),
            ),
        )
    };
    let long: String = (0..4_000).map(|i| format!("{i:07}\n")).collect();
    assert!(long.chars().count() > context::MAX_RESULT_CHARS);
    let text_of = |content: Vec<ToolResultContent>| match &content[0] {
        ToolResultContent::Text(t) => t.text.clone(),
        _ => panic!("text"),
    };

    // The person's answer: whole, and nothing saved for it.
    let shown = text_of(result_content(
        &dyn_host,
        d,
        "chat-1",
        &mut conversation,
        &call("ask-1", ASK_USER),
        long.clone(),
    ));
    assert_eq!(shown, long);
    assert!(read_tool_output(d, "chat-1", "ask-1", 0).is_err());

    // A tool's long result and a command's: the note's id and offset read the middle back.
    for (id, name) in [("call-9", builtins::WEB_SEARCH), ("call-10", "bash__run")] {
        let shown = text_of(result_content(
            &dyn_host,
            d,
            "chat-1",
            &mut conversation,
            &call(id, name),
            long.clone(),
        ));
        assert!(shown.len() < long.len());
        let (named, offset) = read_back_note(&shown).expect("a note naming read_tool_output");
        assert_eq!(named, id);
        let part = read_tool_output(d, "chat-1", &named, offset).unwrap();
        let expected: String = long.chars().skip(offset).take(20_000).collect();
        assert!(part.contains(&expected), "{name}");
    }

    // When the output cannot be saved, the note does not send the model to read it.
    let shown = text_of(result_content(
        &dyn_host,
        d,
        "..",
        &mut conversation,
        &call("call-11", builtins::WEB_SEARCH),
        long.clone(),
    ));
    assert!(shown.len() < long.len());
    assert!(
        read_back_note(&shown).is_none(),
        "{}",
        &shown[16_000..16_300]
    );
}

mod approved_tools;
mod authored_tools;
mod changes;
mod restore_points;
mod skills_and_evals_tests;

#[tokio::test]
async fn vault_notes_mock_model_cites_the_matching_block() {
    use crate::chat::grounding::notes::{Active, Session};
    let folder = tempfile::tempdir().unwrap();
    std::fs::write(
        folder.path().join("Trip.md"),
        "# Plans\n\nAlfama tram ^travel",
    )
    .unwrap();
    let data = tempfile::tempdir().unwrap();
    let session = Arc::new(Session {
        id: "test".into(),
        vault: std::sync::Mutex::new(
            cortex_vault::Vault::open(folder.path(), data.path()).unwrap(),
        ),
    });
    use crate::chat::project_search::{note_docs, notes};
    let docs = note_docs(&session, |_, _| true);
    let cite = notes(data.path(), &session, "Alfama", docs).await[0].cite();
    let answer = format!("Alfama tram {cite}");
    let (host, model) = host_with(vec![
        calls(builtins::NOTES_SEARCH, json!({"query":"Alfama"})),
        says(&answer),
    ]);
    *host.state.part::<Active>().lock().unwrap() = Some(session);
    run(
        &host,
        &request("What did I write about Alfama?", ApprovalMode::Ask),
    )
    .await
    .unwrap();
    let (output, error) = tool_ends(&host).remove(0);
    assert!(!error, "{output}");
    assert!(output.contains(&cite) && output.contains("Trip.md"));
    assert!(serde_json::to_string(&model.requests()[1].chat_history)
        .unwrap()
        .contains(&cite));
    assert_eq!(host.streamed_text(), answer);
}

#[tokio::test]
async fn vault_notes_model_append_requires_approval_and_undo_restores_bytes() {
    use crate::chat::grounding::notes::{undo, Active, Session};
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("Trip.md");
    let text = "\u{feff}# Viagem\r\nLisboa\nÉvora";
    std::fs::write(&path, text).unwrap();
    let data = tempfile::tempdir().unwrap();
    let vault = cortex_vault::Vault::open(folder.path(), data.path()).unwrap();
    let hash = vault.read("Trip.md").unwrap().hash;
    let (host, _) = host_with(vec![
        calls(
            builtins::NOTES_APPEND,
            json!({"path":"Trip.md","text":"\nPorto","hash":hash}),
        ),
        says("Saved."),
    ]);
    *host.answer.lock().unwrap() = ApprovalDecision::Once;
    *host.state.part::<Active>().lock().unwrap() = Some(Arc::new(Session {
        id: "test".into(),
        vault: std::sync::Mutex::new(vault),
    }));
    run(&host, &request("Append Porto", ApprovalMode::Ask))
        .await
        .unwrap();
    assert_eq!(*host.approvals.lock().unwrap(), [builtins::NOTES_APPEND]);
    let (output, error) = tool_ends(&host).remove(0);
    assert!(!error, "{output}");
    let result: serde_json::Value = serde_json::from_str(&output).unwrap();
    let id = result["undo"].as_str().unwrap();
    let changed = std::fs::read_to_string(&path).unwrap();
    assert_eq!(changed, format!("{text}\r\nPorto"));
    std::fs::write(&path, "external").unwrap();
    assert!(undo(&host.state, host.dir.path(), id).is_none());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "external");
    std::fs::write(&path, changed).unwrap();
    undo(&host.state, host.dir.path(), id).unwrap();
    assert_eq!(std::fs::read(path).unwrap(), text.as_bytes());
}
