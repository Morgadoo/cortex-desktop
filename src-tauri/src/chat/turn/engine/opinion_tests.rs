//! One card per question, with fixed reasons (change `automatic-scope`, D4): what the app does by
//! itself follows the approval mode, the agent's "ask first" and a reviewer join the rule's own
//! card, and no card carries a model's words.

use std::sync::Arc;

use rig_core::test_utils::MockCompletionModel;
use serde_json::json;

use super::turn_tests::{calls, request, run, says, tool_ends, with_reviewer};
use super::*;
use crate::chat::host::testing::TestHost;
use crate::tools::registry::testing::FakeConnector;
use crate::tools::registry::ApprovalDecision;

/// One turn of `host`'s chat whose model makes the `steps`, one after the other.
async fn turn(host: &Arc<TestHost>, mode: ApprovalMode, steps: Vec<(&str, Value)>) {
    let mut turns: Vec<_> = steps
        .into_iter()
        .map(|(n, input)| calls(n, input))
        .collect();
    turns.push(says("Done."));
    turns.push(says("Nothing more."));
    let model = MockCompletionModel::from_stream_turns(turns).erase();
    host.model("mock/main", model);
    run(host, &request("Go on", mode)).await.unwrap();
}

fn host(answer: ApprovalDecision) -> Arc<TestHost> {
    let host = Arc::new(TestHost::new());
    *host.answer.lock().unwrap() = answer;
    host
}

fn reasons(host: &TestHost) -> Vec<String> {
    host.reasons.lock().unwrap().clone()
}

/// Whether `run_code` runs isolated here.
fn isolated(host: &TestHost) -> bool {
    let bench = Default::default();
    let found = sandbox::definition(&bench, host.dir.path()).is_some()
        && sandbox::isolated(&bench, host.dir.path());
    if !found {
        eprintln!("not checked here: nothing isolates code on this computer");
    }
    found
}

/// Making a game: the files, a check of the code in Node, an edit tried in a temporary folder, one
/// in place, and the test files deleted. All of it is what was asked and stays in the chat's own
/// folder, so nothing asks.
#[tokio::test]
async fn writing_testing_editing_and_tidying_a_game_in_the_chats_folder_takes_no_card() {
    let host = host(ApprovalDecision::Deny);
    if !isolated(&host) {
        return;
    }
    let write = "mkdir -p blocks && cd blocks\n\
        cat > index.html <<'EOF'\n<canvas id=\"c\"></canvas><script src=\"game.js\"></script>\nEOF\n\
        cat > game.js <<'EOF'\nconst world = new Map();\nfunction place(x, y) { world.set(`${x},${y}`, 1); }\nplace(0, 1);\nEOF\n\
        ls -la\nif command -v node >/dev/null; then node --check game.js && echo OK; fi";
    let test = "const vm = require('vm'), fs = require('fs');\n\
        const code = fs.readFileSync('blocks/game.js', 'utf8');\n\
        const stub = new Proxy(function () {}, { get: () => stub, apply: () => stub });\n\
        const context = vm.createContext({ document: stub, window: stub, Map });\n\
        vm.runInContext(code + '; globalThis.size = world.size', context);\n\
        console.log(JSON.stringify({ size: context.size }));";
    let edit = "cd blocks\n\
        cat > /tmp/part.js <<'EOF'\nfunction remove(x, y) { world.delete(`${x},${y}`); }\nEOF\n\
        cat /tmp/part.js >> game.js\ncp game.js /tmp/game.js\n\
        echo 'console.log(\"ok\")' > /tmp/test.js\nif command -v node >/dev/null; then node /tmp/test.js; fi";
    let replace = "cd blocks && sed -i 's/place(0, 1)/place(2, 3)/' game.js\n\
        for n in 1 2 3; do cp game.js t$n.js; done; ls t3.js\n\
        if command -v node >/dev/null; then node --check t1.js && echo OK; fi";
    let code = |language: &str, code: &str, timeout: u32| {
        let input = json!({ "language": language, "code": code, "timeout": timeout });
        (sandbox::RUN_CODE, input)
    };
    let steps = vec![
        code("bash", write, 60),
        code("javascript", test, 120),
        code("bash", edit, 300),
        code("bash", replace, 60),
        code("bash", "rm -f blocks/t1.js blocks/t2.js blocks/t3.js", 60),
    ];
    turn(&host, ApprovalMode::Auto, steps).await;
    assert!(reasons(&host).is_empty(), "{:?}", reasons(&host));
    let ends = tool_ends(&host);
    assert_eq!(ends.len(), 5);
    let failed = |n: usize| ends[n].1;
    assert!(![0, 2, 3, 4].into_iter().any(failed), "{ends:?}");
    let folder = sandbox::workspace(host.dir.path(), "chat-1").unwrap();
    let game = std::fs::read_to_string(folder.join("blocks/game.js")).unwrap();
    assert!(
        game.contains("function remove") && game.contains("place(2, 3)"),
        "{game}"
    );
    assert!(!folder.join("blocks/t3.js").exists());
}

/// The reviewer model the person chose can add a card, which says so in the app's own words.
#[tokio::test]
async fn a_reviewers_words_are_not_the_cards_reason() {
    let host = host(ApprovalDecision::Always);
    if !isolated(&host) {
        return;
    }
    let reviewer = with_reviewer(&host, "ASK: the code is a preview that stubs the glob");
    let code = json!({ "language": "bash", "code": "echo hello" });
    for asked in 1..=2 {
        let step = vec![(sandbox::RUN_CODE, code.clone())];
        turn(&host, ApprovalMode::Auto, step).await;
        assert_eq!(reviewer.requests().len(), asked);
        // "Always allow" on it keeps nothing.
        assert_eq!(reasons(&host).len(), asked);
    }
    assert_eq!(
        reasons(&host)[0],
        "the reviewer model you chose wants you to look at it; it asks every time"
    );
}

/// An agent's "ask first" tool shows the rule's reason on the same card, and no second one comes.
#[tokio::test]
async fn an_ask_first_card_says_everything_once() {
    let host = host(ApprovalDecision::Once);
    let dir = host.dir.path();
    let agent = agents::Agent {
        id: "a1".into(),
        name: "Ana".into(),
        ask_tools: vec![builtins::DELETE_TODO.into(), builtins::LIST_TODOS.into()],
        ..Default::default()
    };
    agents::save(dir, agent).unwrap();
    let mut chat = Conversation::new("chat-1".into(), None, None);
    chat.agent_id = Some("a1".into());
    store::save_conversation(dir, &chat).unwrap();
    let steps = vec![
        (builtins::DELETE_TODO, json!({ "id": "missing" })),
        (builtins::LIST_TODOS, json!({})),
    ];
    turn(&host, ApprovalMode::Auto, steps).await;
    assert_eq!(
        reasons(&host),
        [
            "it deletes something; this agent asks first before using it; it asks every time",
            "this agent asks first before using it",
        ]
    );
    let shown = host.approvals.lock().unwrap().clone();
    assert_eq!(shown, [builtins::DELETE_TODO, builtins::LIST_TODOS]);
}

/// What the app does by itself, outside the connectors, asks in Ask and Accept edits, runs in
/// Automatic and in a routine that may make changes, and is refused in Plan and in any other
/// routine. "Always allow" lets the next one run, but not where changes are refused.
#[tokio::test]
async fn changes_outside_the_connectors_follow_the_approval_mode() {
    use ApprovalMode::*;
    let schedule = || {
        let task =
            json!({ "title": "News", "prompt": "Brief me", "frequency": "daily", "time": "09:00" });
        vec![(builtins::SCHEDULE_TASK, task)]
    };
    let made = |host: &TestHost| crate::chat::tasks::load(host.dir.path()).len();
    for (mode, asks, runs) in [
        (Ask, true, true),
        (AcceptEdits, true, true),
        (Plan, false, false),
        (Auto, false, true),
        (Unattended, false, false),
        (Autonomous, false, true),
    ] {
        let host = host(ApprovalDecision::Once);
        turn(&host, mode, schedule()).await;
        assert_eq!(reasons(&host).len(), usize::from(asks), "{mode:?}");
        assert_eq!(
            made(&host),
            usize::from(runs),
            "{mode:?}: {:?}",
            tool_ends(&host)
        );
    }
    let host = host(ApprovalDecision::Always);
    for mode in [Ask, Ask, Plan, Unattended] {
        turn(&host, mode, schedule()).await;
    }
    assert_eq!((reasons(&host).len(), made(&host)), (1, 2));
}

/// "Always allow" can come from the chat's card or from Activity (a messenger only offers once).
/// Where nothing may be kept, it counts for that call alone.
#[tokio::test]
async fn always_counts_once_where_nothing_may_be_kept() {
    let host = host(ApprovalDecision::Always);
    let shell = FakeConnector::new("bash")
        .listing(&["run"])
        .taking(&["command"]);
    let mail = FakeConnector::new("email").listing(&["send_email"]);
    host.registry.register(shell);
    host.registry.register(mail);
    let push = json!({ "command": "git push origin HEAD" });
    for (tool, input) in [
        ("bash__run", push),
        ("email__send_email", json!({ "body": "hello" })),
        (builtins::DELETE_TODO, json!({ "id": "missing" })),
    ] {
        let before = reasons(&host).len();
        let twice = vec![(tool, input.clone()), (tool, input)];
        turn(&host, ApprovalMode::Auto, twice).await;
        let shown = reasons(&host).split_off(before);
        assert_eq!(shown.len(), 2, "{tool}: {shown:?}");
        let every_time = |why: &String| why.contains("it asks every time");
        assert!(shown.iter().all(every_time), "{tool}: {shown:?}");
    }
    assert!(crate::chat::grants::list(host.dir.path()).is_empty());
}

/// "Always allow" on the card of an agent that asks first about code is for that chat and for
/// isolated code. Only where the mode asked too does it turn on the setting of every chat.
#[tokio::test]
async fn a_yes_to_an_agents_code_stays_in_its_chat_and_isolation() {
    for (mode, every_chat) in [(ApprovalMode::Auto, false), (ApprovalMode::Ask, true)] {
        let host = host(ApprovalDecision::Always);
        if !isolated(&host) {
            return;
        }
        let dir = host.dir.path();
        let agent = agents::Agent {
            id: "a1".into(),
            name: "Ana".into(),
            ask_tools: vec![sandbox::RUN_CODE.into()],
            ..Default::default()
        };
        agents::save(dir, agent).unwrap();
        let mut chat = Conversation::new("chat-1".into(), None, None);
        chat.agent_id = Some("a1".into());
        store::save_conversation(dir, &chat).unwrap();
        let code = || {
            vec![(
                sandbox::RUN_CODE,
                json!({ "language": "bash", "code": "echo hello" }),
            )]
        };
        for _ in 0..2 {
            turn(&host, mode, code()).await;
            assert_eq!(reasons(&host).len(), 1, "{mode:?}");
        }
        assert_eq!(sandbox::always_allowed(dir), every_chat, "{mode:?}");
        let kept = crate::chat::grants::list(dir).into_iter().map(|g| g.tool);
        assert_eq!(kept.collect::<Vec<_>>(), ["isolated_code:run_code"]);
        // Once nothing isolates it, the yes covers it no more.
        let without = sandbox::unsandboxed_for_test();
        without.lock().unwrap().push(dir.to_path_buf());
        turn(&host, mode, code()).await;
        assert_eq!(reasons(&host).len(), 2, "{mode:?}");
    }
}
