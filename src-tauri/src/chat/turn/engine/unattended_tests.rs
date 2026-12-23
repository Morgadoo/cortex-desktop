//! U2-01: a scheduled run whose task says "pause and tell me" asks on a card wherever it used to
//! refuse: an agent's "ask first" tools, running code and background commands. A run set to
//! refuse keeps refusing, and what is hard to undo is still refused (R6.4).

use std::sync::Arc;

use rig_core::test_utils::MockCompletionModel;
use serde_json::json;

use super::runner::{start_gate, StartGate};
use super::turn_tests::{calls, request, run, says};
use super::*;
use crate::chat::host::testing::TestHost;
use crate::chat::scheduled_runs::{ScheduledRun, ScheduledRuns};

const MODEL: &str = "mock/main";

/// A host whose chat "chat-1" is a scheduled run (pausing when `pauses`), under an agent that
/// asks before `remember`, its model serving `turns`.
fn scheduled_agent_chat(
    pauses: bool,
    turns: Vec<Vec<rig_core::test_utils::MockStreamEvent>>,
) -> Arc<TestHost> {
    let host = Arc::new(TestHost::new());
    host.model(MODEL, MockCompletionModel::from_stream_turns(turns).erase());
    let d = host.dir.path();
    let mut agent = crate::chat::agents::templates().remove(0);
    agent.id = "careful".into();
    agent.tools = Vec::new();
    agent.ask_tools = vec![builtins::REMEMBER.into()];
    crate::chat::agents::save(d, agent).unwrap();
    let mut chat = Conversation::new("chat-1".into(), None, Some(MODEL.into()));
    chat.agent_id = Some("careful".into());
    store::save_conversation(d, &chat).unwrap();
    let runs = host.state.part::<ScheduledRuns>();
    assert!(runs.begin(ScheduledRun {
        task_id: "t1".into(),
        title: "Brief".into(),
        wait: pauses.then(|| std::time::Duration::from_secs(3600)),
        keep_awake: false,
    }));
    runs.attach("t1", "chat-1");
    host
}

fn tool_results(host: &TestHost) -> Vec<(String, bool)> {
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

/// An "ask first" tool in a run allowed to make changes: it asks when the task pauses for
/// approval, and is refused only when the task says "refuse and continue".
#[tokio::test]
async fn an_ask_first_tool_waits_for_approval_in_a_pausing_run() {
    for pauses in [true, false] {
        let host = scheduled_agent_chat(
            pauses,
            vec![
                calls(
                    builtins::REMEMBER,
                    json!({ "fact": "Prefers short briefs" }),
                ),
                says("Done."),
            ],
        );
        *host.answer.lock().unwrap() = crate::tools::registry::ApprovalDecision::Once;
        let mut asked = request("Brief me", ApprovalMode::Autonomous);
        asked.agent_id = Some("careful".into());
        run(&host, &asked).await.unwrap();
        let cards = host.approvals.lock().unwrap().len();
        let results = tool_results(&host);
        if pauses {
            assert_eq!(cards, 1, "asked on a card");
            assert!(!results[0].0.contains("nobody is watching"), "{results:?}");
        } else {
            assert_eq!(cards, 0, "no card");
            assert!(
                results[0].1 && results[0].0.contains("nobody is watching"),
                "{results:?}"
            );
        }
    }
}

/// Code in a scheduled run that pauses asks on a card instead of failing with "may not run code".
#[tokio::test]
async fn code_in_a_pausing_run_asks_instead_of_refusing() {
    let host = scheduled_agent_chat(
        true,
        vec![
            calls(
                sandbox::RUN_CODE,
                json!({ "language": "python", "code": "print(2 + 2)" }),
            ),
            says("Four."),
        ],
    );
    if sandbox::definition(&Default::default(), host.dir.path()).is_none() {
        assert!(
            std::env::var_os("CI").is_none(),
            "CI needs Python for this test"
        );
        return;
    }
    *host.answer.lock().unwrap() = crate::tools::registry::ApprovalDecision::Deny;
    let mut asked = request("Add it up", ApprovalMode::Unattended);
    asked.agent_id = Some("careful".into());
    run(&host, &asked).await.unwrap();
    assert_eq!(
        host.approvals.lock().unwrap().clone(),
        vec![sandbox::RUN_CODE.to_string()]
    );
    let results = tool_results(&host);
    assert!(!results[0].0.contains("may not run code"), "{results:?}");
}

/// Background commands: a pausing run asks, a refusing one refuses, and what is hard to undo is
/// refused in either.
#[test]
fn background_commands_ask_in_a_pausing_run() {
    use ApprovalMode::*;
    assert_eq!(start_gate(Unattended, None, None, true), StartGate::Ask);
    assert!(matches!(
        start_gate(Unattended, None, None, false),
        StartGate::Refuse(_)
    ));
    assert!(matches!(
        start_gate(Unattended, Some("it deletes files recursively"), None, true),
        StartGate::Refuse(t) if t.contains("deletes files")
    ));
    assert!(matches!(
        start_gate(Autonomous, Some("it deletes files recursively"), None, true),
        StartGate::Refuse(_)
    ));
    assert_eq!(start_gate(Autonomous, None, None, false), StartGate::Run);
    assert_eq!(start_gate(Auto, None, None, false), StartGate::Check);
    assert_eq!(
        start_gate(Auto, Some("it runs as administrator"), None, false),
        StartGate::Ask
    );
    assert_eq!(start_gate(Ask, None, None, false), StartGate::Ask);
    assert!(matches!(
        start_gate(Plan, None, None, true),
        StartGate::Refuse(_)
    ));
}

#[test]
fn a_task_with_no_model_runs_on_the_default_the_composer_shows() {
    use super::scheduled::task_model;
    let balanced = crate::chat::profiles::Profile::Balanced.reference();
    assert_eq!(task_model(None, None, None), balanced);
    assert_eq!(task_model(None, None, Some("openai/gpt-5")), "openai/gpt-5");
    assert_eq!(
        task_model(
            None,
            Some("anthropic/claude-haiku-5-5"),
            Some("openai/gpt-5")
        ),
        "anthropic/claude-haiku-5-5"
    );
    assert_eq!(
        task_model(Some("openai/o5"), Some("anthropic/claude-haiku-5-5"), None),
        "openai/o5"
    );
}
