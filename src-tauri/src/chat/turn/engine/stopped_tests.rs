//! What is left of the calls of a reply that was stopped, or cut off by Cortex closing: whole
//! turns with a stand-in connector, one of whose tools never ends.

use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use rig_core::completion::message::{
    AssistantContent, AssistantMessage, ToolFunction, ToolName, UserContent,
};
use rig_core::test_utils::MockStreamEvent;
use serde_json::json;

use super::turn_tests::{end, host_with, request, run, saved, says, tool_ends};
use super::*;
use crate::chat::host::testing::TestHost;
use crate::tools::auth::{AuthMechanism, Readiness};
use crate::tools::error::ToolError;
use crate::tools::registry::{Connector, ConnectorDescriptor, ToolDefinition};

/// A connector known to send nothing out, so what one call reads does not hold back the next.
const DESK: &str = "echo";

/// Its tools: `look` and `slow_look` only read, `write` and `slow_write` act. The slow ones never
/// end.
struct Desk {
    ask_on_read: bool,
    vetted: bool,
    reached: Arc<Mutex<Vec<String>>>,
}

#[async_trait]
impl Connector for Desk {
    fn id(&self) -> &str {
        DESK
    }

    fn descriptor(&self) -> ConnectorDescriptor {
        ConnectorDescriptor {
            id: DESK.into(),
            display_name: "Desk".into(),
            description: None,
            version: "1.0.0".into(),
            icon: None,
            auth: AuthMechanism::None,
        }
    }

    fn tools(&self) -> Vec<ToolDefinition> {
        ["look", "slow_look", "write", "slow_write"]
            .map(|name| ToolDefinition {
                name: name.into(),
                description: name.into(),
                policy: if name == "look" && self.ask_on_read {
                    crate::tools::connector_state::ToolPolicy::Ask
                } else {
                    Default::default()
                },
                read_only: Some(name.ends_with("look")),
                ..Default::default()
            })
            .into()
    }

    fn readiness(&self) -> Readiness {
        Readiness::Ready
    }

    fn vetted(&self) -> bool {
        self.vetted
    }

    async fn invoke(&self, tool: &str, _input: Value) -> Result<Value, ToolError> {
        self.reached.lock().unwrap().push(tool.into());
        if tool.starts_with("slow") {
            std::future::pending::<()>().await;
        }
        Ok(json!(format!("the result of {tool}")))
    }
}

/// A chat whose model makes `names` in one step. The person allowed every tool in `allowed`.
pub(super) fn chat(names: &[&str], allowed: &[&str]) -> (Arc<TestHost>, Arc<Mutex<Vec<String>>>) {
    let mut step: Vec<MockStreamEvent> = names
        .iter()
        .enumerate()
        .map(|(n, name)| MockStreamEvent::tool_call(format!("call-{n}"), *name, json!({})))
        .collect();
    step.push(end());
    let (host, _) = host_with(vec![step, says("Too late.")]);
    (host.clone(), desk(&host, true, allowed))
}

pub(super) fn desk(host: &TestHost, vetted: bool, allowed: &[&str]) -> Arc<Mutex<Vec<String>>> {
    let reached = Arc::new(Mutex::new(Vec::new()));
    host.registry.register(Desk {
        ask_on_read: false,
        vetted,
        reached: reached.clone(),
    });
    host.registry.set_connector_enabled(DESK, true);
    for tool in allowed {
        let pin = host.registry.pin(DESK, tool);
        let name = format!("echo__{tool}");
        crate::chat::grants::grant_pinned(host.dir.path(), "chat-1", &name, None, pin.as_deref());
    }
    reached
}

/// Runs the turn and presses Stop once `ready`.
pub(super) async fn stopped_once(
    host: &Arc<TestHost>,
    ready: impl Fn() -> bool,
) -> Vec<(String, bool)> {
    let asked = request("Go", ApprovalMode::Ask);
    let stop = async {
        while !ready() {
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
        // What can end, ends first.
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        assert!(host.state.cancel("chat-1"));
    };
    let turn = async { tokio::join!(run(host, &asked), stop).0 };
    let ended = tokio::time::timeout(std::time::Duration::from_secs(60), turn).await;
    assert_eq!(ended.expect("the turn ended"), Ok(true));
    let ends = tool_ends(host);
    assert_eq!(results(&saved(host).messages), ends, "kept as it was shown");
    ends
}

/// Every tool result in `messages`, in order, and whether it is an error.
fn results<M: std::borrow::Borrow<Message>>(messages: &[M]) -> Vec<(String, bool)> {
    let contents = messages.iter().filter_map(|m| match m.borrow() {
        Message::User { content } => Some(content.iter()),
        _ => None,
    });
    contents
        .flatten()
        .filter_map(|c| match c {
            UserContent::ToolResult(r) => match &r.content[..] {
                [ToolResultContent::Text(t)] => Some((t.text.clone(), r.is_error)),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

fn error(text: &str) -> (String, bool) {
    (text.into(), true)
}

const NOT_STARTED: &str =
    "Not started: the reply was stopped before this call ran. Nothing was done.";
const MAY_HAVE: &str = "Stopped while it ran: it may have done part or all of its work. Check \
    what was done before you do it again.";
const ONLY_READ: &str = "Stopped before it finished. It only reads, so nothing was changed.";
const CUT_OFF: &str = "No result: Cortex closed, or the reply broke off, before this call's was \
    kept. It may have done nothing, part or all of its work. Check what was done before you do it \
    again.";
const CUT_OFF_READ: &str = "No result: Cortex closed, or the reply broke off, before this call's \
    was kept. It only reads, so nothing was changed.";

#[tokio::test]
async fn a_call_that_ended_before_stop_keeps_its_result() {
    let names = [
        "echo__look",
        "echo__slow_write",
        "echo__slow_look",
        "echo__write",
    ];
    let (host, reached) = chat(&names, &["write", "slow_write"]);
    let ends = stopped_once(&host, || reached.lock().unwrap().len() == 4).await;
    let real = |tool: &str| (format!("the result of {tool}"), false);
    let expected = [
        real("look"),
        error(MAY_HAVE),
        error(ONLY_READ),
        real("write"),
    ];
    assert_eq!(ends, expected);
}

#[tokio::test]
async fn a_call_whose_card_waits_at_stop_did_nothing() {
    // The second waits for its turn after the first one's card.
    let (host, reached) = chat(&["echo__write", "echo__slow_write"], &[]);
    host.card_stays.store(true, Ordering::SeqCst);
    let ends = stopped_once(&host, || !host.approvals.lock().unwrap().is_empty()).await;
    assert_eq!(ends, [error(NOT_STARTED), error(NOT_STARTED)]);
    assert!(reached.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_call_after_the_one_that_ran_at_stop_did_nothing() {
    let (host, reached) = chat(&["echo__slow_write", "echo__write"], &[]);
    *host.answer.lock().unwrap() = crate::tools::registry::ApprovalDecision::Once;
    let ends = stopped_once(&host, || !reached.lock().unwrap().is_empty()).await;
    assert_eq!(ends, [error(MAY_HAVE), error(NOT_STARTED)]);
    assert_eq!(*reached.lock().unwrap(), ["slow_write"]);
}

/// What a server added by hand says of its tools is not believed, and an engine's tool whose
/// workers can act is not one that reads.
#[tokio::test]
async fn what_is_not_known_to_read_may_have_acted() {
    let (host, _) = chat(&["echo__slow_look"], &["slow_look"]);
    let reached = desk(&host, false, &["slow_look"]);
    *host.answer.lock().unwrap() = crate::tools::registry::ApprovalDecision::Once;
    let ends = stopped_once(&host, || !reached.lock().unwrap().is_empty()).await;
    assert_eq!(ends, [error(MAY_HAVE)]);
    let reads = |name: &str| stopped::reads(&host.registry, name, &json!({}));
    assert!(!reads(builtins::DELEGATE) && !reads("script__unknown"));
    assert!(reads(builtins::WEB_SEARCH) && reads(ASK_USER));
}

/// A chat whose last message, or one in the middle, calls `names` without a result.
fn cut_off(host: &TestHost, names: &[&str], after: Vec<Message>) {
    let mut chat = Conversation::new("chat-1".into(), None, Some("mock/main".into()));
    let calls = names.iter().enumerate().map(|(n, name)| {
        let function = ToolFunction::new(ToolName::new(*name).unwrap(), json!({}));
        AssistantContent::ToolCall(ToolCall::from_wire(format!("call-{n}"), function))
    });
    chat.messages.push(Message::user("Go"));
    let calls = AssistantMessage::new(calls.collect());
    chat.messages.push(Message::Assistant(calls));
    chat.messages.extend(after);
    store::save_conversation(host.dir.path(), &chat).unwrap();
}

/// What the window gets for each call, while a turn of the chat is `running` or not.
fn shown(host: &TestHost, running: bool) -> Vec<(Option<String>, bool)> {
    let chat = saved(host);
    let mut turns = store::view(&chat).turns;
    stopped::close_shown(&mut turns, &chat, || running, &host.registry);
    let parts = turns.into_iter().flat_map(|t| t.parts);
    parts
        .filter_map(|p| match p {
            store::Part::Tool {
                output, is_error, ..
            } => Some((output, is_error)),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn a_call_cut_off_by_closing_is_told_to_the_model_and_shown() {
    let (host, model) = host_with(vec![says("I checked first.")]);
    let reached = desk(&host, true, &["write"]);
    cut_off(&host, &["echo__write", "echo__look"], vec![]);
    let expected = [error(CUT_OFF), error(CUT_OFF_READ)];
    let told = expected.clone().map(|(text, failed)| (Some(text), failed));
    assert_eq!(shown(&host, false), told);
    // The same calls while they run have no result yet.
    assert_eq!(shown(&host, true), [(None, false), (None, false)]);

    let again = TurnRequest {
        resume: true,
        ..request("", ApprovalMode::Ask)
    };
    run(&host, &again).await.unwrap();
    let sent = &model.requests()[0].chat_history;
    assert_eq!(results(sent), expected);
    // Right after the calls, before what the app adds to go on.
    let step = sent
        .iter()
        .position(|m| matches!(**m, Message::Assistant(_)));
    assert_eq!(results(&sent[step.unwrap() + 1..][..1]), expected);
    assert!(reached.lock().unwrap().is_empty(), "nothing runs by itself");
    assert_eq!(shown(&host, false), told);
}

/// A chat that went on after such a call, before this change.
#[tokio::test]
async fn an_old_chat_with_a_call_without_a_result_says_so_too() {
    let (host, model) = host_with(vec![says("Hello.")]);
    desk(&host, true, &[]);
    let after = vec![Message::user("And now?"), Message::assistant("Nothing.")];
    cut_off(&host, &["echo__write"], after);
    run(&host, &request("Hi", ApprovalMode::Ask)).await.unwrap();
    assert_eq!(results(&model.requests()[0].chat_history), [error(CUT_OFF)]);
    // Also while another reply is being written.
    assert_eq!(shown(&host, true), [(Some(CUT_OFF.into()), true)]);
    let kept = saved(&host).messages;
    assert!(
        results(&kept).is_empty(),
        "the saved messages keep their places"
    );
}

/// A read whose own declaration asks for a card at the registry's gate.
pub(super) fn declared_ask(host: &TestHost) {
    host.registry.register(Desk {
        vetted: true,
        reached: Arc::default(),
        ask_on_read: true,
    });
    host.registry.set_connector_enabled(DESK, true);
}
