//! Tests of the restore points against the fake Podman: the command lines, what a point holds,
//! freezing a running machine, the fallback copy and the space guard, going back with the
//! current state saved first, who holds the machine afterwards, and that only the agent's
//! labelled volumes are ever touched.

use super::*;
use crate::chat::machines::image::{MachineImage, Runner};
use crate::chat::machines::lifecycle::fake::Fake;
use crate::chat::machines::{MachineConfig, Machines};
use cortex_machines::policy;
use std::time::Duration;

struct Setup {
    fake: Fake,
    machines: Machines,
    image: MachineImage,
    dir: tempfile::TempDir,
}

const HOME: &str = "cortex-agent-test-a1-home";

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

    /// A setup whose agent `a1` has a machine, running or not, with `files` in its home.
    async fn with_machine(fake: Fake, running: bool, files: &str) -> Self {
        let s = Setup::new(fake);
        let config = MachineConfig::default();
        s.manager().create("a1", &config, &mut |_| {}).await;
        if running {
            s.manager().start("a1", &config, &mut |_| {}).await;
        }
        s.fake.write(HOME, files);
        s
    }

    async fn point(&self, name: &str, trigger: PointTrigger) -> RestorePoint {
        match self.manager().create_point("a1", name, trigger).await {
            Ok(PointOutcome::Done { point }) => point,
            other => panic!("no point: {other:?}"),
        }
    }

    fn state(&self) -> &'static str {
        self.fake.container("cortex-agent-test-a1").unwrap().state
    }
}

fn strings(args: Vec<OsString>) -> Vec<String> {
    args.into_iter()
        .map(|a| a.to_string_lossy().into_owned())
        .collect()
}

fn numbers(points: &[RestorePoint]) -> Vec<u32> {
    points.iter().map(|p| p.number).collect()
}

const A1: rules::Owner<'static> = rules::Owner {
    install: "test",
    agent: "a1",
};

#[test]
fn the_command_lines() {
    assert_eq!(
        strings(list_args("test")),
        [
            "volume",
            "ls",
            "--filter",
            "label=cortex.machine.install=test",
            "--format",
            "json"
        ]
    );
    assert_eq!(
        strings(point_args(A1, 2, PointTrigger::GiveBack, "", 7)),
        [
            "volume",
            "create",
            "--label",
            "cortex.machine.install=test",
            "--label",
            "cortex.machine.agent=a1",
            "--label",
            "cortex.machine.snapshot=2",
            "--label",
            "cortex.machine.snapshot.trigger=give_back",
            "--label",
            "cortex.machine.snapshot.name=",
            "--label",
            "cortex.machine.snapshot.size=7",
            "cortex-agent-test-a1-snap-2",
        ]
    );
    assert_eq!(
        strings(copy_args(
            "/v/home/_data",
            "/v/snap/_data",
            CopyKind::Shared
        )),
        [
            "unshare",
            "cp",
            "-a",
            "--reflink=always",
            "--",
            "/v/home/_data/.",
            "/v/snap/_data/"
        ]
    );
    assert_eq!(
        strings(copy_args("/a", "/b", CopyKind::Full))[3],
        "--reflink=auto"
    );
}

#[tokio::test]
async fn a_point_is_a_labelled_volume_that_holds_the_home() {
    let s = Setup::with_machine(Fake::new(), false, "report.txt").await;
    let point = s.point(" Before the upgrade ", PointTrigger::Manual).await;
    assert_eq!(
        (point.number, point.name.as_str()),
        (1, "Before the upgrade")
    );
    assert_eq!(point.bytes, "report.txt".len() as u64);
    assert_eq!(
        s.fake.files("cortex-agent-test-a1-snap-1").unwrap(),
        "report.txt"
    );
    let volumes = s.fake.volumes.lock().unwrap().clone();
    let snap = volumes
        .iter()
        .find(|v| v.name == "cortex-agent-test-a1-snap-1");
    let agent = "cortex.machine.agent=a1".to_string();
    assert!(snap.unwrap().labels.contains(&agent));
    // The home changes; the point does not.
    s.fake.write(HOME, "garbage");
    assert_eq!(
        s.fake.files("cortex-agent-test-a1-snap-1").unwrap(),
        "report.txt"
    );
    let listed = s.manager().points("a1").await.unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].trigger, PointTrigger::Manual);
    assert_eq!(listed[0].name, "Before the upgrade");
    // A stopped machine is not paused.
    assert!(s.fake.calls_to("pause").is_empty());
    // Numbers count up.
    assert_eq!(s.point("", PointTrigger::BeforeRun).await.number, 2);
}

#[tokio::test]
async fn a_running_machine_is_frozen_for_the_copy_and_resumes() {
    let s = Setup::with_machine(Fake::new(), true, "x").await;
    s.point("", PointTrigger::Manual).await;
    let verbs: Vec<String> = s.fake.calls().into_iter().map(|c| c[0].clone()).collect();
    let at = |verb: &str| verbs.iter().rposition(|v| v == verb).unwrap();
    assert!(at("pause") < at("unshare") && at("unshare") < at("unpause"));
    assert_eq!(s.state(), "running");
}

#[tokio::test]
async fn a_failed_copy_unfreezes_the_machine_and_leaves_no_volume() {
    let fake = Fake {
        copy_fails: true,
        ..Fake::new()
    };
    let s = Setup::with_machine(fake, true, "x").await;
    let made = s
        .manager()
        .create_point("a1", "", PointTrigger::Manual)
        .await;
    assert!(made.is_err());
    assert_eq!(s.state(), "running");
    assert!(s.fake.files("cortex-agent-test-a1-snap-1").is_none());
    assert_eq!(s.manager().points("a1").await.unwrap(), []);
}

#[tokio::test]
async fn without_shared_blocks_the_copy_is_full_if_there_is_room() {
    let fake = Fake {
        reflink: false,
        ..Fake::new()
    };
    let s = Setup::with_machine(fake, false, "files").await;
    s.point("", PointTrigger::Manual).await;
    assert_eq!(
        s.fake.files("cortex-agent-test-a1-snap-1").unwrap(),
        "files"
    );
    let copies = s.fake.calls_to("unshare");
    let modes: Vec<&str> = copies
        .iter()
        .filter(|c| c[1] == "cp")
        .map(|c| c[3].as_str())
        .collect();
    assert_eq!(modes, ["--reflink=always", "--reflink=auto"]);
    // Room for the reserve, but not for the home's size on top of it: refused, nothing left.
    s.fake.write(HOME, &"x".repeat(8192));
    *s.fake.free.lock().unwrap() = rules::RESERVE + 4096;
    let made = s
        .manager()
        .create_point("a1", "", PointTrigger::Manual)
        .await;
    assert_eq!(
        made.unwrap(),
        PointOutcome::LowSpace {
            free: rules::RESERVE + 4096,
            needed: rules::RESERVE + 8192
        }
    );
    assert!(s.fake.files("cortex-agent-test-a1-snap-2").is_none());
}

#[tokio::test]
async fn low_space_refuses_before_anything_is_made() {
    let s = Setup::with_machine(Fake::new(), true, "x").await;
    *s.fake.free.lock().unwrap() = 500 << 20;
    let made = s
        .manager()
        .create_point("a1", "", PointTrigger::Manual)
        .await;
    assert_eq!(
        made.unwrap(),
        PointOutcome::LowSpace {
            free: 500 << 20,
            needed: rules::RESERVE
        }
    );
    assert!(s.fake.calls_to("pause").is_empty());
    assert_eq!(s.fake.volumes.lock().unwrap().len(), 1);
    // Going back is refused too, with the machine left running.
    *s.fake.free.lock().unwrap() = 100 << 30;
    s.point("", PointTrigger::Manual).await;
    *s.fake.free.lock().unwrap() = 500 << 20;
    let went = s.manager().restore("a1", 1).await.unwrap();
    let untouched = matches!(
        went,
        WentBack::LowSpace {
            was_running: false,
            ..
        }
    );
    assert!(untouched);
    assert_eq!(s.state(), "running");
}

#[tokio::test]
async fn going_back_saves_the_current_state_first_and_can_be_undone() {
    let s = Setup::with_machine(Fake::new(), true, "report.txt").await;
    s.point("Good", PointTrigger::Manual).await;
    s.fake.write(HOME, "garbage");
    let went = s.manager().restore("a1", 1).await.unwrap();
    let WentBack::Done {
        point,
        undo,
        was_running,
    } = went
    else {
        panic!("not restored");
    };
    assert_eq!((point.number, undo.number, was_running), (1, 2, true));
    assert_eq!(undo.trigger, PointTrigger::BeforeRestore);
    // The home is the point's; what was there is the new point's; the old point is untouched.
    assert_eq!(s.fake.files(HOME).unwrap(), "report.txt");
    assert_eq!(
        s.fake.files("cortex-agent-test-a1-snap-2").unwrap(),
        "garbage"
    );
    assert_eq!(
        s.fake.files("cortex-agent-test-a1-snap-1").unwrap(),
        "report.txt"
    );
    // The machine was stopped before the copy, and its container removed for a fresh one.
    let calls = s.fake.calls();
    let stop = calls.iter().position(|c| c[0] == "stop").unwrap();
    let saved = calls
        .iter()
        .position(|c| c.last().unwrap() == "cortex-agent-test-a1-snap-2");
    assert!(stop < saved.unwrap());
    assert!(s.fake.container("cortex-agent-test-a1").is_none());
    // The home keeps the agent's label, so destroy still finds it.
    let volumes = s.fake.volumes.lock().unwrap().clone();
    let home = volumes.iter().find(|v| v.name == HOME).unwrap();
    assert_eq!(home.labels, A1.labels());
    // Undo: back to the point made first.
    let again = s.manager().restore("a1", 2).await.unwrap();
    let undone = matches!(
        again,
        WentBack::Done {
            was_running: false,
            ..
        }
    );
    assert!(undone);
    assert_eq!(s.fake.files(HOME).unwrap(), "garbage");
    assert_eq!(s.manager().points("a1").await.unwrap().len(), 3);
}

#[tokio::test]
async fn a_frozen_machine_is_unfrozen_before_it_is_stopped() {
    let s = Setup::with_machine(Fake::new(), true, "x").await;
    s.point("", PointTrigger::Manual).await;
    let id = s.fake.container("cortex-agent-test-a1").unwrap().id;
    assert!(s.fake.succeeds(&args(&["pause", &id])).await);
    let went = s.manager().restore("a1", 1).await.unwrap();
    assert!(matches!(went, WentBack::Done { .. }));
}

#[tokio::test]
async fn a_point_that_is_gone_or_someone_elses_is_refused() {
    let s = Setup::with_machine(Fake::new(), false, "x").await;
    // A volume with a point's name but without the label is not the app's.
    let foreign = args(&["volume", "create", "cortex-agent-test-a1-snap-7"]);
    s.fake.output(&foreign).await.unwrap();
    s.fake.write("cortex-agent-test-a1-snap-7", "theirs");
    assert!(s.manager().restore("a1", 7).await.is_err());
    assert!(s.manager().delete_point("a1", 7).await.is_err());
    assert_eq!(
        s.fake.files("cortex-agent-test-a1-snap-7").unwrap(),
        "theirs"
    );
    assert_eq!(s.fake.files(HOME).unwrap(), "x");
    assert_eq!(s.manager().points("a1").await.unwrap(), []);
}

#[tokio::test]
async fn an_agent_that_was_acting_is_left_paused_and_looks_again() {
    let s = Setup::with_machine(Fake::new(), true, "x").await;
    s.point("", PointTrigger::Manual).await;
    let controls = &s.machines.controls;
    // The agent has just acted when the person goes back.
    let (after, busy) = controls.wait_turn("a1", Duration::from_secs(1)).await;
    assert_eq!(after, policy::AfterWait::Run);
    drop(busy);
    s.manager().restore("a1", 1).await.unwrap();
    assert_eq!(controls.control("a1"), Control::Paused);
    // Resumed, its next action is not run on what it saw before.
    controls.apply("a1", Change::Resume);
    let (after, _busy) = controls.wait_turn("a1", Duration::from_secs(1)).await;
    assert_eq!(after, policy::AfterWait::LookAgain);
    // An idle agent is not paused by going back.
    let idle = Setup::with_machine(Fake::new(), true, "x").await;
    idle.point("", PointTrigger::Manual).await;
    idle.manager().restore("a1", 1).await.unwrap();
    assert_eq!(idle.machines.controls.control("a1"), Control::Agent);
}

#[tokio::test]
async fn a_manual_point_pauses_the_agent_only_for_the_copy() {
    use super::super::control::ControlEvent;
    let s = Setup::with_machine(Fake::new(), true, "x").await;
    let mut events = s.machines.controls.events();
    s.point("", PointTrigger::Manual).await;
    assert_eq!(s.machines.controls.control("a1"), Control::Agent);
    let mut seen = Vec::new();
    while let Ok(ControlEvent::State { control, .. }) = events.try_recv() {
        seen.push(control);
    }
    assert_eq!(seen, [Control::Paused, Control::Agent]);
    // The person's own pause is not lifted by a point.
    s.machines.controls.apply("a1", Change::Pause);
    s.point("", PointTrigger::Manual).await;
    assert_eq!(s.machines.controls.control("a1"), Control::Paused);
}

#[tokio::test]
async fn delete_and_prune_remove_only_what_they_name() {
    use PointTrigger::*;
    let s = Setup::with_machine(Fake::new(), false, "x").await;
    for trigger in [BeforeRun, Manual, GiveBack, BeforeRun, BeforeRestore] {
        s.point("", trigger).await;
    }
    // Two automatic ones kept: 5 and 4 stay, 3 and 1 go, the manual 2 stays.
    let removed = s.manager().prune("a1", 2, None).await.unwrap();
    assert_eq!(numbers(&removed), [1, 3]);
    assert_eq!(numbers(&s.manager().points("a1").await.unwrap()), [5, 4, 2]);
    // The protected one stays though it is beyond the ones kept.
    assert_eq!(s.manager().prune("a1", 1, Some(4)).await.unwrap(), []);
    assert_eq!(s.manager().delete_point("a1", 2).await.unwrap().number, 2);
    assert!(s.manager().delete_point("a1", 2).await.is_err());
    assert_eq!(numbers(&s.manager().points("a1").await.unwrap()), [5, 4]);
    assert!(s.fake.files(HOME).is_some());
}

#[tokio::test]
async fn destroying_the_machine_removes_its_points_and_no_one_elses() {
    let s = Setup::with_machine(Fake::new(), true, "x").await;
    s.point("", PointTrigger::Manual).await;
    s.point("", PointTrigger::GiveBack).await;
    let config = MachineConfig::default();
    s.manager().create("b2", &config, &mut |_| {}).await;
    s.fake.write("cortex-agent-test-b2-home", "b");
    let other = s
        .manager()
        .create_point("b2", "", PointTrigger::Manual)
        .await;
    assert!(matches!(other, Ok(PointOutcome::Done { .. })));
    s.manager().destroy("a1").await.unwrap();
    let volumes = s.fake.volumes.lock().unwrap();
    let left: Vec<&str> = volumes.iter().map(|v| v.name.as_str()).collect();
    assert_eq!(
        left,
        ["cortex-agent-test-b2-home", "cortex-agent-test-b2-snap-1"]
    );
}

#[test]
fn a_chat_is_first_once_per_agent() {
    let chats = Chats::default();
    assert!(chats.first("a1", "c1"));
    assert!(!chats.first("a1", "c1"));
    assert!(chats.first("a1", "c2"));
    assert!(chats.first("b2", "c1"));
}

/// The person stops the machine while a point of it is made: the end of the copy does not give
/// the machine back to the agent.
#[tokio::test]
async fn a_stop_asked_during_a_point_holds_when_the_copy_ends() {
    let s = Setup::with_machine(Fake::new(), true, "x").await;
    let controls = &s.machines.controls;
    let asked = controls.pause_for_a_moment("a1").unwrap();
    let (m, held) = (s.manager(), s.machines.changing.lock().await);
    let stop = m.stop("a1");
    tokio::pin!(stop);
    assert!(futures::poll!(&mut stop).is_pending(), "it waits its turn");
    controls.resume_after("a1", asked);
    assert_eq!(controls.control("a1"), Control::Paused);
    drop(held);
    assert_eq!(stop.await, MachineState::Stopped);
    assert_eq!(controls.control("a1"), Control::Agent);
}

#[tokio::test]
async fn going_back_leaves_who_did_not_hold_the_machine_waiting() {
    let s = Setup::with_machine(Fake::new(), true, "x").await;
    s.point("", PointTrigger::Manual).await;
    let controls = &s.machines.controls;
    controls.apply("a1", Change::Pause);
    s.manager().restore("a1", 1).await.unwrap();
    assert_eq!(controls.control("a1"), Control::Paused);
    controls.apply("a1", Change::Resume);
    // One that fails half way, too.
    *s.fake.broken.lock().unwrap() = vec!["unshare"];
    assert!(s.manager().restore("a1", 1).await.is_err());
    assert_eq!(controls.control("a1"), Control::Agent, "nothing had begun");
    s.fake.broken.lock().unwrap().clear();
    let config = MachineConfig::default();
    s.manager().start("a1", &config, &mut |_| {}).await;
    *s.fake.broken.lock().unwrap() = vec!["rm"];
    assert!(s.manager().restore("a1", 1).await.is_err());
    assert_eq!(controls.control("a1"), Control::Paused);
}
