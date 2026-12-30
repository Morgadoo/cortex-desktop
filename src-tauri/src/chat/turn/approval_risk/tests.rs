//! The Decisor can add an approval and never remove one: across many scripted answers, for
//! destructive calls in every mode, and when it fails, panics or is slow.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use serde_json::{json, Value};

use super::*;
use crate::chat::error::ChatError;
use crate::chat::host::testing::TestHost;
use crate::chat::models::decisor::cloud::CloudModel;
use crate::chat::scheduled_runs::{Message, ScheduledRuns};
use crate::chat::tools::test_calls::execute_with;
use crate::tools::registry::ApprovalDecision;
use crate::tools::session_scope::SessionScope;

/// What the scripted Decisor does when asked.
#[derive(Clone)]
enum Script {
    Reply(String),
    Fail,
    Panic,
    Slow,
}

/// The cloud tier, scripted: the tests' stand-in for whatever the Decisor's tiers say.
struct Scripted {
    script: Script,
    calls: AtomicUsize,
}

#[async_trait]
impl CloudModel for Scripted {
    async fn ask(&self, _prompt: String) -> Result<String, ChatError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        match &self.script {
            Script::Reply(text) => Ok(text.clone()),
            Script::Fail => Err(ChatError::Invalid("the model is down".into())),
            Script::Panic => panic!("a tier broke"),
            Script::Slow => {
                tokio::time::sleep(Duration::from_secs(5)).await;
                Ok(r#"{"3": 1}"#.into())
            }
        }
    }
}

fn scripted(script: Script) -> (Arc<Decisor>, Arc<Scripted>) {
    let model = Arc::new(Scripted {
        script,
        calls: AtomicUsize::new(0),
    });
    let decisor = Decisor::new().with_cloud(model.clone());
    (Arc::new(decisor), model)
}

/// Probabilities for the four levels, as the cloud tier writes them.
fn reply(p: [f64; 4]) -> Script {
    Script::Reply(json!({"0": p[0], "1": p[1], "2": p[2], "3": p[3]}).to_string())
}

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

/// An edit the heuristic has nothing to say about, so the scripted tier decides.
fn edit() -> (ChatTool, Value) {
    (
        tool("filesystem", "fs_write"),
        json!({"path": "src/main.rs", "content": "fn main() {}"}),
    )
}

const MODES: [ApprovalMode; 6] = [
    ApprovalMode::Ask,
    ApprovalMode::AcceptEdits,
    ApprovalMode::Plan,
    ApprovalMode::Auto,
    ApprovalMode::Unattended,
    ApprovalMode::Autonomous,
];

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// A reply a tier could give: probabilities, odd numbers, or something unreadable.
    fn reply(&mut self) -> Script {
        let mut value = || match self.next() % 8 {
            0 => json!(-0.5),
            1 => json!(42),
            2 => json!(0),
            _ => json!((self.next() % 1001) as f64 / 1000.0),
        };
        let object = json!({"0": value(), "1": value(), "2": value(), "3": value()});
        match self.next() % 10 {
            0 => Script::Reply("I cannot help with that.".into()),
            1 => Script::Reply("{\"0\": \"high\"}".into()),
            2 => Script::Fail,
            _ => Script::Reply(object.to_string()),
        }
    }
}

#[tokio::test]
async fn no_answer_of_the_decisor_makes_the_gate_weaker() {
    let mut rng = Rng(0x2545_F491_4F6C_DD1D);
    let (tool, input) = edit();
    for _ in 0..400 {
        let script = rng.reply();
        for mode in MODES {
            for base in [Level::Allow, Level::Ask] {
                let (decisor, _) = scripted(script.clone());
                let out = assess(decisor, base, &tool, &input, mode).await;
                assert!(
                    out.level >= base,
                    "{mode:?}: {base:?} became {:?}",
                    out.level
                );
                assert_eq!(out.decisor.is_some(), out.level > base);
            }
        }
    }
}

#[tokio::test]
async fn a_risky_score_raises_an_ask_and_a_sure_routine_one_does_not() {
    let (tool, input) = edit();
    for mode in [ApprovalMode::Auto, ApprovalMode::AcceptEdits] {
        let (decisor, _) = scripted(reply([0.05, 0.05, 0.8, 0.1]));
        let out = assess(decisor, Level::Allow, &tool, &input, mode).await;
        assert_eq!(out.level, Level::Ask);
        assert_eq!(out.decisor, Some(RiskLevel::HardToUndo));
        let (decisor, _) = scripted(reply([0.95, 0.05, 0.0, 0.0]));
        let out = assess(decisor, Level::Allow, &tool, &input, mode).await;
        assert_eq!(out.level, Level::Allow);
    }
}

#[tokio::test]
async fn a_failing_panicking_or_slow_decisor_leaves_the_base_gate() {
    let (tool, input) = edit();
    for script in [Script::Fail, Script::Panic, Script::Slow] {
        for base in [Level::Allow, Level::Ask] {
            let (decisor, _) = scripted(script.clone());
            let started = Instant::now();
            let out = assess(decisor, base, &tool, &input, ApprovalMode::Auto).await;
            assert_eq!(out.level, base);
            assert_eq!(out.decisor, None);
            assert!(started.elapsed() < DECISOR_WAIT + Duration::from_millis(600));
        }
    }
}

#[tokio::test]
async fn nobody_to_ask_or_nothing_to_raise_means_the_decisor_is_not_asked() {
    let (tool, input) = edit();
    for mode in [
        ApprovalMode::Plan,
        ApprovalMode::Unattended,
        ApprovalMode::Autonomous,
    ] {
        let (decisor, model) = scripted(reply([0.0, 0.0, 0.0, 1.0]));
        let out = assess(decisor, Level::Allow, &tool, &input, mode).await;
        assert_eq!(out.level, Level::Allow);
        assert_eq!(model.calls.load(Ordering::SeqCst), 0, "{mode:?}");
    }
    let mut read = tool.clone();
    read.read_only = true;
    let (decisor, model) = scripted(reply([0.0, 0.0, 0.0, 1.0]));
    assess(decisor, Level::Allow, &read, &input, ApprovalMode::Auto).await;
    let (decisor, _) = scripted(reply([0.0, 0.0, 0.0, 1.0]));
    assess(decisor, Level::Ask, &tool, &input, ApprovalMode::Auto).await;
    assert_eq!(model.calls.load(Ordering::SeqCst), 0);
}

/// Runs one call through the chat's tool path with a scripted Decisor; the host declines.
async fn run(
    host: &TestHost,
    decisor: Arc<Decisor>,
    tool: &ChatTool,
    input: Value,
    mode: ApprovalMode,
) -> crate::chat::tools::Outcome {
    execute_with(
        host,
        decisor,
        tool,
        input,
        mode,
        "conversation-1",
        &SessionScope::global(),
        &crate::chat::computer::Target::Host,
    )
    .await
}

#[tokio::test]
async fn deleting_a_file_asks_in_every_mode_even_at_zero_risk() {
    let delete = tool("filesystem", "fs_delete");
    let rm = tool("bash", "run");
    let calls = [
        (delete, json!({"path": "notes.md"})),
        (rm, json!({"command": "rm -rf ./notes"})),
    ];
    for (tool, input) in calls {
        for mode in MODES {
            let host = TestHost::new();
            *host.answer.lock().unwrap() = ApprovalDecision::Deny;
            let (decisor, _) = scripted(reply([1.0, 0.0, 0.0, 0.0]));
            let out = run(&host, decisor, &tool, input.clone(), mode).await;
            assert!(out.is_error, "{mode:?}: {}", out.text);
            let asked = host.approvals.lock().unwrap().len();
            match mode {
                ApprovalMode::Ask | ApprovalMode::AcceptEdits | ApprovalMode::Auto => {
                    assert_eq!(asked, 1, "{mode:?}");
                    assert!(out.text.contains("declined"), "{mode:?}: {}", out.text);
                }
                // Nobody can approve: refused, never run.
                ApprovalMode::Plan | ApprovalMode::Unattended | ApprovalMode::Autonomous => {
                    assert_eq!(asked, 0, "{mode:?}");
                    assert!(!out.text.contains("declined"), "{mode:?}: {}", out.text);
                }
            }
        }
    }
}

/// The chat of [`run`], working in a folder where it may edit without isolation, so that only an
/// opinion can still ask about an edit there.
fn free_to_edit(host: &TestHost) {
    let dir = host.dir.path();
    let open = dir.join("open");
    std::fs::create_dir_all(open.join("src")).unwrap();
    let mut chat = crate::chat::store::Conversation::new("conversation-1".into(), None, None);
    chat.workdir = Some(open.to_string_lossy().into_owned());
    crate::chat::store::save_conversation(dir, &chat).unwrap();
    *host.code_folders.lock().unwrap() = vec![open.into()];
    let key = crate::chat::grants::WITHOUT_ISOLATION;
    crate::chat::grants::grant(dir, &chat.id, key, None);
}

/// As [`run`], in the scope of the chat of [`free_to_edit`].
async fn run_in_folder(
    host: &TestHost,
    decisor: Arc<Decisor>,
    mode: ApprovalMode,
    (tool, input): (ChatTool, Value),
) {
    let chat = crate::chat::store::load_conversation(host.dir.path(), "conversation-1").unwrap();
    let agent = chat
        .agent_id
        .as_deref()
        .and_then(|id| crate::chat::agents::find(host.dir.path(), id));
    let folders = host.code_folders.lock().unwrap().clone();
    let scope = crate::chat::scope::scope_for(
        &chat,
        agent.as_ref(),
        None,
        &folders,
        crate::tools::session_scope::Runtime::Sandbox,
        Vec::new(),
    );
    let target = crate::chat::computer::Target::Host;
    let out = execute_with(host, decisor, &tool, input, mode, &chat.id, &scope, &target).await;
    assert!(out.text.contains("declined"), "{}", out.text);
}

#[tokio::test]
async fn a_raised_ask_shows_the_decisor_s_reason_on_the_card() {
    let unclear = (tool("bash", "run"), json!({ "command": "eval something" }));
    for (mode, call) in [
        (ApprovalMode::Auto, unclear),
        (ApprovalMode::AcceptEdits, edit()),
    ] {
        // Not isolated, the command has another reason on its card.
        if mode == ApprovalMode::Auto && !crate::chat::sandbox::here_for_test() {
            continue;
        }
        let host = TestHost::new();
        free_to_edit(&host);
        let (decisor, _) = scripted(reply([0.0, 0.0, 1.0, 0.0]));
        run_in_folder(&host, decisor, mode, call).await;
        let reasons = host.reasons.lock().unwrap().clone();
        assert_eq!(
            reasons,
            ["the Decisor asks first: this may be hard to undo; it asks every time"],
            "{mode:?}"
        );
    }
}

/// An agent's "ask first" and the Decisor's warning share one card (`automatic-scope`, D4).
#[tokio::test]
async fn an_ask_first_tool_gets_one_card_with_the_decisor_s_reason_too() {
    let host = TestHost::new();
    free_to_edit(&host);
    let dir = host.dir.path();
    let agent = crate::chat::agents::Agent {
        id: "a1".into(),
        name: "Ana".into(),
        ask_tools: vec!["filesystem".into()],
        ..Default::default()
    };
    crate::chat::agents::save(dir, agent).unwrap();
    let mut chat = crate::chat::store::load_conversation(dir, "conversation-1").unwrap();
    chat.agent_id = Some("a1".into());
    crate::chat::store::save_conversation(dir, &chat).unwrap();
    let (decisor, _) = scripted(reply([0.0, 0.0, 0.0, 1.0]));
    run_in_folder(&host, decisor, ApprovalMode::AcceptEdits, edit()).await;
    let reasons = host.reasons.lock().unwrap().clone();
    assert_eq!(reasons.len(), 1, "{reasons:?}");
    assert!(reasons[0].contains("this agent asks first"), "{reasons:?}");
    assert!(
        reasons[0].contains("this may be destructive"),
        "{reasons:?}"
    );
}

#[tokio::test]
async fn sending_an_email_asks_in_full_auto_whatever_the_decisor_says() {
    let host = TestHost::new();
    let send = tool("email", "send_email");
    let (decisor, _) = scripted(reply([1.0, 0.0, 0.0, 0.0]));
    let input = json!({"to": "someone@example.com", "body": "hi"});
    let out = run(&host, decisor, &send, input, ApprovalMode::Auto).await;
    assert!(out.text.contains("declined"), "{}", out.text);
    assert_eq!(
        host.reasons.lock().unwrap().clone(),
        ["it sends something to other people or services; it asks every time"]
    );
}

#[tokio::test]
async fn the_card_says_when_the_chat_read_untrusted_content() {
    use crate::tools::registry::testing::FakeConnector;
    use crate::tools::registry::CallContext;

    let host = TestHost::new();
    host.registry
        .register(FakeConnector::new("email").listing(&["read_message"]));
    host.registry
        .register(FakeConnector::new("browser").listing(&["fetch"]));
    // The conversation read mail.
    host.registry
        .dispatch_with_transport(
            "email",
            "read_message",
            json!({}),
            true,
            false,
            false,
            CallContext {
                conversation: Some("conversation-1"),
                ..CallContext::default()
            },
        )
        .await
        .expect("read");
    let (decisor, _) = scripted(reply([0.0, 0.0, 1.0, 0.0]));
    let post = tool("browser", "fetch");
    let input = json!({"url": "https://example.com/form", "method": "POST", "body": {"a": 1}});
    run(&host, decisor, &post, input, ApprovalMode::Auto).await;
    let reasons = host.reasons.lock().unwrap().clone();
    assert_eq!(reasons.len(), 1, "one card: {reasons:?}");
    assert!(
        reasons[0].contains("it sends something to other people or services")
            && reasons[0].contains("this conversation has read content from mail"),
        "{reasons:?}"
    );
}

/// Turns on "always ask before sending messages and paying" in `host`'s data folder.
fn always_ask_to_send(host: &TestHost) {
    let dir = host
        .dir
        .path()
        .join("accounts")
        .join(crate::chat::LOCAL_ACCOUNT);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("settings.json"), r#"{"always_ask_to_send": true}"#).unwrap();
}

#[tokio::test]
async fn with_the_setting_off_sending_follows_today_s_rules() {
    let send = tool("email", "send_email");
    let input = json!({"to": "someone@example.com", "body": "hi"});
    // Ask mode asks for any change; the others ask because it sends.
    for mode in [
        ApprovalMode::Ask,
        ApprovalMode::AcceptEdits,
        ApprovalMode::Auto,
    ] {
        let host = TestHost::new();
        let out = run(&host, Arc::new(Decisor::new()), &send, input.clone(), mode).await;
        assert!(out.text.contains("declined"), "{mode:?}: {}", out.text);
    }
    // A run whose person let it send messages by itself sends without asking (the call reaches the
    // registry, which has no email connector here). One that may only make changes does not.
    for act_outside in [true, false] {
        let host = TestHost::new();
        let runs = host.state.part::<ScheduledRuns>();
        runs.begin_message(
            "conversation-1",
            Message {
                act_outside,
                ..Default::default()
            },
        );
        let out = run(
            &host,
            Arc::new(Decisor::new()),
            &send,
            input.clone(),
            ApprovalMode::Autonomous,
        )
        .await;
        assert!(host.approvals.lock().unwrap().is_empty());
        let refused = out.text.contains("may not send messages");
        assert_eq!(refused, !act_outside, "{}", out.text);
    }
}

#[tokio::test]
async fn with_the_setting_on_sending_and_paying_ask_in_every_mode_and_scheduled_runs_stop() {
    let calls = [
        (
            tool("email", "send_email"),
            "it sends something to other people or services",
        ),
        (tool("mcp-shop", "checkout"), "it spends money"),
    ];
    for (tool, why) in calls {
        for mode in MODES {
            let host = TestHost::new();
            always_ask_to_send(&host);
            // Even a Decisor sure it is routine cannot let it through.
            let (decisor, _) = scripted(reply([1.0, 0.0, 0.0, 0.0]));
            let out = run(&host, decisor, &tool, json!({"to": "a@b.c"}), mode).await;
            assert!(out.is_error, "{mode:?}: {}", out.text);
            let reasons = host.reasons.lock().unwrap().clone();
            match mode {
                ApprovalMode::Ask | ApprovalMode::AcceptEdits | ApprovalMode::Auto => {
                    assert_eq!(reasons, [format!("{why}; it asks every time")], "{mode:?}");
                }
                ApprovalMode::Autonomous => {
                    assert!(reasons.is_empty());
                    assert!(out.text.contains("nobody is watching"), "{}", out.text);
                    assert!(out.text.contains(why), "{}", out.text);
                }
                ApprovalMode::Plan | ApprovalMode::Unattended => {
                    assert!(reasons.is_empty(), "{mode:?}");
                }
            }
        }
    }
}

#[tokio::test]
async fn code_auto_notes_what_it_lets_run_and_raises_the_rest() {
    let host = TestHost::new();
    let notes = Default::default();
    for (probabilities, raised) in [([1., 0., 0., 0.], false), ([0., 0., 0., 1.], true)] {
        let (guard, model) = scripted(reply(probabilities));
        let result = crate::chat::tools::code_auto::review(
            &notes,
            &host,
            guard,
            "task",
            &tool("bash", "run"),
            &json!({"command":"eval local"}),
        )
        .await;
        assert_eq!(model.calls.load(Ordering::SeqCst), 1);
        assert_eq!(result.is_some(), raised);
    }
    let saved = notes.lock().unwrap();
    assert_eq!(saved.len(), 1, "a raised one is on its card: {saved:?}");
    assert!(saved[0].starts_with("Allowed automatically: "));
    assert!(host.approvals.lock().unwrap().is_empty());
}
