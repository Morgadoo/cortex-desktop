//! R6.19: a scheduled run that pauses for approval asks on a card instead of refusing, about what
//! is hard to undo too (change `automatic-scope`), and a run set to refuse keeps refusing.

use super::test_calls::{execute_with, open_folder};
use super::*;
use crate::chat::host::testing::TestHost;
use crate::chat::models::decisor::Decisor;
use crate::chat::scheduled_runs::{Message, ScheduledRun, ScheduledRuns, StepLeftOut};
use crate::tools::registry::ApprovalDecision;

fn tool(connector: &str, name: &str) -> ChatTool {
    ChatTool {
        name: format!("{connector}__{name}"),
        description: String::new(),
        parameters: json!({}),
        connector_id: Some(connector.into()),
        tool_name: name.into(),
        read_only: false,
    }
}

/// `host`'s chat "c1" is a scheduled run; it pauses when `pauses`.
fn scheduled(host: &TestHost, pauses: bool) {
    let runs = host.state.part::<ScheduledRuns>();
    assert!(runs.begin(ScheduledRun {
        task_id: "t1".into(),
        title: "Brief".into(),
        wait: pauses.then(|| std::time::Duration::from_secs(3600)),
        keep_awake: false,
    }));
    runs.attach("t1", "c1");
}

async fn call(host: &TestHost, tool: &ChatTool, input: Value) -> Outcome {
    call_in(host, tool, input, ApprovalMode::Unattended).await
}

async fn call_in(host: &TestHost, tool: &ChatTool, input: Value, mode: ApprovalMode) -> Outcome {
    open_folder(host, "c1");
    execute_with(
        host,
        std::sync::Arc::new(Decisor::new()),
        tool,
        input,
        mode,
        "c1",
        &SessionScope::global(),
        &crate::chat::computer::Target::Host,
    )
    .await
}

#[tokio::test]
async fn a_pausing_run_asks_and_continues_with_the_answer() {
    let write = tool("filesystem", "fs_write");
    let input = json!({"path": "notes.md", "content": "hi"});
    // Approved: the call goes on past the gate (no such connector here, so it fails there).
    let host = TestHost::new();
    scheduled(&host, true);
    *host.answer.lock().unwrap() = ApprovalDecision::Once;
    let out = call(&host, &write, input.clone()).await;
    assert_eq!(host.approvals.lock().unwrap().len(), 1, "one card");
    assert!(!out.text.contains("may not make changes"), "{}", out.text);
    assert!(!out.text.contains("declined"), "{}", out.text);
    // Refused on the card: the run is told and goes on.
    let host = TestHost::new();
    scheduled(&host, true);
    *host.answer.lock().unwrap() = ApprovalDecision::Deny;
    let out = call(&host, &write, input).await;
    assert_eq!(host.approvals.lock().unwrap().len(), 1);
    assert!(
        out.is_error && out.text.contains("declined"),
        "{}",
        out.text
    );
}

/// What nobody can take back waits for the person each time: "Always" keeps nothing for the next
/// call, nor for the next run in the same chat.
#[tokio::test]
async fn a_pausing_run_asks_each_time_about_what_is_hard_to_undo() {
    for (tool, input) in [
        (tool("filesystem", "fs_delete"), json!({"path": "notes.md"})),
        (tool("bash", "run"), json!({"command": "git push"})),
        (tool("email", "send_email"), json!({"to": "a@b.invalid"})),
    ] {
        let host = TestHost::new();
        scheduled(&host, true);
        *host.answer.lock().unwrap() = ApprovalDecision::Always;
        for cards in 1..=2 {
            let out = call(&host, &tool, input.clone()).await;
            assert_eq!(host.approvals.lock().unwrap().len(), cards, "{}", tool.name);
            assert!(!out.text.contains("nobody is watching"), "{}", out.text);
        }
        assert!(crate::chat::grants::list(host.dir.path()).is_empty());
        *host.answer.lock().unwrap() = ApprovalDecision::Deny;
        let out = call(&host, &tool, input).await;
        assert!(
            out.is_error && out.text.contains("declined"),
            "{}",
            out.text
        );
    }
}

/// The routine whose run `scheduled` starts, as its person saved it.
fn saved_routine(host: &TestHost, act_outside: bool) {
    let routine = serde_json::from_value(json!({
        "id": "t1", "title": "Brief", "prompt": "Brief me",
        "frequency": { "kind": "daily", "time": "08:00" },
        "actOutside": act_outside, "createdAt": "2026-12-23T08:00:00Z",
    }))
    .unwrap();
    crate::chat::tasks::save(host.dir.path(), routine).unwrap();
}

/// Sends one message in `chat`; returns what the model is told and how many cards there were in all.
async fn send_in(host: &TestHost, chat: &str) -> (String, usize) {
    let out = execute_with(
        host,
        std::sync::Arc::new(Decisor::new()),
        &tool("email", "send_email"),
        json!({"to": "a@b.invalid"}),
        ApprovalMode::Unattended,
        chat,
        &SessionScope::global(),
        &crate::chat::computer::Target::Host,
    )
    .await;
    (out.text, host.approvals.lock().unwrap().len())
}

/// A run that may send by itself does, until it has read private data and content from outside:
/// then each message waits for the person, and "Always" keeps nothing.
#[tokio::test]
async fn after_outside_content_a_pausing_run_asks_before_each_message() {
    let host = TestHost::new();
    open_folder(&host, "c1");
    saved_routine(&host, true);
    scheduled(&host, true);
    *host.answer.lock().unwrap() = ApprovalDecision::Always;
    assert_eq!(send_in(&host, "c1").await.1, 0);
    let read = cortex_tools::exposure::Scope::of(None, Some("c1"));
    host.registry.record_exposure("bash", "run", read, None);
    host.registry.record_outside("c1", None);
    for cards in 1..=2 {
        assert_eq!(send_in(&host, "c1").await.1, cards);
        // The card says that this yes is for this message alone.
        assert_eq!(host.shown.lock().unwrap()[cards - 1]["once_only"], true);
    }
    assert!(crate::chat::grants::list(host.dir.path()).is_empty());
}

/// With nothing private read, one yes covers the next messages until the run reads more.
#[tokio::test]
async fn a_yes_after_reading_holds_until_the_run_reads_again() {
    let host = TestHost::new();
    open_folder(&host, "c1");
    saved_routine(&host, true);
    scheduled(&host, true);
    host.registry.record_outside("c1", None);
    *host.answer.lock().unwrap() = ApprovalDecision::Deny;
    assert_eq!(send_in(&host, "c1").await.1, 1);
    *host.answer.lock().unwrap() = ApprovalDecision::Once;
    assert_eq!(host.shown.lock().unwrap()[0]["once_only"], false);
    // A no keeps nothing, and a yes covers the message after it.
    for cards in [2, 2] {
        assert_eq!(send_in(&host, "c1").await.1, cards);
    }
    host.registry.record_outside("c1", None);
    assert_eq!(send_in(&host, "c1").await.1, 3);
}

/// The switch is read before each message, a worker has its routine's, and "Always ask before
/// sending messages and paying" wins over it.
#[tokio::test]
async fn the_switch_to_send_counts_as_it_is_now_and_for_workers() {
    let host = TestHost::new();
    open_folder(&host, "c1");
    saved_routine(&host, true);
    scheduled(&host, false);
    let worker = crate::chat::store::worker_id("c1");
    let refused = |text: &str| text.contains("may not send messages");
    for chat in ["c1", worker.as_str()] {
        let (told, _) = send_in(&host, chat).await;
        assert!(!told.contains("nobody") && !refused(&told), "{told}");
    }
    saved_routine(&host, false);
    for chat in ["c1", worker.as_str()] {
        let (told, _) = send_in(&host, chat).await;
        assert!(refused(&told), "{told}");
    }
    saved_routine(&host, true);
    let account = host.dir.path().join("accounts/local/settings.json");
    std::fs::write(account, r#"{"always_ask_to_send": true}"#).unwrap();
    let (told, cards) = send_in(&host, "c1").await;
    // The switch is on, so the run's result does not say to turn it on.
    assert!(told.contains("nobody is watching") && cards == 0, "{told}");
    let runs = host.state.part::<ScheduledRuns>();
    let steps = [StepLeftOut::Send, StepLeftOut::SendNotAllowed];
    assert_eq!(runs.left_out("t1"), steps);
}

/// A routine that sent by itself, and whose person has not said yet if it still may, waits for them
/// before it sends, although it refuses and continues. Its other steps are refused as ever.
#[tokio::test]
async fn a_routine_that_used_to_send_waits_at_that_step_alone() {
    let host = TestHost::new();
    open_folder(&host, "c1");
    let tasks = |change: &dyn Fn(&mut Value)| {
        let file = host.dir.path().join("chat/tasks.json");
        let mut tasks = serde_json::to_value(crate::chat::tasks::load(host.dir.path())).unwrap();
        change(&mut tasks[0]);
        std::fs::write(file, tasks.to_string()).unwrap();
    };
    saved_routine(&host, false);
    tasks(&|task| {
        task["allowChanges"] = json!(true);
        task["actOutsideAsked"] = json!(true);
        task.as_object_mut().unwrap().remove("actOutside");
    });
    scheduled(&host, false);
    let runs = host.state.part::<ScheduledRuns>();
    runs.hold("t1", std::time::Duration::from_secs(3600));
    assert!(runs.pauses("c1").is_some() && !runs.waits("c1"));
    *host.answer.lock().unwrap() = ApprovalDecision::Deny;
    let (told, cards) = send_in(&host, "c1").await;
    assert!(told.contains("declined") && cards == 1, "{told}");
    *host.answer.lock().unwrap() = ApprovalDecision::Once;
    let (told, cards) = send_in(&host, "c1").await;
    assert!(!told.contains("may not") && cards == 2, "{told}");
    let push = json!({ "command": "git push" });
    let out = call(&host, &tool("bash", "run"), push).await;
    assert!(out.text.contains("nobody is watching"), "{}", out.text);
    assert_eq!(host.approvals.lock().unwrap().len(), 2);
    // The answer, while it runs.
    saved_routine(&host, false);
    let (told, cards) = send_in(&host, "c1").await;
    assert!(told.contains("may not send") && cards == 2, "{told}");
}

/// Where a messenger can carry the answer, a step that asks waits for it instead of being left
/// out, whatever the switches say.
#[tokio::test]
async fn a_message_that_may_ask_waits_for_the_answer() {
    for answer in [ApprovalDecision::Once, ApprovalDecision::Deny] {
        let host = TestHost::new();
        open_folder(&host, "c1");
        *host.answer.lock().unwrap() = answer;
        let runs = host.state.part::<ScheduledRuns>();
        let ask_in = Some("7".into());
        let message = Message {
            ask_in,
            ..Default::default()
        };
        runs.begin_message("c1", message);
        let (told, asked) = send_in(&host, "c1").await;
        assert_eq!(asked, 1);
        let declined = told.contains("declined");
        assert_eq!(declined, answer == ApprovalDecision::Deny, "{told}");
        assert!(runs.end_message("c1").left_out.is_empty());
    }
}

/// What an earlier message of a messenger was allowed is over with its turn.
#[tokio::test]
async fn a_messengers_switch_counts_for_the_turn_of_its_message() {
    let host = TestHost::new();
    open_folder(&host, "c1");
    let runs = host.state.part::<ScheduledRuns>();
    for (message, sends) in [(Some(true), true), (Some(false), false), (None, false)] {
        if let Some(act_outside) = message {
            runs.begin_message(
                "c1",
                Message {
                    act_outside,
                    ..Default::default()
                },
            );
        }
        let (told, cards) = send_in(&host, "c1").await;
        runs.end_message("c1");
        assert_eq!(told.contains("may not send messages"), !sends, "{told}");
        assert_eq!(cards, 0);
    }
}

#[tokio::test]
async fn refuse_and_continue_refuses_as_before() {
    for pausing_elsewhere in [false, true] {
        let host = TestHost::new();
        // A refusing run, or no scheduled run in this chat at all.
        if pausing_elsewhere {
            scheduled(&host, false);
        }
        let out = call(
            &host,
            &tool("filesystem", "fs_write"),
            json!({"path": "notes.md", "content": "hi"}),
        )
        .await;
        assert!(host.approvals.lock().unwrap().is_empty());
        assert!(out.text.contains("may not make changes"), "{}", out.text);
    }
}

/// The person turns the connection, or the tool, off while its card waits: the call is not made, the
/// yes is not kept, and once it is on again the next call asks.
#[tokio::test]
async fn a_yes_after_the_connection_was_turned_off_keeps_nothing() {
    use crate::tools::registry::testing::FakeConnector;
    use cortex_tools::state::ToolPolicy;
    let connection: fn(&TestHost, bool) =
        |host, on| host.registry.set_connector_enabled("mcp-notes", on);
    let one_tool: fn(&TestHost, bool) = |host, on| {
        let policy = if on {
            ToolPolicy::Ask
        } else {
            ToolPolicy::Disable
        };
        host.registry
            .set_tool_policy("mcp-notes", "add_note", policy);
    };
    let add = tool("mcp-notes", "add_note");
    // A tool that the person set to "Ask" asks each time, so its yes is never kept.
    for (turn, why, keeps) in [
        (connection, "This connection is off.", 1),
        (one_tool, "tool disabled", 0),
    ] {
        let host = TestHost::new();
        let notes = FakeConnector::new("mcp-notes")
            .unvetted()
            .listing(&["add_note"]);
        let state = notes.state();
        host.registry.register(notes);
        *host.answer.lock().unwrap() = ApprovalDecision::Always;
        *host.meanwhile.lock().unwrap() = Some(Box::new(move |host| turn(host, false)));
        let out = call_in(&host, &add, json!({}), ApprovalMode::Ask).await;
        assert!(out.is_error && out.text.starts_with(why), "{}", out.text);
        assert!(state.invoked().is_empty());
        let kept = crate::chat::grants::list(host.dir.path());
        assert!(kept.is_empty(), "{why}: {kept:?}");
        // Off, it is refused without a card.
        call_in(&host, &add, json!({}), ApprovalMode::Ask).await;
        assert_eq!(host.approvals.lock().unwrap().len(), 1, "{why}");
        turn(&host, true);
        let out = call_in(&host, &add, json!({}), ApprovalMode::Ask).await;
        assert!(!out.is_error, "{}", out.text);
        assert_eq!(host.approvals.lock().unwrap().len(), 2, "{why}");
        assert_eq!(crate::chat::grants::list(host.dir.path()).len(), keeps);
    }
}

/// The same for an API server, whose switch is not the registry's.
#[tokio::test]
async fn a_yes_after_an_api_server_was_turned_off_keeps_nothing() {
    let host = TestHost::new();
    let file = host.dir.path().join("chat/openapi/servers.json");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let servers = json!([{ "id": "one", "name": "One", "specUrl": "https://api.invalid/spec",
        "baseUrl": "https://api.invalid", "hasKey": false, "enabled": true }]);
    std::fs::write(&file, servers.to_string()).unwrap();
    *host.answer.lock().unwrap() = ApprovalDecision::Always;
    let off = |host: &TestHost| {
        let servers = host.state.part::<crate::chat::openapi::Off>();
        servers.turn(host.dir.path(), "one", false).unwrap();
    };
    *host.meanwhile.lock().unwrap() = Some(Box::new(off));
    let out = call_in(
        &host,
        &tool("openapi-one", "add_note"),
        json!({}),
        ApprovalMode::Ask,
    )
    .await;
    assert_eq!(host.approvals.lock().unwrap().len(), 1);
    assert!(
        out.text.starts_with("This connection is off."),
        "{}",
        out.text
    );
    assert!(out.text.contains("do not retry it"), "{}", out.text);
    assert!(crate::chat::grants::list(host.dir.path()).is_empty());
}

/// A routine that is deleted while it runs changes nothing more, nor do its helpers. A one-time
/// routine is over as it starts, and keeps its "Allow changes" to the end.
#[tokio::test]
async fn a_deleted_routine_changes_nothing_more() {
    use crate::chat::{store, tasks};
    let write = tool("filesystem", "fs_write");
    for helper in [false, true] {
        let host = TestHost::new();
        let dir = host.dir.path();
        open_folder(&host, "c1");
        let once: tasks::Task = serde_json::from_value(json!({
            "id": "t1", "title": "Brief", "prompt": "x", "allowChanges": true,
            "frequency": { "kind": "once", "date": "2099-01-01", "time": "08:00" },
            "createdAt": "2026-12-23T08:00:00Z",
        }))
        .unwrap();
        let at = tasks::save(dir, once).unwrap()[0].next_run.unwrap();
        assert_eq!(tasks::take_due(dir, at).len(), 1);
        let over = tasks::load(dir).remove(0);
        assert!(!over.enabled && over.next_run.is_none());
        let mut chat = store::load_conversation(dir, "c1").unwrap();
        chat.task_id = Some("t1".into());
        store::save_conversation(dir, &chat).unwrap();
        scheduled(&host, false);
        let id = if helper {
            store::worker_id("c1")
        } else {
            "c1".to_string()
        };
        let file = json!({ "path": "notes.md", "content": "x" });
        let scope = SessionScope::global();
        let writes = || {
            execute_with(
                &host,
                std::sync::Arc::new(Decisor::new()),
                &write,
                file.clone(),
                ApprovalMode::Autonomous,
                &id,
                &scope,
                &crate::chat::computer::Target::Host,
            )
        };
        let out = writes().await;
        assert!(!out.text.contains("not made"), "{}", out.text);
        tasks::delete(dir, "t1").unwrap();
        let out = writes().await;
        assert!(out.text.contains("may not make changes"), "{}", out.text);
    }
}
