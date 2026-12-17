//! An agent's `computer` calls through the chat's tool path: they go to its machine, never to
//! the person's screen, and inside it only what sends, pays or says nothing asks (R6.4).

use super::*;
use crate::chat::host::testing::TestHost;
use crate::chat::machines::screen::NOT_RUNNING;
use crate::chat::models::decisor::Decisor;
use crate::tools::registry::ApprovalDecision;

const MODES: [ApprovalMode; 6] = [
    ApprovalMode::Ask,
    ApprovalMode::AcceptEdits,
    ApprovalMode::Plan,
    ApprovalMode::Auto,
    ApprovalMode::Unattended,
    ApprovalMode::Autonomous,
];

fn computer() -> ChatTool {
    crate::chat::machines::screen::definition()
}

fn machine() -> Target {
    // No machine of this agent exists anywhere, so a call that runs meets "not running".
    Target::Machine {
        agent: "r64-test-agent-without-container".into(),
    }
}

/// Runs one call on `target` in `mode`; the host declines any card.
async fn call(host: &TestHost, input: Value, mode: ApprovalMode, target: &Target) -> Outcome {
    execute_with(
        host,
        std::sync::Arc::new(Decisor::new()),
        &computer(),
        input,
        mode,
        false,
        "conversation-1",
        &SessionScope::global(),
        None,
        false,
        target,
    )
    .await
}

/// What a call that reached the machine path says: never anything from the person's screen.
fn reached_the_machine(out: &Outcome) -> bool {
    out.is_error && (out.text == NOT_RUNNING || out.text.contains("cannot be reached"))
}

#[test]
fn an_agent_with_a_machine_targets_it() {
    assert_eq!(
        Target::of_agent(Some(("a1", true))),
        Target::Machine { agent: "a1".into() }
    );
    assert_eq!(Target::of_agent(Some(("a1", false))), Target::Host);
    assert_eq!(Target::of_agent(None), Target::Host);
    assert_eq!(effects_of(&computer(), &machine()), Effects::InsideMachine);
    assert_eq!(effects_of(&computer(), &Target::Host), Effects::Host);
    let mut shell = computer();
    shell.connector_id = Some("bash".into());
    assert_eq!(effects_of(&shell, &machine()), Effects::Host);
    assert_eq!(gate_id("computer", &machine()), "machine");
    assert_eq!(gate_id("computer", &Target::Host), "computer");
    assert_eq!(gate_id("bash", &machine()), "bash");
}

#[tokio::test]
async fn a_click_inside_the_machine_runs_there_without_a_card() {
    let click = json!({ "action": "click", "x": 10, "y": 20, "intent": "click the name field" });
    for mode in MODES {
        let host = TestHost::new();
        let out = call(&host, click.clone(), mode, &machine()).await;
        assert!(host.approvals.lock().unwrap().is_empty(), "{mode:?}");
        if mode == ApprovalMode::Plan {
            assert!(out.text.starts_with("Plan mode"), "{}", out.text);
        } else {
            assert!(reached_the_machine(&out), "{mode:?}: {}", out.text);
        }
    }
    // A screenshot goes there too.
    let host = TestHost::new();
    let out = call(
        &host,
        json!({ "action": "screenshot" }),
        ApprovalMode::Ask,
        &machine(),
    )
    .await;
    assert!(reached_the_machine(&out), "{}", out.text);
}

#[tokio::test]
async fn submitting_or_paying_inside_the_machine_asks_or_is_refused() {
    for intent in ["submit the form", "pay for the order", "post the comment"] {
        let input = json!({ "action": "click", "x": 1, "y": 2, "intent": intent });
        for mode in MODES {
            let host = TestHost::new();
            *host.answer.lock().unwrap() = ApprovalDecision::Deny;
            let out = call(&host, input.clone(), mode, &machine()).await;
            assert!(out.is_error, "{mode:?} {intent}");
            assert!(!reached_the_machine(&out), "{mode:?} {intent}: ran");
            match mode {
                ApprovalMode::Ask | ApprovalMode::AcceptEdits | ApprovalMode::Auto => {
                    assert_eq!(host.approvals.lock().unwrap().len(), 1, "{mode:?}");
                    assert!(out.text.contains("declined"), "{}", out.text);
                }
                _ => assert!(host.approvals.lock().unwrap().is_empty(), "{mode:?}"),
            }
        }
    }
    // Found in the real run: the model wrote its intent in Portuguese. Marked irreversible, it
    // still asks.
    let host = TestHost::new();
    let marked = json!({ "action": "click", "x": 1, "y": 2, "intent": "submeter o formulário", "irreversible": true });
    let out = call(&host, marked, ApprovalMode::Ask, &machine()).await;
    assert_eq!(host.approvals.lock().unwrap().len(), 1);
    assert!(out.text.contains("declined"), "{}", out.text);
    // Approved, it runs inside the machine.
    let host = TestHost::new();
    *host.answer.lock().unwrap() = ApprovalDecision::Once;
    let submit = json!({ "action": "key", "keys": "Return", "intent": "submit the form" });
    let out = call(&host, submit, ApprovalMode::Ask, &machine()).await;
    assert_eq!(host.approvals.lock().unwrap().len(), 1);
    assert!(reached_the_machine(&out), "{}", out.text);
}

#[tokio::test]
async fn an_action_without_an_intent_asks_as_on_the_host() {
    let host = TestHost::new();
    let bare = json!({ "action": "click", "x": 1, "y": 2 });
    let out = call(&host, bare, ApprovalMode::Ask, &machine()).await;
    assert_eq!(host.approvals.lock().unwrap().len(), 1);
    assert!(out.text.contains("declined"), "{}", out.text);
}

#[tokio::test]
async fn the_person_s_screen_keeps_its_approvals() {
    // Without a machine a click asks in Ask mode, as before, and is refused when nobody watches.
    let click = json!({ "action": "click", "x": 10, "y": 20, "intent": "click the name field" });
    let host = TestHost::new();
    let out = call(&host, click.clone(), ApprovalMode::Ask, &Target::Host).await;
    assert_eq!(host.approvals.lock().unwrap().len(), 1);
    assert!(out.text.contains("declined"), "{}", out.text);
    let host = TestHost::new();
    let out = call(&host, click, ApprovalMode::Unattended, &Target::Host).await;
    assert!(out.text.contains("may not make changes"), "{}", out.text);
}

/// R6.12: a domain the machine's proxy refused is put to the person on the card after the
/// agent's action, and the model is told what was decided.
#[tokio::test]
async fn a_blocked_domain_is_put_to_the_person_and_the_model_is_told() {
    use crate::chat::agents::machine::{ensure_network, set_machine};
    use crate::chat::machines::image::MachineImage;
    use crate::chat::machines::lifecycle::{fake::Fake, Manager};
    use crate::chat::machines::{MachineConfig, Machines};
    for answer in [
        ApprovalDecision::Once,
        ApprovalDecision::Always,
        ApprovalDecision::Deny,
    ] {
        let host = TestHost::new();
        *host.answer.lock().unwrap() = answer;
        let dir = host.dir.path();
        let agent = crate::chat::agents::Agent {
            id: "a1".into(),
            name: "Ana".into(),
            ..Default::default()
        };
        crate::chat::agents::save(dir, agent).unwrap();
        set_machine(dir, "a1", Some(MachineConfig::default())).unwrap();
        let (fake, machines, image) = (Fake::new(), Machines::default(), MachineImage::default());
        let m = Manager {
            runner: &fake,
            machines: &machines,
            image: &image,
            image_dir: dir.join("image"),
            net_root: dir.join("net"),
        };
        ensure_network(dir, &m, "a1", true);
        let live = machines
            .net
            .get("a1")
            .expect("a proxy for the running machine");
        assert!(live.blocked("example.com"));
        let notes = on_machine::blocked(&host, dir, &m, "a1").await;
        assert_eq!(*host.approvals.lock().unwrap(), ["machine__allow_domain"]);
        assert_eq!(
            *host.cards.lock().unwrap(),
            [json!({ "domain": "example.com" })]
        );
        let allowed = answer != ApprovalDecision::Deny;
        assert_eq!(
            notes,
            on_machine::note("example.com", allowed),
            "{answer:?}"
        );
        assert_eq!(live.decide("example.com").1, allowed, "{answer:?}");
        let listed = crate::chat::agents::find(dir, "a1")
            .unwrap()
            .machine
            .unwrap()
            .domains;
        assert_eq!(
            listed == ["example.com"],
            answer == ApprovalDecision::Always
        );
        if answer == ApprovalDecision::Deny {
            // Refused in this run: blocked again, never asked again.
            assert!(!live.blocked("example.com"));
            assert!(on_machine::blocked(&host, dir, &m, "a1").await.is_empty());
            assert_eq!(host.approvals.lock().unwrap().len(), 1);
        }
        machines.net.close("a1");
    }
    let failed = on_machine::with_notes(Err(ChatError::Invalid("x".into())), "note");
    assert_eq!(failed.unwrap_err().to_string(), "x note");
}
