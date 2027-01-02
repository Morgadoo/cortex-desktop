//! An agent's `computer` calls through the chat's tool path: they go to its machine, never to
//! the person's screen, and inside it only what sends, pays or says nothing asks (R6.4).

use super::test_calls::execute_with;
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

/// The agent of [`machine`] with its machine's network as given, and `conversation-1` its chat.
fn with_network(host: &TestHost, network: cortex_machines::egress::MachineNetwork) {
    let dir = host.dir.path();
    let agent = crate::chat::agents::Agent {
        id: "r64-test-agent-without-container".into(),
        name: "Ana".into(),
        ..Default::default()
    };
    let id = agent.id.clone();
    crate::chat::agents::save(dir, agent).unwrap();
    let config = crate::chat::machines::MachineConfig {
        network,
        ..Default::default()
    };
    crate::chat::agents::machine::set_machine(dir, &id, Some(config)).unwrap();
    let mut chat = crate::chat::store::Conversation::new("conversation-1".into(), None, None);
    chat.agent_id = Some(id);
    crate::chat::store::save_conversation(dir, &chat).unwrap();
}

/// A host whose agent's machine reaches no network.
fn offline() -> TestHost {
    let host = TestHost::new();
    with_network(&host, cortex_machines::egress::MachineNetwork::None);
    host
}

/// Runs one call on `target` in `mode`; the host declines any card.
async fn call(host: &TestHost, input: Value, mode: ApprovalMode, target: &Target) -> Outcome {
    execute_with(
        host,
        std::sync::Arc::new(Decisor::new()),
        &computer(),
        input,
        mode,
        "conversation-1",
        &SessionScope::global(),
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
    assert_eq!(gate_id("computer", &machine()), "machine");
    assert_eq!(gate_id("computer", &Target::Host), "computer");
    assert_eq!(gate_id("bash", &machine()), "bash");
}

#[tokio::test]
async fn a_machine_call_never_reaches_a_desktop_connector() {
    let host = TestHost::new();
    for connector in ["filesystem", "browser"] {
        let mut alias = computer();
        alias.connector_id = Some(connector.into());
        for mode in MODES {
            let scope = SessionScope::global();
            let decisor = std::sync::Arc::new(Decisor::new());
            let (input, target) = (json!({}), machine());
            let out =
                execute_with(&host, decisor, &alias, input, mode, "chat", &scope, &target).await;
            assert!(out.is_error);
            assert_eq!(out.text, crate::chat::machines::HOST_TOOLS_UNAVAILABLE);
        }
    }
    assert!(host.approvals.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_click_inside_a_machine_without_network_runs_there_without_a_card() {
    let click = json!({ "action": "click", "x": 10, "y": 20, "intent": "click the name field" });
    for mode in MODES {
        let host = offline();
        let out = call(&host, click.clone(), mode, &machine()).await;
        assert!(host.approvals.lock().unwrap().is_empty(), "{mode:?}");
        if mode == ApprovalMode::Plan {
            assert!(out.text.starts_with("Plan mode"), "{}", out.text);
        } else {
            assert!(reached_the_machine(&out), "{mode:?}: {}", out.text);
        }
    }
    // A screenshot goes there too.
    let host = offline();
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
            let host = offline();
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
    let host = offline();
    let marked = json!({ "action": "click", "x": 1, "y": 2, "intent": "submeter o formulário", "irreversible": true });
    let out = call(&host, marked, ApprovalMode::Ask, &machine()).await;
    assert_eq!(host.approvals.lock().unwrap().len(), 1);
    assert!(out.text.contains("declined"), "{}", out.text);
    // Approved, it runs inside the machine.
    let host = offline();
    *host.answer.lock().unwrap() = ApprovalDecision::Once;
    let submit = json!({ "action": "key", "keys": "Return", "intent": "submit the form" });
    let out = call(&host, submit, ApprovalMode::Ask, &machine()).await;
    assert_eq!(host.approvals.lock().unwrap().len(), 1);
    assert!(reached_the_machine(&out), "{}", out.text);
}

#[tokio::test]
async fn an_action_without_an_intent_asks_as_on_the_host() {
    let host = offline();
    let bare = json!({ "action": "click", "x": 1, "y": 2 });
    let out = call(&host, bare, ApprovalMode::Ask, &machine()).await;
    assert_eq!(host.approvals.lock().unwrap().len(), 1);
    assert!(out.text.contains("declined"), "{}", out.text);
}

/// Input on a machine with a network can act on a website, whatever the model says it does: the
/// chat needs the person's yes for that machine once. What says that it sends or pays, or says
/// nothing, asks each time besides.
#[tokio::test]
async fn input_on_a_networked_machine_needs_the_chats_yes() {
    let input = |intent: Option<&str>, text: &str| {
        let mut input = json!({ "action": "type", "text": text });
        if let Some(intent) = intent {
            input["intent"] = json!(intent);
        }
        input
    };
    let little = input(Some("type in the box"), "I accept the offer");
    let accurate = input(Some("submit the acceptance"), "I accept the offer");
    let none = input(None, "I accept the offer");
    let destructive = input(Some("type a command"), "rm -rf ~");
    for mode in [
        ApprovalMode::Auto,
        ApprovalMode::Ask,
        ApprovalMode::AcceptEdits,
    ] {
        let host = TestHost::new();
        with_network(&host, Default::default());
        let cards = || host.approvals.lock().unwrap().len();
        for (i, input) in [&little, &none, &accurate].into_iter().enumerate() {
            let out = call(&host, input.clone(), mode, &machine()).await;
            assert!(out.text.contains("declined"), "{mode:?}: {}", out.text);
            assert_eq!(cards(), i + 1, "{mode:?}");
        }
        assert!(crate::chat::grants::list(host.dir.path()).is_empty());
        *host.answer.lock().unwrap() = ApprovalDecision::Always;
        for _ in 0..2 {
            let out = call(&host, little.clone(), mode, &machine()).await;
            assert!(reached_the_machine(&out), "{mode:?}: {}", out.text);
        }
        assert_eq!(cards(), 4, "{mode:?}: one yes covers this machine");
        for (i, input) in [&none, &accurate, &destructive, &none]
            .into_iter()
            .enumerate()
        {
            let out = call(&host, input.clone(), mode, &machine()).await;
            assert!(reached_the_machine(&out), "{mode:?}: {}", out.text);
            assert_eq!(cards(), 5 + i, "{mode:?}: asks each time");
        }
        // Its own screen, read after each of those, asked for nothing. Anything else does, once.
        host.registry.record_outside("conversation-1", None);
        for _ in 0..2 {
            call(&host, little.clone(), mode, &machine()).await;
            assert_eq!(cards(), 9, "{mode:?}");
        }
        let kept: Vec<String> = crate::chat::grants::list(host.dir.path())
            .into_iter()
            .map(|g| g.tool)
            .collect();
        assert_eq!(kept, ["machine:r64-test-agent-without-container"]);
    }
}

/// The same in a routine that refuses and continues, by what its person switched on: neither
/// switch, "Allow changes" alone, "Send messages and act on websites" alone, both. `R` reaches the
/// machine.
#[tokio::test]
async fn a_routines_action_in_a_networked_machine_needs_its_own_switch() {
    let action = |intent: &str| json!({ "action": "click", "x": 1, "y": 2, "intent": intent });
    let mut marked = action("click the button");
    marked["irreversible"] = json!(true);
    let mut wrong = Vec::new();
    for (what, input, read, expected) in [
        ("ordinary", action("click the name field"), None, "NNRR"),
        (
            "says that it sends",
            action("send the message"),
            None,
            "NNRR",
        ),
        ("says that it pays", action("buy the ticket"), None, "NNNN"),
        (
            "says nothing",
            json!({ "action": "click", "x": 1, "y": 2 }),
            None,
            "NNNN",
        ),
        ("marked irreversible", marked, None, "NNNN"),
        (
            "says that it sends, and types a destructive command",
            json!({ "action": "type", "text": "rm -rf ~", "intent": "send the command" }),
            None,
            "NNNN",
        ),
        (
            "ordinary, after its own screen",
            action("click the name field"),
            Some(Some("machine:r64-test-agent-without-container")),
            "NNRR",
        ),
        (
            "ordinary, after content from somewhere else",
            action("click the name field"),
            Some(None),
            "NNNN",
        ),
    ] {
        let mut row = String::new();
        for (changes, sends) in [(false, false), (true, false), (false, true), (true, true)] {
            let host = TestHost::new();
            with_network(&host, Default::default());
            let dir = host.dir.path();
            let task: crate::chat::tasks::Task = serde_json::from_value(json!({
                "id": "t1", "title": "Work", "prompt": "Do the work",
                "frequency": { "kind": "daily", "time": "08:00" },
                "allowChanges": changes, "actOutside": sends,
                "createdAt": "2026-12-23T08:00:00Z",
            }))
            .unwrap();
            crate::chat::tasks::save(dir, task).unwrap();
            let mut chat = crate::chat::store::load_conversation(dir, "conversation-1").unwrap();
            chat.task_id = Some("t1".into());
            crate::chat::store::save_conversation(dir, &chat).unwrap();
            if let Some(place) = read {
                host.registry.record_outside("conversation-1", place);
            }
            let mode = match changes {
                true => ApprovalMode::Autonomous,
                false => ApprovalMode::Unattended,
            };
            let out = call(&host, input.clone(), mode, &machine()).await;
            assert!(host.approvals.lock().unwrap().is_empty());
            row.push(if reached_the_machine(&out) { 'R' } else { 'N' });
        }
        if row != expected {
            wrong.push(format!("{what}: the table says {expected}, the app {row}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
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
    assert!(out.text.contains("nobody is watching"), "{}", out.text);
    assert!(host.approvals.lock().unwrap().is_empty());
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
            install: "test".into(),
        };
        ensure_network(dir, &m, "a1", true);
        let live = machines
            .net
            .get("a1")
            .expect("a proxy for the running machine");
        assert!(live.blocked("example.com"));
        let notes = on_machine::blocked(&host, dir, &m, &asks("a1", false)).await;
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
            assert!(on_machine::blocked(&host, dir, &m, &asks("a1", false))
                .await
                .is_empty());
            assert_eq!(host.approvals.lock().unwrap().len(), 1);
        }
        machines.net.close("a1");
    }
    let failed = on_machine::with_notes(Err(ChatError::Invalid("x".into())), "note");
    assert_eq!(failed.unwrap_err().to_string(), "x note");
}

/// Who `blocked` asks for: agent `agent`'s chat `c1`.
fn asks(agent: &str, nobody: bool) -> on_machine::Asks<'_> {
    on_machine::Asks {
        agent,
        conversation: "c1",
        nobody,
    }
}

/// A host with agent `a1` and its running machine's proxy, for the domain asks.
fn machine_host(
    config: crate::chat::machines::MachineConfig,
) -> (
    TestHost,
    crate::chat::machines::lifecycle::fake::Fake,
    crate::chat::machines::Machines,
    crate::chat::machines::image::MachineImage,
) {
    use crate::chat::agents::machine::set_machine;
    let host = TestHost::new();
    let dir = host.dir.path();
    let agent = crate::chat::agents::Agent {
        id: "a1".into(),
        name: "Ana".into(),
        ..Default::default()
    };
    crate::chat::agents::save(dir, agent).unwrap();
    set_machine(dir, "a1", Some(config)).unwrap();
    (
        host,
        crate::chat::machines::lifecycle::fake::Fake::new(),
        crate::chat::machines::Machines::default(),
        crate::chat::machines::image::MachineImage::default(),
    )
}

/// Change `agent-computer-ux`: three sites refused at once are one card, and its answer holds
/// for all three.
#[tokio::test]
async fn sites_blocked_together_are_one_card() {
    use crate::chat::machines::lifecycle::Manager;
    let (host, fake, machines, image) = machine_host(Default::default());
    *host.answer.lock().unwrap() = ApprovalDecision::Once;
    let dir = host.dir.path();
    let m = Manager {
        runner: &fake,
        machines: &machines,
        image: &image,
        image_dir: dir.join("image"),
        net_root: dir.join("net"),
        install: "test".into(),
    };
    crate::chat::agents::machine::ensure_network(dir, &m, "a1", true);
    let live = machines.net.get("a1").unwrap();
    for d in ["a.example", "b.example", "c.example"] {
        assert!(live.blocked(d));
    }
    *host.card_takes.lock().unwrap() = std::time::Duration::from_millis(200);
    let call = cortex_tools::progress::Progress::default();
    let notes = call
        .of(on_machine::blocked(&host, dir, &m, &asks("a1", false)))
        .await;
    assert!(call.took().waited.as_millis() >= 200, "the card is a wait");
    assert_eq!(host.approvals.lock().unwrap().len(), 1, "one card");
    assert_eq!(
        host.cards.lock().unwrap()[0],
        json!({ "domain": "a.example", "domains": ["a.example", "b.example", "c.example"] })
    );
    for d in ["a.example", "b.example", "c.example"] {
        assert!(live.decide(d).1, "{d} allowed for this run");
        assert!(notes.contains(&on_machine::note(d, true)));
    }
    machines.net.close("a1");
}

/// Change `agent-computer-ux`: a run with nobody to answer never waits on the card; the site is
/// refused for the run and noted for its report. With the agent's switch on and a schedule
/// that pauses, it waits as a chat does.
#[tokio::test]
async fn a_run_with_nobody_skips_a_blocked_site() {
    use crate::chat::machines::lifecycle::Manager;
    let (host, fake, machines, image) = machine_host(Default::default());
    *host.answer.lock().unwrap() = ApprovalDecision::Once;
    let dir = host.dir.path();
    let m = Manager {
        runner: &fake,
        machines: &machines,
        image: &image,
        image_dir: dir.join("image"),
        net_root: dir.join("net"),
        install: "test".into(),
    };
    crate::chat::agents::machine::ensure_network(dir, &m, "a1", true);
    let live = machines.net.get("a1").unwrap();
    assert!(live.blocked("unknown.example"));
    let notes = on_machine::blocked(&host, dir, &m, &asks("a1", true)).await;
    assert!(
        host.approvals.lock().unwrap().is_empty(),
        "nobody was asked"
    );
    assert_eq!(notes, on_machine::skipped("unknown.example"));
    assert!(!live.decide("unknown.example").1);
    assert!(
        !live.blocked("unknown.example"),
        "not asked again in this run"
    );
    assert_eq!(machines.net.take_skipped("c1"), ["unknown.example"]);
    assert!(machines.net.take_skipped("c1").is_empty(), "taken once");
    machines.net.close("a1");
    // The page still lists it after the machine stopped, until it is approved.
    assert_eq!(machines.net.seen("a1").blocked, ["unknown.example"]);
    machines.net.forget_blocked("a1", "unknown.example");
    assert!(machines.net.seen("a1").blocked.is_empty());

    // The switch on and a schedule that pauses: the run waits on the card.
    let config = crate::chat::machines::MachineConfig {
        wait_for_sites: true,
        ..Default::default()
    };
    let (host, fake, machines, image) = machine_host(config);
    let dir = host.dir.path();
    let m = Manager {
        runner: &fake,
        machines: &machines,
        image: &image,
        image_dir: dir.join("image"),
        net_root: dir.join("net"),
        install: "test".into(),
    };
    let runs = host
        .state
        .part::<crate::chat::scheduled_runs::ScheduledRuns>();
    assert!(runs.begin(crate::chat::scheduled_runs::ScheduledRun {
        task_id: "t1".into(),
        title: "Brief".into(),
        wait: Some(std::time::Duration::from_secs(60)),
        keep_awake: false,
    }));
    runs.attach("t1", "c1");
    crate::chat::agents::machine::ensure_network(dir, &m, "a1", true);
    let live = machines.net.get("a1").unwrap();
    assert!(live.blocked("unknown.example"));
    on_machine::blocked(&host, dir, &m, &asks("a1", true)).await;
    assert_eq!(
        host.approvals.lock().unwrap().len(),
        1,
        "it waited on the card"
    );
    assert!(machines.net.take_skipped("c1").is_empty());
    machines.net.close("a1");
}
