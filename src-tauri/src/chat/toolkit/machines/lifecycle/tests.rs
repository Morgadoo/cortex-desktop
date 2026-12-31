//! Tests of the machine manager against a fake Podman that keeps containers and volumes as the
//! real one would: the command lines, the limit of two, network off by default, the labels, and
//! finding the machines again after a restart.

use super::fake::Fake;
use super::*;
use cortex_machines::policy::{Change, Control};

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
}

fn strings(args: Vec<OsString>) -> Vec<String> {
    args.into_iter()
        .map(|a| a.to_string_lossy().into_owned())
        .collect()
}

const OFF: MachineConfig = MachineConfig {
    network: MachineNetwork::None,
    domains: Vec::new(),
    restore: cortex_machines::snapshots::RestoreSettings::DEFAULT,
    wait_for_sites: false,
};
const ON: MachineConfig = MachineConfig {
    network: MachineNetwork::Approved,
    domains: Vec::new(),
    restore: cortex_machines::snapshots::RestoreSettings::DEFAULT,
    wait_for_sites: false,
};

const A1: Owner<'static> = Owner {
    install: "test",
    agent: "a1",
};

#[test]
fn the_create_command_line_is_locked_down_and_labelled() {
    let tag = "localhost/cortex-desktop:0123456789ab";
    assert_eq!(
        strings(create_args(A1, &OFF, tag, Path::new("/n/a1"))),
        [
            "create",
            "--pull=never",
            "--name",
            "cortex-agent-test-a1",
            "--hostname",
            "cortex-machine",
            "--label",
            "cortex.machine.install=test",
            "--label",
            "cortex.machine.agent=a1",
            "--label",
            "cortex.machine.network=off",
            "--label",
            "cortex.machine.image=localhost/cortex-desktop:0123456789ab",
            "--userns=keep-id",
            "--cap-drop=all",
            "--cap-add=SYS_CHROOT",
            "--security-opt",
            "no-new-privileges",
            "--pids-limit",
            "2048",
            "--shm-size",
            "1g",
            "--network",
            "none",
            "--volume",
            "cortex-agent-test-a1-home:/home/agent",
            "localhost/cortex-desktop:0123456789ab",
        ]
    );
    // With approved domains or open internet, the machine still has no network of its own: it
    // gets the relay folder and is told where the proxy is.
    for config in [
        &ON,
        &MachineConfig {
            network: MachineNetwork::Open,
            domains: vec![],
            ..Default::default()
        },
    ] {
        let on = strings(create_args(A1, config, tag, Path::new("/n/a1")));
        assert!(on.contains(&"cortex.machine.network=proxy".to_string()));
        assert!(on.windows(2).any(|w| w == ["--network", "none"]));
        assert!(on
            .windows(2)
            .any(|w| w == ["--volume", "/n/a1:/run/cortex-net:Z"]));
        assert!(on.contains(&"https_proxy=http://127.0.0.1:3128".to_string()));
        assert!(on.contains(&"CORTEX_PROXY=http://127.0.0.1:3128".to_string()));
        assert!(on.contains(&"--cap-drop=all".to_string()));
        assert_eq!(on.last().unwrap(), tag);
    }
    assert_eq!(
        strings(volume_args(A1)),
        [
            "volume",
            "create",
            "--ignore",
            "--label",
            "cortex.machine.install=test",
            "--label",
            "cortex.machine.agent=a1",
            "cortex-agent-test-a1-home"
        ]
    );
}

#[test]
fn a_new_machine_reaches_approved_domains_and_none_is_approved_yet() {
    let config = MachineConfig::default();
    assert_eq!(config.network, MachineNetwork::Approved);
    assert!(config.domains.is_empty());
    let read = |json: &str| serde_json::from_str::<MachineConfig>(json).unwrap().network;
    assert_eq!(read("{}"), MachineNetwork::Approved);
    assert_eq!(read(r#"{"network":"open"}"#), MachineNetwork::Open);
    assert_eq!(read(r#"{"network":"none"}"#), MachineNetwork::None);
    // R6.3's switch, as it was stored: on is approved domains (still none), off is no network.
    assert_eq!(read(r#"{"network":true}"#), MachineNetwork::Approved);
    assert_eq!(read(r#"{"network":false}"#), MachineNetwork::None);
    assert_eq!(read(r#"{"network":"everything"}"#), MachineNetwork::None);
}

#[tokio::test]
async fn create_start_stop_destroy() {
    let s = Setup::new(Fake::new());
    let m = s.manager();
    assert_eq!(m.status("a1", None).await, MachineState::None);
    assert_eq!(
        m.create("a1", &OFF, &mut |_| {}).await,
        MachineState::Stopped
    );
    assert_eq!(m.status("a1", Some(&OFF)).await, MachineState::Stopped);
    let made = s.fake.container("cortex-agent-test-a1").unwrap();
    assert!(made
        .labels
        .contains(&("cortex.machine.agent".into(), "a1".into())));
    assert_eq!(s.fake.volumes.lock().unwrap().len(), 1);
    // A second create changes nothing.
    assert_eq!(
        m.create("a1", &OFF, &mut |_| {}).await,
        MachineState::Stopped
    );
    assert_eq!(s.fake.calls_to("create").len(), 1);

    assert_eq!(
        m.start("a1", &OFF, &mut |_| {}).await,
        MachineStart::Done {
            state: MachineState::Running
        }
    );
    assert_eq!(
        s.fake.calls_to("start"),
        [vec!["start".to_string(), made.id.clone()]]
    );
    assert_eq!(m.status("a1", Some(&OFF)).await, MachineState::Running);

    assert_eq!(m.stop("a1").await, MachineState::Stopped);
    assert_eq!(
        s.fake.calls_to("stop"),
        [vec![
            "stop".to_string(),
            "--time".into(),
            "10".into(),
            made.id.clone()
        ]]
    );
    assert_eq!(m.status("a1", Some(&OFF)).await, MachineState::Stopped);

    m.destroy("a1").await.unwrap();
    assert_eq!(
        s.fake.calls_to("rm"),
        [vec![
            "rm".to_string(),
            "--force".into(),
            "--time".into(),
            "5".into(),
            made.id
        ]]
    );
    assert!(s.fake.calls().contains(&strings(args(&[
        "volume",
        "rm",
        "--force",
        "cortex-agent-test-a1-home"
    ]))));
    assert!(s.fake.containers.lock().unwrap().is_empty());
    assert!(s.fake.volumes.lock().unwrap().is_empty());
}

#[tokio::test]
async fn no_more_than_two_run_at_once() {
    let s = Setup::new(Fake::new());
    let m = s.manager();
    for agent in ["a", "b", "c"] {
        m.create(agent, &OFF, &mut |_| {}).await;
    }
    for agent in ["a", "b"] {
        assert_eq!(
            m.start(agent, &OFF, &mut |_| {}).await,
            MachineStart::Done {
                state: MachineState::Running
            }
        );
    }
    assert_eq!(
        m.start("c", &OFF, &mut |_| {}).await,
        MachineStart::Refused {
            running: vec!["a".into(), "b".into()]
        }
    );
    assert_eq!(s.fake.calls_to("start").len(), 2, "the third did not start");
    // Starting one that already runs is not a third.
    assert_eq!(
        m.start("a", &OFF, &mut |_| {}).await,
        MachineStart::Done {
            state: MachineState::Running
        }
    );
    // Once one stops, the third may start.
    m.stop("b").await;
    assert_eq!(
        m.start("c", &OFF, &mut |_| {}).await,
        MachineStart::Done {
            state: MachineState::Running
        }
    );
}

#[tokio::test]
async fn machines_are_found_again_after_a_restart() {
    let fake = Fake::new();
    {
        let s = Setup::new(Fake::new());
        s.manager().create("a1", &OFF, &mut |_| {}).await;
        s.manager().start("a1", &OFF, &mut |_| {}).await;
        // Podman outlives the app: hand its containers to the next run.
        *fake.containers.lock().unwrap() = s.fake.containers.lock().unwrap().clone();
    }
    // A new app: nothing in memory, only the labels.
    let s = Setup::new(fake);
    let m = s.manager();
    assert_eq!(m.status("a1", Some(&OFF)).await, MachineState::Running);
    let all = m.list().await.unwrap();
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].agent, "a1");
    assert_eq!(all[0].name, "cortex-agent-test-a1");
    assert!(!all[0].relayed);
}

#[test]
fn podman_list_is_read() {
    // Trimmed from `podman ps --all --format json` (Podman 6.2).
    let json = r#"[
      {"Id":"9f2c","Names":["cortex-agent-test-a1"],"State":"running","ExitCode":0,
       "Labels":{"cortex.machine.install":"test","cortex.machine.agent":"a1","cortex.machine.network":"off",
                 "cortex.machine.image":"localhost/cortex-desktop:0744e949165e"}},
      {"Id":"77aa","Names":["cortex-agent-test-b2"],"State":"exited","ExitCode":1,
       "Labels":{"cortex.machine.install":"test","cortex.machine.agent":"b2","cortex.machine.network":"proxy"}},
      {"Id":"55bb","Names":["cortex-agent-other-a1"],"State":"running","ExitCode":0,
       "Labels":{"cortex.machine.install":"other","cortex.machine.agent":"a1"}},
      {"Id":"66cc","Names":["a-copy"],"State":"running","ExitCode":0,
       "Labels":{"cortex.machine.install":"test","cortex.machine.agent":"a1"}},
      {"Id":"1234","Names":["other"],"State":"running","ExitCode":0,"Labels":null}
    ]"#;
    let found = parse_list(json, "test").unwrap();
    assert_eq!(
        found.len(),
        2,
        "only what bears the name and the labels is a machine"
    );
    assert_eq!(found[0].state, MachineState::Running);
    assert_eq!(found[0].image, "localhost/cortex-desktop:0744e949165e");
    assert!(found[1].relayed);
    assert!(!found[0].relayed);
    assert_eq!(found[1].state, MachineState::Stopped);
    assert_eq!(parse_list("", "test").unwrap(), []);
    assert!(parse_list("not json", "test").is_err());
}

#[test]
fn podman_states_map_to_the_page() {
    assert_eq!(state_of("running"), MachineState::Running);
    assert_eq!(state_of("created"), MachineState::Stopped);
    // `podman stop` leaves the image's screen with exit code 139: still a stop, not an error.
    assert_eq!(state_of("exited"), MachineState::Stopped);
    assert!(matches!(state_of("removing"), MachineState::Error { .. }));
}

#[tokio::test]
async fn someone_elses_container_is_left_alone() {
    let fake = Fake::new();
    fake.foreign("cortex-agent-test-a1");
    let s = Setup::new(fake);
    let m = s.manager();
    let state = m.create("a1", &OFF, &mut |_| {}).await;
    let MachineState::Error { message } = state else {
        panic!("expected an error, got {state:?}");
    };
    assert!(message.contains("did not create"));
    assert!(s.fake.calls_to("create").is_empty());
    // Destroying the agent's machine does not touch it either.
    m.destroy("a1").await.unwrap();
    assert!(s.fake.calls_to("rm").is_empty());
    assert!(s.fake.container("cortex-agent-test-a1").is_some());
}

#[tokio::test]
async fn turning_the_network_on_recreates_the_container_with_its_relay_and_keeps_the_home() {
    let s = Setup::new(Fake::new());
    let m = s.manager();
    m.create("a1", &OFF, &mut |_| {}).await;
    let first = s.fake.container("cortex-agent-test-a1").unwrap();
    let relay = net_dir(&m.net_root, "a1");
    assert!(!relay.exists());
    m.start("a1", &ON, &mut |_| {}).await;
    let creates = s.fake.calls_to("create");
    assert_eq!(creates.len(), 2);
    let mounted = |c: &Vec<String>| c.iter().any(|a| a.ends_with(":/run/cortex-net:Z"));
    assert!(!mounted(&creates[0]) && mounted(&creates[1]));
    assert!(creates
        .iter()
        .all(|c| c.windows(2).any(|w| w == ["--network", "none"])));
    assert!(
        relay.is_dir(),
        "the relay folder is made before the container"
    );
    assert_eq!(
        s.fake.calls_to("rm"),
        [vec!["rm".to_string(), "--force".into(), first.id]]
    );
    assert!(s
        .fake
        .calls()
        .iter()
        .all(|c| c[..2] != ["volume".to_string(), "rm".to_string()]));
    assert_eq!(s.fake.volumes.lock().unwrap().len(), 1);
    assert_eq!(m.status("a1", Some(&ON)).await, MachineState::Running);
    // Destroying the machine removes its relay folder too.
    m.destroy("a1").await.unwrap();
    assert!(!relay.exists());
}

#[tokio::test]
async fn a_missing_image_is_built_first() {
    let s = Setup::new(Fake {
        image_exists: false,
        ..Fake::new()
    });
    let mut steps = 0;
    let state = s
        .manager()
        .create("a1", &OFF, &mut |e| {
            if matches!(e, ImageEvent::Step { .. }) {
                steps += 1;
            }
        })
        .await;
    assert_eq!(state, MachineState::Stopped);
    assert_eq!(steps, 1);
    assert_eq!(s.fake.calls_to("build").len(), 1);
    assert!(!s.machines.is_building("a1"), "no longer building");
}

#[tokio::test]
async fn cleanup_removes_only_this_installations_old_image() {
    use sha2::{Digest, Sha256};

    let mut s = Setup::new(Fake {
        image_exists: false,
        ..Fake::new()
    });
    let id = Sha256::digest(s.dir.path().as_os_str().as_encoded_bytes());
    let label = format!("cortex.install={id:x}");
    let old = "localhost/cortex-desktop:111111111111";
    s.fake.images = vec![
        (old.into(), Some(label.clone())),
        (image::image_tag(), Some(label.clone())),
        (
            "localhost/cortex-desktop:222222222222".into(),
            Some("cortex.install=other".into()),
        ),
        ("localhost/cortex-desktop:333333333333".into(), None),
    ];

    s.manager().create("a1", &OFF, &mut |_| {}).await;
    assert!(s.fake.calls_to("build")[0]
        .windows(2)
        .any(|pair| pair == ["--label", &label]));
    assert_eq!(s.fake.calls_to("rmi"), [["rmi", old]]);
}

#[tokio::test]
async fn without_podman() {
    let s = Setup::new(Fake {
        reachable: false,
        ..Fake::new()
    });
    let m = s.manager();
    assert_eq!(m.status("a1", Some(&OFF)).await, MachineState::Unavailable);
    assert_eq!(
        m.create("a1", &OFF, &mut |_| {}).await,
        MachineState::Unavailable
    );
    assert!(m.destroy("a1").await.is_err());
    assert!(s.fake.calls().is_empty());
    // An invalid id never reaches Podman.
    let s = Setup::new(Fake::new());
    assert!(matches!(
        s.manager().create("../x", &OFF, &mut |_| {}).await,
        MachineState::Error { .. }
    ));
    assert!(s.fake.calls().is_empty());
}

/// Two installations share one Podman and have an agent of the same id, as the built-in ones do.
#[tokio::test]
async fn another_installations_machine_of_the_same_agent_is_left_alone() {
    let s = Setup::new(Fake::new());
    let (m, mut other) = (s.manager(), s.manager());
    other.install = "other".into();
    other.start("a1", &OFF, &mut |_| {}).await;
    s.fake.write("cortex-agent-other-a1-home", "theirs");
    assert!(m.list().await.unwrap().is_empty());
    assert_eq!(m.status("a1", Some(&OFF)).await, MachineState::Stopped);

    m.start("a1", &OFF, &mut |_| {}).await;
    assert_eq!(s.fake.files("cortex-agent-test-a1-home").unwrap(), "");
    m.stop("a1").await;
    m.destroy("a1").await.unwrap();
    assert!(s.fake.container("cortex-agent-test-a1").is_none());
    assert_eq!(
        other.status("a1", Some(&OFF)).await,
        MachineState::Running,
        "neither the stop nor the removal reached it"
    );
    let theirs = s.fake.files("cortex-agent-other-a1-home");
    assert_eq!(theirs.unwrap(), "theirs");
}

#[tokio::test]
async fn a_volume_of_the_homes_name_without_its_labels_is_given_to_no_machine() {
    let s = Setup::new(Fake::new());
    let theirs = args(&["volume", "create", "cortex-agent-test-a1-home"]);
    s.fake.output(&theirs).await.unwrap();
    let state = s.manager().create("a1", &OFF, &mut |_| {}).await;
    let MachineState::Error { message } = state else {
        panic!("expected an error, got {state:?}");
    };
    assert!(message.contains("volume named cortex-agent-test-a1-home"));
    assert!(s.fake.calls_to("create").is_empty());
}

/// Whatever of Podman fails, the person's stop holds for the agent until they say otherwise.
#[tokio::test]
async fn a_stop_that_fails_leaves_the_agent_paused() {
    let s = Setup::new(Fake::new());
    let m = s.manager();
    let holds = || s.machines.controls.control("a1");
    m.start("a1", &OFF, &mut |_| {}).await;
    for broken in ["ps", "stop"] {
        *s.fake.broken.lock().unwrap() = vec![broken];
        assert!(matches!(m.stop("a1").await, MachineState::Error { .. }));
        assert_eq!(holds(), Control::Paused, "{broken}");
        s.machines.controls.apply("a1", Change::Resume);
    }
    *s.fake.broken.lock().unwrap() = vec!["rm"];
    assert!(m.destroy("a1").await.is_err());
    assert_eq!(holds(), Control::Paused);
    s.fake.broken.lock().unwrap().clear();
    assert_eq!(m.stop("a1").await, MachineState::Stopped);
    assert_eq!(holds(), Control::Agent, "the next start is the agent's");
}

#[tokio::test]
async fn a_frozen_machine_can_be_stopped() {
    let s = Setup::new(Fake::new());
    let m = s.manager();
    m.start("a1", &OFF, &mut |_| {}).await;
    let id = s.fake.container("cortex-agent-test-a1").unwrap().id;
    assert!(s.fake.succeeds(&args(&["pause", &id])).await);
    assert_eq!(m.stop("a1").await, MachineState::Stopped);
    assert_eq!(
        s.fake.container("cortex-agent-test-a1").unwrap().state,
        "exited"
    );
}

/// Until everything is gone, the agent could make its machine again behind a failed removal.
#[tokio::test]
async fn a_removal_that_fails_half_way_leaves_the_agent_paused() {
    let s = Setup::new(Fake::new());
    let m = s.manager();
    m.start("a1", &OFF, &mut |_| {}).await;
    *s.fake.broken.lock().unwrap() = vec!["volume"];
    assert!(m.destroy("a1").await.is_err());
    assert!(s.fake.container("cortex-agent-test-a1").is_none());
    assert_eq!(s.machines.controls.control("a1"), Control::Paused);
    s.fake.broken.lock().unwrap().clear();
    m.destroy("a1").await.unwrap();
    assert_eq!(s.machines.controls.control("a1"), Control::Agent);
}

/// A machine from before the installation's label is not the app's: it is not touched, and the
/// folder its relay waits in is not one the app opens a proxy on.
#[tokio::test]
async fn a_machine_made_before_the_installations_label_gets_no_proxy() {
    let s = Setup::new(Fake::new());
    let m = s.manager();
    let old = net_dir(&s.dir.path().join("chat/machines/net"), "a1");
    let now = net_dir(&image::net_root(s.dir.path()), "a1");
    assert_ne!(old, now);
    let made = [
        "create",
        "--name",
        "cortex-agent-a1",
        "--label",
        "cortex.machine.agent=a1",
        "x",
    ];
    s.fake.output(&args(&made)).await.unwrap();
    s.fake
        .output(&args(&["start", "cortex-agent-a1"]))
        .await
        .unwrap();
    assert!(m.list().await.unwrap().is_empty());
    m.start("a1", &OFF, &mut |_| {}).await;
    m.destroy("a1").await.unwrap();
    let left = s.fake.container("cortex-agent-a1").unwrap();
    assert_eq!(left.state, "running");
}

/// The agent has a tool that starts its machine: it does not get round a removal that failed.
#[tokio::test]
async fn an_agent_that_is_paused_does_not_start_its_machine() {
    let s = Setup::new(Fake::new());
    let m = s.manager();
    m.start("a1", &OFF, &mut |_| {}).await;
    *s.fake.broken.lock().unwrap() = vec!["volume"];
    assert!(m.destroy("a1").await.is_err());
    s.fake.broken.lock().unwrap().clear();
    let started = m.start_as("a1", &|| Some(OFF), &mut |_| {}, true).await;
    let MachineStart::Done {
        state: MachineState::Error { message },
    } = started
    else {
        panic!("expected an error, got {started:?}");
    };
    assert_eq!(message, NOT_YOURS);
    assert!(s.fake.container("cortex-agent-test-a1").is_none());
    // The person can, and once they let it go on the agent can too.
    let running = MachineStart::Done {
        state: MachineState::Running,
    };
    assert_eq!(m.start("a1", &OFF, &mut |_| {}).await, running);
    s.machines.controls.apply("a1", Change::Resume);
    let started = m.start_as("a1", &|| Some(OFF), &mut |_| {}, true).await;
    assert_eq!(started, running);
}

#[tokio::test]
async fn an_agent_does_not_start_a_machine_that_the_person_has() {
    let s = Setup::new(Fake::new());
    let m = s.manager();
    m.create("a1", &OFF, &mut |_| {}).await;
    s.machines.controls.apply("a1", Change::Take);
    m.start_as("a1", &|| Some(OFF), &mut |_| {}, true).await;
    assert!(s.fake.calls_to("start").is_empty());
    // Taken while the start was on its way.
    s.machines.controls.apply("a1", Change::GiveBack);
    let taken = || {
        s.machines.controls.apply("a1", Change::Take);
        Some(OFF)
    };
    m.start_as("a1", &taken, &mut |_| {}, true).await;
    assert!(s.fake.calls_to("start").is_empty());
}
