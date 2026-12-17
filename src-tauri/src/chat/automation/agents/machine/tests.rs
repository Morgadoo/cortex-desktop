//! Tests of an agent's machine from the agent's side, with the fake Podman of the toolkit's
//! tests: the field survives the editor, refusals name agents, and deleting the agent removes
//! the machine.

use super::*;
use crate::chat::machines::image::MachineImage;
use crate::chat::machines::lifecycle::fake::Fake;
use crate::chat::machines::Machines;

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
            machine: Some(MachineConfig { network: true }),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(find(dir, "b2").unwrap().machine, None);
    // The network setting is the machine commands'.
    set_network(dir, "a1", true).unwrap();
    assert!(find(dir, "a1").unwrap().machine.unwrap().network);
    assert!(
        set_network(dir, "b2", true).is_err(),
        "no machine, no setting"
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
        names(dir, &["gone".to_string()]),
        ["cortex-agent-gone".to_string()]
    );
}

#[tokio::test]
async fn deleting_the_agent_destroys_its_machine() {
    let s = Setup::new(Fake::new());
    let dir = s.dir.path();
    add(dir, "a1", "Ana");
    create(dir, &s.manager(), "a1", &mut |_| {}).await.unwrap();
    start(dir, &s.manager(), "a1", &mut |_| {}).await.unwrap();
    assert!(s.fake.container("cortex-agent-a1").is_some());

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
