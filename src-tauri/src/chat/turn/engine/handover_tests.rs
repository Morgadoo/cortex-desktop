//! What lasts beyond a chat (change `approvals-cover-what-runs`), in whole turns.

use std::sync::Arc;

use rig_core::test_utils::{MockCompletionModel, MockStreamEvent};
use serde_json::json;

use super::turn_tests::{calls, request, run, says, tool_ends};
use super::*;
use crate::chat::host::testing::TestHost;
use crate::chat::scheduled_runs::{ScheduledRun, ScheduledRuns, StepLeftOut};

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
