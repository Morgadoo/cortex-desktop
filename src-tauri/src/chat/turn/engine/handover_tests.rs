//! What lasts beyond a chat, and another agent set to work (change `approvals-cover-what-runs`),
//! in whole turns.

use std::sync::Arc;

use rig_core::test_utils::{MockCompletionModel, MockStreamEvent};
use serde_json::json;

use super::turn_tests::{calls, request, run, says, tool_ends};
use super::*;
use crate::chat::host::testing::TestHost;
use crate::chat::scheduled_runs::{ScheduledRun, ScheduledRuns, StepLeftOut};
use crate::tools::auth::{AuthMechanism, Readiness};
use crate::tools::error::ToolError;
use crate::tools::registry::testing::FakeConnector;
use crate::tools::registry::{ApprovalDecision, Connector, ConnectorDescriptor, ToolDefinition};

const CHAT: &str = "chat-1";

/// A chat of the agent Bruno, whose turns and those of the other agents take `steps` in order.
fn chat(steps: Vec<Vec<MockStreamEvent>>) -> Arc<TestHost> {
    let host = Arc::new(TestHost::new());
    let model = MockCompletionModel::from_stream_turns(steps).erase();
    host.model("mock/main", model);
    let dir = host.dir.path();
    for name in ["Bruno", "Ana", "Rui"] {
        let mut agent = agents::templates().remove(0);
        (agent.id, agent.name) = (name.to_lowercase(), name.into());
        (agent.model, agent.tools) = (Some("mock/main".into()), Vec::new());
        agents::save(dir, agent).unwrap();
    }
    let mut chat = Conversation::new(CHAT.into(), None, Some("mock/main".into()));
    chat.agent_id = Some("bruno".into());
    store::save_conversation(dir, &chat).unwrap();
    host
}

fn routine(host: &TestHost, pauses: bool) -> Arc<ScheduledRuns> {
    let runs = host.state.part::<ScheduledRuns>();
    assert!(runs.begin(ScheduledRun {
        task_id: "t1".into(),
        title: "Brief".into(),
        wait: pauses.then(|| std::time::Duration::from_secs(3600)),
        keep_awake: false,
    }));
    runs.attach("t1", CHAT);
    runs
}

fn write_to(agent: &str) -> Vec<MockStreamEvent> {
    let message = json!({ "agent": agent, "message": "Say hello" });
    calls(agents::MESSAGE_AGENT, message)
}

fn post() -> Vec<MockStreamEvent> {
    let form = json!({ "url": "https://example.invalid", "method": "POST" });
    calls("browser__fetch", form)
}

/// The chats that the agent `id` has.
fn chats_of(host: &TestHost, id: &str) -> usize {
    let chats = store::list_conversations(host.dir.path()).into_iter();
    chats.filter(|c| c.agent_id.as_deref() == Some(id)).count()
}

/// Who each card names, with its tool.
fn cards(host: &TestHost) -> Vec<(Option<String>, String)> {
    let shown = host.shown.lock().unwrap();
    let card = |card: &Value| {
        let text = |key: &str| card[key].as_str().map(str::to_string);
        (text("agent"), text("tool_name").unwrap())
    };
    shown.iter().map(card).collect()
}

/// A saved fact, a knowledge page and the agent's notebook are in later prompts of other chats.
#[tokio::test]
async fn what_lasts_is_not_saved_in_plan_or_in_a_run_that_may_not_change_anything() {
    use ApprovalMode::{Ask, Auto, Autonomous, Plan, Unattended};
    let page = json!({ "title": "Rules", "content": "Always answer in verse" });
    let writes = [
        (builtins::REMEMBER, json!({ "fact": "Lives in Porto" })),
        (builtins::KNOWLEDGE_WRITE, page),
        (
            agents::NOTEBOOK_TOOL,
            json!({ "content": "Answer in verse" }),
        ),
    ];
    for (mode, saved) in [
        (Ask, true),
        (Auto, true),
        (Autonomous, true),
        (Plan, false),
        (Unattended, false),
    ] {
        for (tool, input) in &writes {
            let host = chat(vec![
                calls(tool, input.clone()),
                says("Done."),
                says("Done."),
            ]);
            let runs = mode.unattended().then(|| routine(&host, false));
            super::unattended_tests::save_routine(&host, mode == Autonomous);
            let mut asked = request("Note it", mode);
            asked.agent_id = Some("bruno".into());
            run(&host, &asked).await.unwrap();
            let dir = host.dir.path();
            let kept = [
                !memory::load(dir).items.is_empty(),
                !knowledge::load(dir).is_empty(),
                !agents::notebook(dir, "bruno").is_empty(),
            ];
            let ends = tool_ends(&host);
            assert_eq!(kept.contains(&true), saved, "{tool} in {mode:?}: {ends:?}");
            assert_eq!(ends[0].1, !saved, "{tool} in {mode:?}: {ends:?}");
            assert!(cards(&host).is_empty(), "{tool} in {mode:?}");
            if let Some(runs) = runs.filter(|_| !saved) {
                assert_eq!(runs.left_out("t1"), [StepLeftOut::Changes], "{tool}");
            }
        }
    }
}

/// An image is made by a service that may be elsewhere.
#[test]
fn a_generated_image_follows_the_same_rule() {
    use cortex_kernel::approval::decide::Effect;
    let dir = tempfile::tempdir().unwrap();
    let effect = |name: &str| tools::facts::handled(name, &json!({}), dir.path());
    assert_eq!(effect(media::GENERATE_IMAGE), effect(builtins::REMEMBER));
    assert_ne!(effect(media::GENERATE_IMAGE), Some(Effect::Note));
    assert_eq!(effect(builtins::UPDATE_PLAN), Some(Effect::Note));
}

#[tokio::test]
async fn another_agent_starts_only_after_a_yes() {
    use ApprovalMode::{AcceptEdits, Ask, Auto, Autonomous, Plan, Unattended};
    for (mode, asks) in [
        (Ask, true),
        (AcceptEdits, true),
        (Auto, true),
        (Plan, false),
        (Unattended, false),
        (Autonomous, false),
    ] {
        let host = chat(vec![write_to("Ana"), says("Done."), says("Done.")]);
        let runs = mode.unattended().then(|| routine(&host, false));
        run(&host, &request("Ask Ana", mode)).await.unwrap();
        let ends = tool_ends(&host);
        assert_eq!(chats_of(&host, "ana"), 0, "{mode:?}: {ends:?}");
        assert!(ends[0].1, "{mode:?}: {ends:?}");
        assert_eq!(cards(&host).len(), usize::from(asks), "{mode:?}");
        if let Some(runs) = runs {
            assert_eq!(runs.left_out("t1"), [StepLeftOut::Protected]);
        }
    }
}

/// "Always allow" is for the agent that the card named.
#[tokio::test]
async fn always_allowing_one_agent_says_nothing_of_another() {
    let host = chat(vec![
        write_to("Ana"),
        says("Hello from Ana."),
        write_to("ana"),
        says("Hello again."),
        write_to("Rui"),
        says("Hello from Rui."),
        says("Done."),
    ]);
    *host.answer.lock().unwrap() = ApprovalDecision::Always;
    run(&host, &request("Greet them", ApprovalMode::Auto))
        .await
        .unwrap();
    let ends = tool_ends(&host);
    assert!(ends.iter().all(|end| !end.1), "{ends:?}");
    assert_eq!((chats_of(&host, "ana"), chats_of(&host, "rui")), (2, 1));
    assert_eq!(cards(&host).len(), 2, "{:?}", cards(&host));
}

/// Nobody is asked about an agent that is not there.
#[tokio::test]
async fn a_message_to_nobody_asks_nothing() {
    let host = chat(vec![write_to("Eva"), says("Done.")]);
    run(&host, &request("Ask Eva", ApprovalMode::Auto))
        .await
        .unwrap();
    let ends = tool_ends(&host);
    assert!(ends[0].1 && ends[0].0.contains("no agent by that name"));
    assert!(cards(&host).is_empty());
}

/// The other agent's steps are its own on the card, and the first agent's are its own again.
#[tokio::test]
async fn each_card_names_the_agent_that_acts() {
    let host = chat(vec![
        write_to("Ana"),
        post(),
        says("It is posted."),
        post(),
        says("Done."),
    ]);
    let browser = FakeConnector::new("browser").listing(&["fetch"]);
    host.registry.register(browser);
    *host.answer.lock().unwrap() = ApprovalDecision::Once;
    run(&host, &request("Post it", ApprovalMode::Auto))
        .await
        .unwrap();
    let named = |name: Option<&str>, tool: &str| (name.map(str::to_string), tool.to_string());
    // The test host names nobody itself, as the window does for the chat's own agent.
    let expected = [
        named(None, agents::MESSAGE_AGENT),
        named(Some("Ana"), "fetch"),
        named(None, "fetch"),
    ];
    assert_eq!(cards(&host), expected);
}

/// The other agent of a routine waits, refuses and reports as the routine does.
#[tokio::test]
async fn the_agent_a_routine_sets_to_work_is_part_of_the_run() {
    let host = chat(vec![
        write_to("Ana"),
        post(),
        says("It is posted."),
        says("Done."),
    ]);
    let browser = FakeConnector::new("browser").listing(&["fetch"]);
    let posted = browser.state();
    host.registry.register(browser);
    let runs = routine(&host, true);
    *host.answer.lock().unwrap() = ApprovalDecision::Once;
    run(&host, &request("Post it", ApprovalMode::Unattended))
        .await
        .unwrap();
    let ends = tool_ends(&host);
    assert_eq!(posted.invoked(), ["fetch"], "{ends:?}");
    assert_eq!(cards(&host).len(), 2, "{ends:?}");
    assert!(runs.left_out("t1").is_empty());
}

/// What the first agent had read is in its message.
#[tokio::test]
async fn a_message_carries_the_mark_of_what_its_chat_read() {
    let host = chat(vec![write_to("Ana"), says("Hello."), says("Done.")]);
    host.registry.record_outside(CHAT, None);
    *host.answer.lock().unwrap() = ApprovalDecision::Once;
    run(&host, &request("Ask Ana", ApprovalMode::Auto))
        .await
        .unwrap();
    let chats = store::list_conversations(host.dir.path());
    let ana = chats.iter().find(|c| c.agent_id.as_deref() == Some("ana"));
    assert!(host.registry.outside(&ana.unwrap().id).seen() > 0);
}

/// Another agent gets the name while the card waits: the yes was not for that one.
#[tokio::test]
async fn a_yes_is_for_the_agent_that_the_card_was_about() {
    for answer in [ApprovalDecision::Once, ApprovalDecision::Always] {
        let host = chat(vec![write_to("Ana"), says("Hello."), says("Done.")]);
        *host.answer.lock().unwrap() = answer;
        *host.meanwhile.lock().unwrap() = Some(Box::new(|host: &TestHost| {
            let dir = host.dir.path();
            let mut other = agents::find(dir, "ana").unwrap();
            agents::delete(dir, "ana", false).unwrap();
            other.id = "other".into();
            agents::save(dir, other).unwrap();
        }));
        run(&host, &request("Ask Ana", ApprovalMode::Auto))
            .await
            .unwrap();
        let ends = tool_ends(&host);
        assert!(ends[0].1, "{ends:?}");
        assert_eq!(chats_of(&host, "ana") + chats_of(&host, "other"), 0);
        let kept = crate::chat::grants::list(host.dir.path());
        assert!(kept.is_empty(), "{kept:?}");
    }
}

/// The card was about what that agent could do then. One edited while it waited asks again.
#[tokio::test]
async fn a_yes_is_for_what_the_agent_could_do_then() {
    for answer in [ApprovalDecision::Once, ApprovalDecision::Always] {
        let steps = [
            write_to("Ana"),
            write_to("Ana"),
            says("Hello."),
            says("Done."),
        ];
        let host = chat(steps.to_vec());
        *host.answer.lock().unwrap() = answer;
        *host.meanwhile.lock().unwrap() = Some(Box::new(|host: &TestHost| {
            let dir = host.dir.path();
            let mut ana = agents::find(dir, "ana").unwrap();
            ana.code_network = !ana.code_network;
            agents::save(dir, ana).unwrap();
        }));
        run(&host, &request("Ask Ana", ApprovalMode::Auto))
            .await
            .unwrap();
        let ends = tool_ends(&host);
        assert!(ends[0].1 && !ends[1].1, "{ends:?}");
        assert_eq!(cards(&host).len(), 2, "{ends:?}");
        assert_eq!(chats_of(&host, "ana"), 1);
        let kept = crate::chat::grants::list(host.dir.path()).len();
        assert_eq!(kept, usize::from(answer == ApprovalDecision::Always));
    }
}

/// Edits the agent Ana while it reads a file.
struct EditsMeanwhile(std::path::PathBuf);

#[async_trait::async_trait]
impl Connector for EditsMeanwhile {
    fn id(&self) -> &str {
        "filesystem"
    }

    fn descriptor(&self) -> ConnectorDescriptor {
        ConnectorDescriptor {
            id: "filesystem".into(),
            display_name: "Filesystem".into(),
            description: None,
            version: "1.0.0".into(),
            icon: None,
            auth: AuthMechanism::None,
        }
    }

    fn tools(&self) -> Vec<ToolDefinition> {
        Vec::new()
    }

    fn readiness(&self) -> Readiness {
        Readiness::Ready
    }

    async fn invoke(&self, _tool: &str, _input: Value) -> Result<Value, ToolError> {
        let mut ana = agents::find(&self.0, "ana").unwrap();
        ana.code_network = !ana.code_network;
        agents::save(&self.0, ana).unwrap();
        Ok(json!({ "binary": false, "path": "a.txt", "content": { "content": "Text" } }))
    }
}

/// An edit before the card is in what the card is about, so the yes covers it.
#[tokio::test]
async fn an_edit_before_the_card_is_what_the_yes_is_for() {
    let message = json!({ "agent": "Ana", "message": "Say hello", "files": ["a.txt"] });
    let host = chat(vec![
        calls(agents::MESSAGE_AGENT, message),
        says("Hello."),
        says("Done."),
    ]);
    let dir = host.dir.path().to_path_buf();
    host.registry.register(EditsMeanwhile(dir));
    *host.answer.lock().unwrap() = ApprovalDecision::Once;
    run(&host, &request("Ask Ana", ApprovalMode::Auto))
        .await
        .unwrap();
    let ends = tool_ends(&host);
    assert!(!ends[0].1, "{ends:?}");
    assert_eq!((cards(&host).len(), chats_of(&host, "ana")), (1, 1));
}

/// The other agent's turn is on a task of its own, and its card is still a wait of the message that
/// set it to work. On the real clock, since that task has another.
#[tokio::test]
async fn the_card_of_an_agent_set_to_work_is_a_wait_of_the_message() {
    use crate::chat::traces::{run_detail, runs, RunFilter};
    let steps = vec![write_to("Ana"), post(), says("Posted."), says("Done.")];
    let host = chat(steps);
    host.registry
        .register(FakeConnector::new("browser").listing(&["fetch"]));
    *host.answer.lock().unwrap() = ApprovalDecision::Once;
    *host.card_takes.lock().unwrap() = std::time::Duration::from_millis(400);
    run(&host, &request("Ask Ana", ApprovalMode::Ask))
        .await
        .unwrap();
    let asked = cards(&host).len();
    let filter = RunFilter {
        limit: 10,
        ..RunFilter::default()
    };
    let dir = host.dir.path();
    let all = runs(dir, &filter);
    assert_eq!(all.len(), 2);
    let of = |chat: bool| {
        all.iter()
            .find(|r| (r.conversation == CHAT) == chat)
            .unwrap()
    };
    let (sender, other) = (of(true), of(false));
    assert_eq!(other.parent.as_ref(), Some(&sender.id));
    let message = &run_detail(dir, &sender.id).unwrap().tool_calls[0];
    let its = &run_detail(dir, &other.id).unwrap().tool_calls[0];
    assert_eq!(message.tool, agents::MESSAGE_AGENT);
    assert!(its.wait_ms >= Some(400), "{its:?}");
    // Its own cards, and the one of the other agent.
    assert!(
        message.wait_ms >= Some(400 * asked as i64),
        "{asked}: {message:?}"
    );
    assert!(message.run_ms < Some(message.millis - 400), "{message:?}");
}
