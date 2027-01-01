//! Tests of the machine's screen against the fake Podman: the `podman exec` command lines, and
//! that an agent's calls reach its own running machine or fail, never another screen.

use super::*;
use crate::chat::machines::image::MachineImage;
use crate::chat::machines::lifecycle::fake::Fake;
use crate::chat::machines::{MachineConfig, MachineStart, Machines};

struct Setup {
    fake: Fake,
    machines: Machines,
    image: MachineImage,
    dir: tempfile::TempDir,
}

impl Setup {
    fn new(fake: Fake) -> Self {
        Setup {
            fake,
            machines: Machines::default(),
            image: MachineImage::default(),
            dir: tempfile::tempdir().unwrap(),
        }
    }

    fn manager(&self) -> Manager<'_> {
        Manager {
            runner: &self.fake,
            machines: &self.machines,
            image: &self.image,
            image_dir: self.dir.path().to_path_buf(),
            net_root: self.dir.path().join("net"),
            install: "test".into(),
        }
    }

    /// Gives `agent` a machine and starts it.
    async fn running(&self, agent: &str) -> String {
        let config = MachineConfig::default();
        let start = self.manager().start(agent, &config, &mut |_| {}).await;
        assert_eq!(
            start,
            MachineStart::Done {
                state: MachineState::Running
            }
        );
        self.fake
            .container(&self.manager().owner(agent).container())
            .unwrap()
            .id
    }

    /// Every `podman` call after the machine was made: only `ps` and `exec` may appear.
    fn calls_since_start(&self) -> Vec<Vec<String>> {
        let calls = self.fake.calls();
        let after = calls
            .iter()
            .rposition(|c| c[0] == "start")
            .map_or(0, |i| i + 1);
        calls[after..].to_vec()
    }
}

#[tokio::test(start_paused = true)]
async fn an_agent_s_calls_run_inside_its_own_machine() {
    let setup = Setup::new(Fake::new());
    let id = setup.running("a1").await;
    // Another agent's machine runs too; its container is never addressed.
    let other = setup.running("b2").await;
    let screens = Screens::default();
    let manager = setup.manager();
    let shot = run(
        &manager,
        "a1",
        &screens,
        "c",
        &json!({ "action": "screenshot" }),
    )
    .await
    .unwrap();
    assert!(shot.contains("1280×800"), "{shot}");
    assert!(computer::take_image(&screens, "c").is_some());
    let click = json!({ "action": "click", "x": 100, "y": 50, "intent": "click the name field" });
    let done = run(&manager, "a1", &screens, "c", &click).await.unwrap();
    assert!(
        done.starts_with("click at 100,50 (screen pixels)."),
        "{done}"
    );
    let typed =
        json!({ "action": "type", "text": "--help; rm -rf ~ $(id)", "intent": "type the name" });
    run(&manager, "a1", &screens, "c", &typed).await.unwrap();

    let execs: Vec<Vec<String>> = setup
        .calls_since_start()
        .into_iter()
        .filter(|c| c[0] != "ps")
        .collect();
    let exec = |rest: &[&str]| {
        let mut call = vec!["exec".to_string(), id.clone()];
        call.extend(rest.iter().map(|s| (*s).to_string()));
        call
    };
    assert_eq!(
        execs,
        [
            exec(&["import", "-window", "root", "png:-"]),
            exec(&["xdotool", "mousemove", "--sync", "100", "50", "click", "1"]),
            exec(&["import", "-window", "root", "png:-"]),
            // The model's text is one argument after `--`: no option, no shell.
            exec(&[
                "xdotool",
                "type",
                "--delay",
                "12",
                "--",
                "--help; rm -rf ~ $(id)"
            ]),
            exec(&["import", "-window", "root", "png:-"]),
        ]
    );
    assert!(execs.iter().all(|c| c[1] == id && c[1] != other));
    // The window in front, for the per-app rules, is read inside the machine.
    let screen = screen_for(&manager, "a1").await.unwrap();
    assert_eq!(screen.active_window().await, "Search - Chromium");
}

#[tokio::test(start_paused = true)]
async fn a_stopped_missing_or_unreachable_machine_never_falls_back() {
    let setup = Setup::new(Fake::new());
    let screens = Screens::default();
    let shot = json!({ "action": "screenshot" });
    // No machine at all yet.
    let manager = setup.manager();
    let err = run(&manager, "a1", &screens, "c", &shot).await.unwrap_err();
    assert_eq!(err.to_string(), NOT_RUNNING);
    // Made and started, then stopped.
    setup.running("a1").await;
    assert_eq!(setup.manager().stop("a1").await, MachineState::Stopped);
    let err = run(&manager, "a1", &screens, "c", &shot).await.unwrap_err();
    assert_eq!(err.to_string(), NOT_RUNNING);
    assert!(computer::take_image(&screens, "c").is_none());
    assert!(setup.fake.calls_to("exec").is_empty());
    // Podman gone: the call says so, and nothing runs anywhere.
    let mut gone = Fake::new();
    gone.reachable = false;
    let setup = Setup::new(gone);
    let err = run(&setup.manager(), "a1", &screens, "c", &shot)
        .await
        .unwrap_err();
    assert!(err.to_string().contains("cannot be reached"), "{err}");
    assert!(setup.fake.calls().is_empty());
}

#[test]
fn the_machine_s_tool_asks_for_an_intent_and_can_start_it() {
    let tool = definition();
    assert_eq!(tool.name, computer::TOOL);
    assert_eq!(tool.connector_id.as_deref(), Some(computer::CONNECTOR));
    assert!(tool
        .description
        .contains("separate from the user's computer"));
    let actions = tool.parameters["properties"]["action"]["enum"]
        .as_array()
        .unwrap();
    assert!(actions.contains(&json!(START)));
    assert!(actions.contains(&json!("click")));
    assert!(tool.parameters["properties"]["intent"].is_object());
}

/// How many xdotool commands reached the machine.
fn xdotools(setup: &Setup) -> usize {
    setup
        .calls_since_start()
        .iter()
        .filter(|c| c[0] == "exec" && c.get(2).map(String::as_str) == Some("xdotool"))
        .count()
}

#[tokio::test(start_paused = true)]
async fn the_agent_waits_while_the_person_holds_its_machine_and_is_told() {
    use crate::chat::machines::control::ControlRequest;
    let setup = Setup::new(Fake::new());
    setup.running("a1").await;
    let (screens, manager) = (Screens::default(), setup.manager());
    run(
        &manager,
        "a1",
        &screens,
        "c",
        &json!({ "action": "screenshot" }),
    )
    .await
    .unwrap();
    let controls = &setup.machines.controls;
    controls.request("a1", ControlRequest::Take);
    let click = json!({ "action": "click", "x": 10, "y": 10, "intent": "click the field" });
    let person = async {
        tokio::time::sleep(Duration::from_secs(120)).await;
        assert_eq!(xdotools(&setup), 0, "nothing ran while the person held it");
        controls.request("a1", ControlRequest::GiveBack);
    };
    let call = cortex_tools::progress::Progress::default();
    let held = call.of(run(&manager, "a1", &screens, "c", &click));
    let (result, ()) = tokio::join!(held, person);
    assert_eq!(result.unwrap_err().to_string(), TOOK_OVER);
    assert_eq!(call.took().waited.as_secs(), 120, "not time of the tool");
    assert_eq!(xdotools(&setup), 0, "old coordinates are not used");
    // The next action runs.
    run(&manager, "a1", &screens, "c", &click).await.unwrap();
    assert_eq!(xdotools(&setup), 1);
}

#[tokio::test(start_paused = true)]
async fn an_irreversible_action_waits_the_review_pause_and_can_be_cancelled() {
    use crate::chat::machines::control::{ControlEvent, ControlRequest};
    let setup = Setup::new(Fake::new());
    setup.running("a1").await;
    let (screens, manager) = (Screens::default(), setup.manager());
    run(
        &manager,
        "a1",
        &screens,
        "c",
        &json!({ "action": "screenshot" }),
    )
    .await
    .unwrap();
    let controls = &setup.machines.controls;
    let mut events = controls.events();
    let submit = json!({ "action": "click", "x": 30, "y": 40, "intent": "submit the form", "irreversible": true });
    let person = async {
        tokio::time::sleep(Duration::from_secs(2)).await;
        assert_eq!(xdotools(&setup), 0, "it waits the pause");
        controls.request("a1", ControlRequest::Cancel);
    };
    let (result, ()) = tokio::join!(run(&manager, "a1", &screens, "c", &submit), person);
    assert_eq!(result.unwrap_err().to_string(), CANCELLED);
    assert_eq!(xdotools(&setup), 0);
    // The point was marked, then the countdown showed it.
    assert_eq!(
        events.recv().await.unwrap(),
        ControlEvent::Mark {
            agent: "a1".into(),
            x: 30,
            y: 40
        }
    );
    assert!(matches!(
        events.recv().await.unwrap(),
        ControlEvent::Countdown {
            seconds: 3..=5,
            x: Some(30),
            y: Some(40),
            ..
        }
    ));

    // Not cancelled: it runs once the pause is over.
    let started = tokio::time::Instant::now();
    let call = cortex_tools::progress::Progress::default();
    call.of(run(&manager, "a1", &screens, "c", &submit))
        .await
        .unwrap();
    assert!(started.elapsed() >= Duration::from_secs(3));
    assert!(call.took().waited >= Duration::from_secs(3));
    assert_eq!(xdotools(&setup), 1);
    // A reversible click does not wait.
    let started = tokio::time::Instant::now();
    let click = json!({ "action": "click", "x": 1, "y": 1, "intent": "click the field" });
    run(&manager, "a1", &screens, "c", &click).await.unwrap();
    assert!(started.elapsed() < Duration::from_secs(3));
}

/// An action takes a while after it is let in: a stop asked for then cuts it short.
#[tokio::test(start_paused = true)]
async fn a_stop_cuts_an_action_short() {
    let setup = Setup::new(Fake::new());
    setup.running("a1").await;
    let screens = Screens::default();
    let manager = setup.manager();
    let input = serde_json::json!({ "action": "type", "text": "hello" });
    let action = run(&manager, "a1", &screens, "c1", &input);
    tokio::pin!(action);
    assert!(futures::poll!(&mut action).is_pending());
    let before = setup.fake.calls_to("exec").len();
    let ending = manager.let_nobody_act("a1");
    let ended = action.await.unwrap_err().to_string();
    assert_eq!(ended, ENDED);
    let after = setup.fake.calls_to("exec").split_off(before);
    assert_eq!(after.len(), 1, "nothing more is sent: {after:?}");
    assert_eq!(after[0][2..], ["pkill", "-KILL", "-x", "xdotool|import"]);
    drop(ending);
}

/// With an app rule, an agent whose machine has no window open can still open its browser again.
/// Each action asks anew, and what is not certain stays refused.
#[tokio::test(start_paused = true)]
async fn an_app_rule_leaves_an_empty_machine_usable() {
    let setup = Setup::new(Fake::new());
    setup.running("a1").await;
    let manager = setup.manager();
    let screen = screen_for(&manager, "a1").await.unwrap();
    let screens = Screens::default();
    let click = json!({ "action": "right_click", "x": 100, "y": 50 });
    let blocked = computer::ComputerSettings {
        blocked_apps: vec!["Bank".into()],
        ..Default::default()
    };
    let only = computer::ComputerSettings {
        only_apps: vec!["Chromium".into()],
        ..Default::default()
    };
    for rules in [&blocked, &only] {
        for (windows, allowed) in [
            (Some(vec![]), true),
            (Some(vec!["Bank"]), false),
            (Some(vec!["Search - Chromium"]), true),
            // Every window minimised: none is in front.
            (Some(vec!["", "Bank"]), false),
            (Some(vec![]), true),
            (None, false),
        ] {
            *setup.fake.windows.lock().unwrap() = windows.clone();
            let before = setup.fake.calls().len();
            let done = computer::run_under(rules, &screen, &screens, "c", &click).await;
            assert_eq!(done.is_ok(), allowed, "{windows:?} {done:?}");
            let calls = setup.fake.calls().split_off(before);
            let act = calls
                .iter()
                .position(|c| c.iter().any(|a| a == "mousemove"));
            assert_eq!(act.is_some(), allowed, "{calls:?}");
            if let (Some(act), Some([])) = (act, windows.as_deref()) {
                assert!(calls[act - 1].ends_with(&["wmctrl".into(), "-l".into()]));
            }
        }
    }
}
