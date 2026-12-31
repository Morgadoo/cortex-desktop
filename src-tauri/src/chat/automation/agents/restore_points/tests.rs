//! Tests of the restore points from the agent's side, with the toolkit's fake Podman: what goes
//! to the activity log, when the app makes a point by itself, that a failed automatic point
//! blocks nothing, retention, and the settings.

use super::*;
use crate::chat::agents::{find, save, Agent};
use crate::chat::machines::image::MachineImage;
use crate::chat::machines::lifecycle::fake::Fake;
use crate::chat::machines::Machines;
use cortex_machines::egress::MachineNetwork;
use cortex_machines::snapshots::AutoPoints;

struct Setup {
    fake: Fake,
    machines: Machines,
    image: MachineImage,
    dir: tempfile::TempDir,
}

impl Setup {
    /// An agent `a1` with a machine whose home holds `files`.
    async fn new(fake: Fake, network: MachineNetwork) -> Self {
        let s = Setup {
            fake,
            machines: Machines::default(),
            image: MachineImage::default(),
            dir: tempfile::tempdir().unwrap(),
        };
        let agent = Agent {
            id: "a1".into(),
            name: "Ana".into(),
            created_at: chrono::Utc::now(),
            ..Default::default()
        };
        save(s.dir.path(), agent).unwrap();
        let dir = s.dir.path();
        super::super::machine::create(dir, &s.manager(), "a1", &mut |_| {})
            .await
            .unwrap();
        let mut config = machine_of(dir, "a1").unwrap();
        config.network = network;
        set_machine(dir, "a1", Some(config)).unwrap();
        s.fake.write("cortex-agent-test-a1-home", "report.txt");
        s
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

    /// The restore-point entries of the activity log: action, outcome ok, arguments.
    fn log(&self) -> Vec<(String, bool, serde_json::Value)> {
        audit::entries(self.dir.path(), None)
            .into_iter()
            .filter(|e| e.tool.starts_with("restore_point"))
            .map(|e| {
                let ok = e.outcome == audit::Outcome::Ok;
                (e.tool, ok, serde_json::from_str(&e.arguments).unwrap())
            })
            .collect()
    }

    async fn triggers(&self) -> Vec<PointTrigger> {
        let points = list(self.dir.path(), &self.manager(), "a1").await.unwrap();
        points.iter().map(|p| p.trigger).collect()
    }
}

#[tokio::test]
async fn create_restore_and_delete_are_in_the_activity_log() {
    let s = Setup::new(Fake::new(), MachineNetwork::None).await;
    let (dir, m) = (s.dir.path(), s.manager());
    let made = create(dir, &m, "a1", Some("Good")).await.unwrap();
    assert!(matches!(made, PointOutcome::Done { .. }));
    s.fake.write("cortex-agent-test-a1-home", "garbage");
    let went = restore(dir, &m, "a1", 1, &mut |_| {}).await.unwrap();
    assert_eq!(
        went,
        RestoreOutcome::Done {
            state: MachineState::Stopped,
            undo: 2
        }
    );
    assert_eq!(
        s.fake.files("cortex-agent-test-a1-home").unwrap(),
        "report.txt"
    );
    delete(dir, &m, "a1", 1).await.unwrap();
    assert!(delete(dir, &m, "a1", 1).await.is_err());
    let log = s.log();
    let actions: Vec<(&str, bool)> = log.iter().map(|(a, ok, _)| (a.as_str(), *ok)).collect();
    assert_eq!(
        actions,
        [
            ("restore_point_create", true),
            ("restore_point_create", true),
            ("restore_point_restore", true),
            ("restore_point_delete", true),
            ("restore_point_delete", false),
        ]
    );
    assert_eq!(
        log[0].2,
        json!({ "action": CREATE, "number": 1, "name": "Good", "trigger": "manual" })
    );
    assert_eq!(log[1].2["trigger"], "before_restore");
    assert_eq!(
        log[2].2,
        json!({ "action": RESTORE, "number": 1, "name": "Good", "trigger": "manual", "undo": 2 })
    );
    let all = audit::entries(dir, None);
    assert!(all.iter().all(|e| e.agent.as_deref() == Some("a1")));
}

#[tokio::test]
async fn going_back_starts_a_machine_that_ran_again() {
    let s = Setup::new(Fake::new(), MachineNetwork::None).await;
    let (dir, m) = (s.dir.path(), s.manager());
    super::super::machine::start(dir, &m, "a1", &mut |_| {})
        .await
        .unwrap();
    create(dir, &m, "a1", None).await.unwrap();
    let went = restore(dir, &m, "a1", 1, &mut |_| {}).await.unwrap();
    assert_eq!(
        went,
        RestoreOutcome::Done {
            state: MachineState::Running,
            undo: 2
        }
    );
    assert_eq!(
        s.fake.container("cortex-agent-test-a1").unwrap().state,
        "running"
    );
}

#[tokio::test]
async fn the_automatic_moments_follow_the_setting() {
    use Moment::*;
    use PointTrigger::{BeforeRun, GiveBack as Given};
    // Default, no network: only giving back makes one.
    let s = Setup::new(Fake::new(), MachineNetwork::None).await;
    let (dir, m) = (s.dir.path(), s.manager());
    automatic(dir, &m, "a1", FirstAction, "c1").await;
    assert_eq!(s.triggers().await, []);
    automatic(dir, &m, "a1", GiveBack, "").await;
    assert_eq!(s.triggers().await, [Given]);
    // Before every chat: one per chat, whatever the network.
    let every = RestoreSettings {
        auto: AutoPoints::EveryRun,
        keep: 5,
    };
    set_settings(dir, "a1", every).unwrap();
    for chat in ["c1", "c1", "c2"] {
        automatic(dir, &m, "a1", FirstAction, chat).await;
    }
    assert_eq!(s.triggers().await, [BeforeRun, BeforeRun, Given]);
    // Off: none.
    let off = RestoreSettings {
        auto: AutoPoints::Off,
        keep: 5,
    };
    set_settings(dir, "a1", off).unwrap();
    automatic(dir, &m, "a1", GiveBack, "").await;
    automatic(dir, &m, "a1", FirstAction, "c9").await;
    assert_eq!(s.triggers().await.len(), 3);
    // Default with network: the first action of a chat makes one, once.
    let net = Setup::new(Fake::new(), MachineNetwork::Approved).await;
    for _ in 0..3 {
        automatic(net.dir.path(), &net.manager(), "a1", FirstAction, "c1").await;
    }
    assert_eq!(net.triggers().await, [BeforeRun]);
}

#[tokio::test]
async fn a_failed_automatic_point_is_logged_and_blocks_nothing() {
    let fake = Fake {
        copy_fails: true,
        ..Fake::new()
    };
    let s = Setup::new(fake, MachineNetwork::Approved).await;
    automatic(s.dir.path(), &s.manager(), "a1", Moment::GiveBack, "").await;
    let log = s.log();
    assert_eq!(log.len(), 1);
    assert_eq!(
        (log[0].0.as_str(), log[0].1),
        ("restore_point_create", false)
    );
    assert_eq!(log[0].2["trigger"], "give_back");
    assert_eq!(s.triggers().await, []);
}

#[tokio::test]
async fn automatic_points_beyond_the_ones_kept_go_oldest_first() {
    let s = Setup::new(Fake::new(), MachineNetwork::None).await;
    let (dir, m) = (s.dir.path(), s.manager());
    create(dir, &m, "a1", Some("Mine")).await.unwrap();
    for _ in 0..6 {
        automatic(dir, &m, "a1", Moment::GiveBack, "").await;
    }
    let points = list(dir, &m, "a1").await.unwrap();
    let numbers: Vec<u32> = points.iter().map(|p| p.number).collect();
    // Five automatic ones and the person's; the oldest automatic one (2) went.
    assert_eq!(numbers, [7, 6, 5, 4, 3, 1]);
    let pruned: Vec<_> = s
        .log()
        .into_iter()
        .filter(|(_, _, a)| a["pruned"] == true)
        .collect();
    assert_eq!(pruned.len(), 1);
    assert_eq!(
        (pruned[0].0.as_str(), &pruned[0].2["number"]),
        ("restore_point_delete", &json!(2))
    );
    // Going back to the oldest automatic one keeps it, though a newer point is made.
    restore(dir, &m, "a1", 3, &mut |_| {}).await.unwrap();
    let points = list(dir, &m, "a1").await.unwrap();
    let numbers: Vec<u32> = points.iter().map(|p| p.number).collect();
    assert_eq!(numbers, [8, 7, 6, 5, 4, 3, 1]);
}

#[tokio::test]
async fn the_settings_are_stored_within_their_range() {
    let s = Setup::new(Fake::new(), MachineNetwork::Approved).await;
    let dir = s.dir.path();
    let asked = RestoreSettings {
        auto: AutoPoints::Off,
        keep: 99,
    };
    set_settings(dir, "a1", asked).unwrap();
    let stored = find(dir, "a1").unwrap().machine.unwrap();
    assert_eq!(
        (stored.restore.auto, stored.restore.keep),
        (AutoPoints::Off, 20)
    );
    // The rest of the machine's settings is untouched.
    assert_eq!(stored.network, MachineNetwork::Approved);
    assert!(set_settings(dir, "nobody", asked).is_err());
}
