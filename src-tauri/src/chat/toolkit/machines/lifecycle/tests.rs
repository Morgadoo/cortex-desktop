//! Tests of the machine manager against a fake Podman that keeps containers and volumes as the
//! real one would: the command lines, the limit of two, network off by default, the labels, and
//! finding the machines again after a restart.

use super::fake::Fake;
use super::*;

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
        }
    }
}

fn strings(args: Vec<OsString>) -> Vec<String> {
    args.into_iter()
        .map(|a| a.to_string_lossy().into_owned())
        .collect()
}

const OFF: MachineConfig = MachineConfig { network: false };
const ON: MachineConfig = MachineConfig { network: true };

#[test]
fn the_create_command_line_is_locked_down_and_labelled() {
    let tag = "localhost/cortex-desktop:0123456789ab";
    assert_eq!(
        strings(create_args("a1", &OFF, tag)),
        [
            "create",
            "--name",
            "cortex-agent-a1",
            "--hostname",
            "cortex-machine",
            "--label",
            "cortex.machine.agent=a1",
            "--label",
            "cortex.machine.network=off",
            "--label",
            "cortex.machine.image=localhost/cortex-desktop:0123456789ab",
            "--userns=keep-id",
            "--cap-drop=all",
            "--security-opt",
            "no-new-privileges",
            "--pids-limit",
            "2048",
            "--shm-size",
            "1g",
            "--network",
            "none",
            "--volume",
            "cortex-agent-a1-home:/home/agent",
            "localhost/cortex-desktop:0123456789ab",
        ]
    );
    // With the network on, only the network changes.
    let on = strings(create_args("a1", &ON, tag));
    assert!(on.contains(&"cortex.machine.network=on".to_string()));
    assert!(!on.contains(&"none".to_string()));
    assert!(on.contains(&"--cap-drop=all".to_string()));
    assert_eq!(
        strings(volume_args("a1")),
        [
            "volume",
            "create",
            "--ignore",
            "--label",
            "cortex.machine.agent=a1",
            "cortex-agent-a1-home"
        ]
    );
}

#[test]
fn a_new_machine_has_no_network() {
    assert!(!MachineConfig::default().network);
    let config: MachineConfig = serde_json::from_str("{}").unwrap();
    assert!(!config.network);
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
    let made = s.fake.container("cortex-agent-a1").unwrap();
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
        "cortex-agent-a1-home"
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
    assert_eq!(all[0].name, "cortex-agent-a1");
    assert!(!all[0].network);
}

#[test]
fn podman_list_is_read() {
    // Trimmed from `podman ps --all --format json` (Podman 6.2).
    let json = r#"[
      {"Id":"9f2c","Names":["cortex-agent-a1"],"State":"running","ExitCode":0,
       "Labels":{"cortex.machine.agent":"a1","cortex.machine.network":"off",
                 "cortex.machine.image":"localhost/cortex-desktop:0744e949165e"}},
      {"Id":"77aa","Names":["cortex-agent-b2"],"State":"exited","ExitCode":1,
       "Labels":{"cortex.machine.agent":"b2","cortex.machine.network":"on"}},
      {"Id":"1234","Names":["other"],"State":"running","ExitCode":0,"Labels":null}
    ]"#;
    let found = parse_list(json).unwrap();
    assert_eq!(found.len(), 2, "unlabelled containers are not machines");
    assert_eq!(found[0].state, MachineState::Running);
    assert_eq!(found[0].image, "localhost/cortex-desktop:0744e949165e");
    assert!(found[1].network);
    assert!(matches!(found[1].state, MachineState::Error { .. }));
    assert_eq!(parse_list("").unwrap(), []);
    assert!(parse_list("not json").is_err());
}

#[test]
fn how_a_container_ended_sets_its_state() {
    assert_eq!(state_of("exited", 0), MachineState::Stopped);
    assert_eq!(state_of("exited", 143), MachineState::Stopped);
    assert_eq!(state_of("created", 0), MachineState::Stopped);
    assert_eq!(
        state_of("exited", 1),
        MachineState::Error {
            message: "The machine stopped by itself (exit code 1).".into()
        }
    );
    assert!(matches!(
        state_of("removing", 0),
        MachineState::Error { .. }
    ));
}

#[tokio::test]
async fn someone_elses_container_is_left_alone() {
    let fake = Fake::new();
    fake.foreign("cortex-agent-a1");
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
    assert!(s.fake.container("cortex-agent-a1").is_some());
}

#[tokio::test]
async fn turning_the_network_on_recreates_the_container_and_keeps_the_home() {
    let s = Setup::new(Fake::new());
    let m = s.manager();
    m.create("a1", &OFF, &mut |_| {}).await;
    let first = s.fake.container("cortex-agent-a1").unwrap();
    m.start("a1", &ON, &mut |_| {}).await;
    let creates = s.fake.calls_to("create");
    assert_eq!(creates.len(), 2);
    assert!(creates[0].contains(&"none".to_string()));
    assert!(!creates[1].contains(&"none".to_string()));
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
