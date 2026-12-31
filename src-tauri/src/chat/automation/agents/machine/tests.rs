//! Tests of an agent's machine from the agent's side, with the fake Podman of the toolkit's
//! tests: the field survives the editor, refusals name agents, and deleting the agent removes
//! the machine.

use super::*;
use crate::chat::machines::image::MachineImage;
use crate::chat::machines::lifecycle::fake::Fake;
use crate::chat::machines::Machines;
use cortex_machines::egress::MachineNetwork;

fn add(dir: &Path, id: &str, name: &str) {
    super::super::save(
        dir,
        Agent {
            id: id.into(),
            name: name.into(),
            created_at: chrono::Utc::now(),
            ..Default::default()
        },
    )
    .unwrap();
}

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
            image_dir: self.dir.path().join("image"),
            net_root: self.dir.path().join("net"),
            install: "test".into(),
        }
    }
}

#[tokio::test]
async fn the_editor_does_not_erase_the_machine() {
    let s = Setup::new(Fake::new());
    let dir = s.dir.path();
    add(dir, "a1", "Ana");
    assert_eq!(
        create(dir, &s.manager(), "a1", &mut |_| {}).await.unwrap(),
        MachineState::Stopped
    );
    assert_eq!(
        find(dir, "a1").unwrap().machine,
        Some(MachineConfig::default())
    );
    // The editor sends the agent without the field: it is kept.
    let mut edited = find(dir, "a1").unwrap();
    edited.machine = None;
    edited.description = "Reads the news".into();
    super::super::save(dir, edited).unwrap();
    let saved = find(dir, "a1").unwrap();
    assert_eq!(saved.description, "Reads the news");
    assert_eq!(saved.machine, Some(MachineConfig::default()));
    // Nor can the editor give a new agent a machine.
    super::super::save(
        dir,
        Agent {
            id: "b2".into(),
            name: "Bruno".into(),
            machine: Some(MachineConfig {
                network: MachineNetwork::Open,
                domains: vec!["example.com".into()],
                ..Default::default()
            }),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(find(dir, "b2").unwrap().machine, None);
    // The network setting is the machine commands'.
    let m = s.manager();
    set_network(dir, &m, "a1", MachineNetwork::Open).unwrap();
    assert_eq!(
        find(dir, "a1").unwrap().machine.unwrap().network,
        MachineNetwork::Open
    );
    assert!(
        set_network(dir, &m, "b2", MachineNetwork::Open).is_err(),
        "no machine, no setting"
    );
}

#[tokio::test]
async fn the_list_takes_written_domains_and_refuses_addresses() {
    let s = Setup::new(Fake::new());
    let dir = s.dir.path();
    let m = s.manager();
    add(dir, "a1", "Ana");
    create(dir, &m, "a1", &mut |_| {}).await.unwrap();
    let change = |raw: &str, action| domain(dir, &m, "a1", raw, action).unwrap();
    let done = |d: &str| DomainChange::Done { domain: d.into() };
    // A new machine reaches approved domains only, and has none.
    let view = network_view(dir, &m, "a1").unwrap();
    assert_eq!(
        (view.mode, view.domains.len()),
        (MachineNetwork::Approved, 0)
    );
    assert_eq!(
        change("https://DuckDuckGo.com/?q=x", DomainAction::Add),
        done("duckduckgo.com")
    );
    assert_eq!(
        change("*.duckduckgo.com", DomainAction::Add),
        done("*.duckduckgo.com")
    );
    assert_eq!(
        change("bücher.de", DomainAction::Add),
        done("xn--bcher-kva.de")
    );
    assert_eq!(
        change("127.0.0.1", DomainAction::Add),
        DomainChange::Refused {
            reason: allowlist::EntryError::Address
        }
    );
    assert_eq!(
        change("*.com", DomainAction::Add),
        DomainChange::Refused {
            reason: allowlist::EntryError::TooBroad
        }
    );
    assert_eq!(
        network_view(dir, &m, "a1").unwrap().domains,
        ["duckduckgo.com", "*.duckduckgo.com", "xn--bcher-kva.de"]
    );
    assert_eq!(
        change("duckduckgo.com", DomainAction::Remove),
        done("duckduckgo.com")
    );
    assert_eq!(network_view(dir, &m, "a1").unwrap().domains.len(), 2);
    // Once needs a running proxy, and one host, not a wildcard.
    assert!(domain(dir, &m, "a1", "example.com", DomainAction::Once).is_err());
    assert_eq!(
        change("*.example.com", DomainAction::Once),
        DomainChange::Refused {
            reason: allowlist::EntryError::Invalid
        }
    );
}

#[tokio::test]
async fn a_refusal_names_the_agents() {
    let s = Setup::new(Fake::new());
    let dir = s.dir.path();
    for (id, name) in [("a", "Ana"), ("b", "Bruno"), ("c", "Carla")] {
        add(dir, id, name);
        create(dir, &s.manager(), id, &mut |_| {}).await.unwrap();
    }
    for id in ["a", "b"] {
        start(dir, &s.manager(), id, &mut |_| {}).await.unwrap();
    }
    assert_eq!(
        start(dir, &s.manager(), "c", &mut |_| {}).await.unwrap(),
        MachineStart::Refused {
            running: vec!["Ana".into(), "Bruno".into()]
        }
    );
    // A machine whose agent is gone goes by its container's name.
    assert_eq!(
        names(dir, &s.manager(), &["gone".to_string()]),
        ["cortex-agent-test-gone".to_string()]
    );
}

#[tokio::test]
async fn deleting_the_agent_destroys_its_machine() {
    let s = Setup::new(Fake::new());
    let dir = s.dir.path();
    add(dir, "a1", "Ana");
    create(dir, &s.manager(), "a1", &mut |_| {}).await.unwrap();
    start(dir, &s.manager(), "a1", &mut |_| {}).await.unwrap();
    assert!(s.fake.container("cortex-agent-test-a1").is_some());

    let left = delete_with_machine(dir, &s.manager(), "a1", false)
        .await
        .unwrap();
    assert!(left.is_empty());
    assert!(s.fake.containers.lock().unwrap().is_empty());
    assert!(s.fake.volumes.lock().unwrap().is_empty());
}

#[tokio::test]
async fn an_agent_without_a_machine_is_deleted_without_asking_podman() {
    let s = Setup::new(Fake::new());
    let dir = s.dir.path();
    add(dir, "a1", "Ana");
    delete_with_machine(dir, &s.manager(), "a1", false)
        .await
        .unwrap();
    assert!(find(dir, "a1").is_none());
    assert!(s.fake.calls().is_empty());
}

#[tokio::test]
async fn destroying_leaves_the_agent_without_a_machine() {
    let s = Setup::new(Fake::new());
    let dir = s.dir.path();
    add(dir, "a1", "Ana");
    create(dir, &s.manager(), "a1", &mut |_| {}).await.unwrap();
    assert_eq!(
        destroy(dir, &s.manager(), "a1").await.unwrap(),
        MachineState::None
    );
    assert_eq!(find(dir, "a1").unwrap().machine, None);
    assert_eq!(
        status(dir, &s.manager(), "a1").await.unwrap(),
        MachineState::None
    );
    // Without Podman, a machine cannot be made and the agent is left without one.
    let s = Setup::new(Fake {
        reachable: false,
        ..Fake::new()
    });
    let dir = s.dir.path();
    add(dir, "a1", "Ana");
    assert_eq!(
        create(dir, &s.manager(), "a1", &mut |_| {}).await.unwrap(),
        MachineState::Unavailable
    );
    assert_eq!(find(dir, "a1").unwrap().machine, None);
}

/// The page asks for the machine's state all the time, and the model may go on: neither gives a
/// machine whose stop failed its way out again.
#[tokio::test]
async fn a_machine_whose_stop_failed_gets_no_new_proxy() {
    use crate::chat::machines::control;
    let s = Setup::new(Fake::new());
    let (dir, m) = (s.dir.path(), s.manager());
    add(dir, "a1", "Ana");
    create(dir, &m, "a1", &mut |_| {}).await.unwrap();
    start(dir, &m, "a1", &mut |_| {}).await.unwrap();
    assert!(s.machines.net.get("a1").is_some());
    *s.fake.broken.lock().unwrap() = vec!["stop"];
    let state = stop(dir, &m, "a1").await.unwrap();
    assert!(matches!(state, MachineState::Error { .. }));
    assert_eq!(status(dir, &m, "a1").await.unwrap(), MachineState::Running);
    ensure_network(dir, &m, "a1", true);
    assert!(s.machines.net.get("a1").is_none());
    // The person lets the agent go on.
    let resume = Some(control::ControlRequest::Resume);
    control::request(&s.machines, "a1", resume);
    ensure_network(dir, &m, "a1", true);
    assert!(s.machines.net.get("a1").is_some());
}

/// While a stop waits its turn, neither a button nor the page's look at the state opens a way
/// out for the machine that still runs.
#[tokio::test]
async fn a_machine_that_is_being_stopped_gets_no_new_proxy() {
    use crate::chat::machines::control::{self, ControlRequest::*};
    let s = Setup::new(Fake::new());
    let (dir, m) = (s.dir.path(), s.manager());
    add(dir, "a1", "Ana");
    create(dir, &m, "a1", &mut |_| {}).await.unwrap();
    start(dir, &m, "a1", &mut |_| {}).await.unwrap();
    let held = s.machines.changing.lock().await;
    let stopping = stop(dir, &m, "a1");
    tokio::pin!(stopping);
    assert!(futures::poll!(&mut stopping).is_pending());
    for asked in [Resume, Take, GiveBack] {
        control::request(&s.machines, "a1", Some(asked));
        assert_eq!(status(dir, &m, "a1").await.unwrap(), MachineState::Running);
        ensure_network(dir, &m, "a1", true);
        assert!(s.machines.net.get("a1").is_none(), "{asked:?}");
    }
    drop(held);
    assert_eq!(stopping.await.unwrap(), MachineState::Stopped);
}

/// A start that waits for a removal finds that the agent has no machine any more.
#[tokio::test]
async fn a_start_that_waited_for_a_removal_makes_nothing() {
    let s = Setup::new(Fake::new());
    let (dir, m) = (s.dir.path(), s.manager());
    add(dir, "a1", "Ana");
    create(dir, &m, "a1", &mut |_| {}).await.unwrap();
    for by_agent in [false, true] {
        let held = s.machines.changing.lock().await;
        let removing = destroy(dir, &m, "a1");
        tokio::pin!(removing);
        assert!(futures::poll!(&mut removing).is_pending());
        let mut events = |_| {};
        let starting = start_as(dir, &m, "a1", &mut events, by_agent);
        tokio::pin!(starting);
        // The person's waits for its turn; the agent's is refused on arrival.
        let early = futures::poll!(&mut starting);
        assert_eq!(early.is_ready(), by_agent);
        drop(held);
        let (removed, started) = match early {
            std::task::Poll::Ready(started) => (removing.await, started),
            std::task::Poll::Pending => tokio::join!(removing, starting),
        };
        assert_eq!(removed.unwrap(), MachineState::None);
        let failed = matches!(
            started.unwrap(),
            MachineStart::Done {
                state: MachineState::Error { .. }
            }
        );
        assert!(failed, "{by_agent}");
        assert!(s.fake.containers.lock().unwrap().is_empty(), "{by_agent}");
        assert_eq!(find(dir, "a1").unwrap().machine, None);
        create(dir, &m, "a1", &mut |_| {}).await.unwrap();
    }
}

/// The agent asks to start its machine before the person's stop, while it is under way, and after
/// the start began to wait: the machine stays stopped. Asked for after the stop is over, it starts.
#[tokio::test]
async fn a_start_that_waited_for_a_stop_leaves_the_machine_stopped() {
    let s = Setup::new(Fake::new());
    let (dir, m) = (s.dir.path(), s.manager());
    add(dir, "a1", "Ana");
    create(dir, &m, "a1", &mut |_| {}).await.unwrap();
    let running = MachineStart::Done {
        state: MachineState::Running,
    };
    for start_first in [true, false] {
        // From stopped, each time after the first.
        let begun = start_as(dir, &m, "a1", &mut |_| {}, true).await.unwrap();
        assert_eq!(begun, running, "{start_first}");
        let starts = s.fake.calls_to("start").len();
        let held = s.machines.changing.lock().await;
        let mut events = |_| {};
        let starting = start_as(dir, &m, "a1", &mut events, true);
        let stopping = stop(dir, &m, "a1");
        tokio::pin!(starting, stopping);
        let started = if start_first {
            assert!(futures::poll!(&mut starting).is_pending());
            assert!(futures::poll!(&mut stopping).is_pending());
            drop(held);
            let (started, stopped) = tokio::join!(starting, stopping);
            assert_eq!(stopped.unwrap(), MachineState::Stopped);
            started
        } else {
            assert!(futures::poll!(&mut stopping).is_pending());
            let early = futures::poll!(&mut starting);
            drop(held);
            assert_eq!(stopping.await.unwrap(), MachineState::Stopped);
            match early {
                std::task::Poll::Ready(started) => started,
                std::task::Poll::Pending => starting.await,
            }
        };
        let refused = matches!(
            started.unwrap(),
            MachineStart::Done {
                state: MachineState::Error { .. }
            }
        );
        assert!(refused, "{start_first}");
        assert_eq!(s.fake.calls_to("start").len(), starts, "{start_first}");
        assert_eq!(status(dir, &m, "a1").await.unwrap(), MachineState::Stopped);
    }
    // A whole stop between the start's arrival and its turn.
    let held = s.machines.changing.lock().await;
    let mut events = |_| {};
    let starting = start_as(dir, &m, "a1", &mut events, true);
    tokio::pin!(starting);
    assert!(futures::poll!(&mut starting).is_pending());
    s.machines.controls.ending("a1").done();
    drop(held);
    assert_ne!(starting.await.unwrap(), running);
    assert_eq!(status(dir, &m, "a1").await.unwrap(), MachineState::Stopped);
}
