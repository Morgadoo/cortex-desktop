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
use crate::chat::tools::execute_with;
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
    asked: bool,
) -> crate::chat::tools::Outcome {
    execute_with(
        &Default::default(),
        host,
        decisor,
        tool,
        input,
        mode,
        asked,
        "conversation-1",
        &SessionScope::global(),
        None,
        false,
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
            let out = run(&host, decisor, &tool, input.clone(), mode, false).await;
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

#[tokio::test]
async fn a_raised_ask_shows_the_decisor_s_reason_on_the_card() {
    let (tool, input) = edit();
    for mode in [ApprovalMode::Auto, ApprovalMode::AcceptEdits] {
        let host = TestHost::new();
        let (decisor, _) = scripted(reply([0.0, 0.0, 1.0, 0.0]));
        let out = run(&host, decisor, &tool, input.clone(), mode, false).await;
        assert!(out.text.contains("declined"), "{}", out.text);
        let reasons = host.reasons.lock().unwrap().clone();
        assert_eq!(
            reasons,
            ["the Decisor asks first: this may be hard to undo"],
            "{mode:?}"
        );
    }
}

#[tokio::test]
async fn a_call_already_approved_gets_no_second_card_from_the_decisor() {
    let (tool, input) = edit();
    let host = TestHost::new();
    let (decisor, model) = scripted(reply([0.0, 0.0, 0.0, 1.0]));
    run(&host, decisor, &tool, input, ApprovalMode::Auto, true).await;
    assert!(host.approvals.lock().unwrap().is_empty());
    assert_eq!(model.calls.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn the_heuristic_alone_raises_sending_an_email_in_full_auto() {
    let host = TestHost::new();
    let send = tool("email", "send_email");
    let out = run(
        &host,
        Arc::new(Decisor::new()),
        &send,
        json!({"to": "someone@example.com", "body": "hi"}),
        ApprovalMode::Auto,
        false,
    )
    .await;
    assert!(out.text.contains("declined"), "{}", out.text);
    assert_eq!(
        host.reasons.lock().unwrap().clone(),
        ["the Decisor asks first: this may be hard to undo"]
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
    run(&host, decisor, &post, input, ApprovalMode::Auto, false).await;
    let reasons = host.reasons.lock().unwrap().clone();
    assert_eq!(reasons.len(), 1, "one card: {reasons:?}");
    assert!(
        reasons[0].contains("the Decisor asks first")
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
    // Ask mode asks for any change; Full auto and Edits on its own ask through the Decisor.
    for mode in [
        ApprovalMode::Ask,
        ApprovalMode::AcceptEdits,
        ApprovalMode::Auto,
    ] {
        let host = TestHost::new();
        let out = run(
            &host,
            Arc::new(Decisor::new()),
            &send,
            input.clone(),
            mode,
            false,
        )
        .await;
        assert!(out.text.contains("declined"), "{mode:?}: {}", out.text);
    }
    // A scheduled run allowed to make changes sends without asking (the call reaches the
    // registry, which has no email connector here).
    let host = TestHost::new();
    let out = run(
        &host,
        Arc::new(Decisor::new()),
        &send,
        input,
        ApprovalMode::Autonomous,
        false,
    )
    .await;
    assert!(host.approvals.lock().unwrap().is_empty());
    assert!(!out.text.contains("nobody is watching"), "{}", out.text);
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
            let out = run(&host, decisor, &tool, json!({"to": "a@b.c"}), mode, false).await;
            assert!(out.is_error, "{mode:?}: {}", out.text);
            let reasons = host.reasons.lock().unwrap().clone();
            match mode {
                ApprovalMode::Ask | ApprovalMode::AcceptEdits | ApprovalMode::Auto => {
                    assert_eq!(reasons, [why], "{mode:?}");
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
async fn code_auto_shows_both_decisions_without_asking() {
    let host = TestHost::new();
    let notes = Default::default();
    for (probabilities, blocked) in [([1., 0., 0., 0.], false), ([0., 0., 0., 1.], true)] {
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
        assert_eq!(result.is_err(), blocked);
    }
    let saved = notes.lock().unwrap();
    assert!(saved[0].starts_with("Allowed automatically: "));
    assert!(saved[1].starts_with("Blocked automatically: "));
    assert!(host.approvals.lock().unwrap().is_empty());
}
