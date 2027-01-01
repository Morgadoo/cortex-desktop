//! Tests of the restore points' rules: names and labels, reading Podman's list, the automatic
//! moments, retention and the space rule.

use super::*;

const A1: Owner<'static> = Owner {
    install: "0123456789abcdef",
    agent: "a1",
};

fn row(name: &str, labels: serde_json::Value) -> serde_json::Value {
    serde_json::json!({
        "Name": name,
        "Mountpoint": format!("/vols/{name}/_data"),
        "CreatedAt": "2026-12-18T00:47:19.8Z",
        "Labels": labels,
    })
}

fn point(number: u32, trigger: PointTrigger) -> RestorePoint {
    RestorePoint {
        number,
        name: String::new(),
        trigger,
        created_at: String::new(),
        bytes: 0,
    }
}

#[test]
fn a_point_is_named_and_labelled_after_its_agent_and_number() {
    assert_eq!(A1.home(), "cortex-agent-0123456789ab-a1-home");
    assert_eq!(A1.point(3), "cortex-agent-0123456789ab-a1-snap-3");
    assert_eq!(
        labels(A1, 3, PointTrigger::Manual, "  Before the upgrade \n", 320),
        [
            "cortex.machine.install=0123456789abcdef",
            "cortex.machine.agent=a1",
            "cortex.machine.snapshot=3",
            "cortex.machine.snapshot.trigger=manual",
            "cortex.machine.snapshot.name=Before the upgrade",
            "cortex.machine.snapshot.size=320",
        ]
    );
}

#[test]
fn a_name_is_trimmed_cut_and_loses_control_characters() {
    assert_eq!(clean_name("  a\tb\u{7}  "), "ab");
    assert_eq!(clean_name(&"ç".repeat(80)).chars().count(), NAME_LIMIT);
    assert_eq!(clean_name("   "), "");
}

#[test]
fn every_trigger_reads_back_from_its_label() {
    for trigger in [
        PointTrigger::Manual,
        PointTrigger::GiveBack,
        PointTrigger::BeforeRun,
        PointTrigger::BeforeRestore,
    ] {
        assert_eq!(PointTrigger::from_label(trigger.as_label()), Some(trigger));
        assert_eq!(trigger.automatic(), trigger != PointTrigger::Manual);
    }
    assert_eq!(PointTrigger::from_label("other"), None);
}

#[test]
fn the_list_holds_the_home_and_the_points_newest_first() {
    let agent =
        serde_json::json!({ "cortex.machine.install": A1.install, "cortex.machine.agent": "a1" });
    let snap = |n: u32, trigger: &str, name: &str| {
        row(
            &A1.point(n),
            serde_json::json!({
                "cortex.machine.install": A1.install, "cortex.machine.agent": "a1", "cortex.machine.snapshot": n.to_string(),
                "cortex.machine.snapshot.trigger": trigger,
                "cortex.machine.snapshot.name": name, "cortex.machine.snapshot.size": "42",
            }),
        )
    };
    let json = serde_json::json!([
        snap(1, "manual", "First"),
        row("cortex-agent-0123456789ab-a1-home", agent.clone()),
        snap(4, "before_restore", ""),
    ])
    .to_string();
    let disk = read_disk(&json, A1).unwrap();
    assert_eq!(
        disk.home.as_ref().unwrap().mountpoint,
        "/vols/cortex-agent-0123456789ab-a1-home/_data"
    );
    let list = disk.list();
    assert_eq!(list.iter().map(|p| p.number).collect::<Vec<_>>(), [4, 1]);
    assert_eq!(list[1].name, "First");
    assert_eq!(list[1].bytes, 42);
    assert_eq!(list[0].trigger, PointTrigger::BeforeRestore);
    assert_eq!(list[0].created_at, "2026-12-18T00:47:19.8Z");
    assert_eq!(disk.next_number(), 5);
    assert_eq!(
        disk.point(1).unwrap().1.name,
        "cortex-agent-0123456789ab-a1-snap-1"
    );
    assert!(disk.point(2).is_none());
    assert_eq!(read_disk("", A1).unwrap().next_number(), 1);
    assert!(read_disk("{", A1).is_err());
}

#[test]
fn volumes_that_are_not_this_agents_points_are_left_out() {
    let labelled = |agent: &str, n: &str| serde_json::json!({ "cortex.machine.install": A1.install, "cortex.machine.agent": agent, "cortex.machine.snapshot": n });
    let json = serde_json::json!([
        // Someone else's volume with a point's name: no label.
        row("cortex-agent-0123456789ab-a1-snap-9", serde_json::json!({})),
        // Another agent's point.
        row("cortex-agent-0123456789ab-b2-snap-1", labelled("b2", "1")),
        // A name that disagrees with its number, and a number that is not one.
        row("cortex-agent-0123456789ab-a1-snap-3", labelled("a1", "4")),
        row("cortex-agent-0123456789ab-a1-snap-x", labelled("a1", "x")),
        // A labelled volume that is neither the home nor a point.
        row(
            "cortex-agent-0123456789ab-a1-other",
            serde_json::json!({ "cortex.machine.install": A1.install, "cortex.machine.agent": "a1" })
        ),
        // Another installation's, whatever its name.
        row(
            "cortex-agent-0123456789ab-a1-snap-5",
            serde_json::json!({ "cortex.machine.install": "0123456789abffff", "cortex.machine.agent": "a1", "cortex.machine.snapshot": "5" })
        ),
        // A home without the label is not the home.
        row("cortex-agent-0123456789ab-a1-home", serde_json::json!({})),
    ])
    .to_string();
    assert_eq!(read_disk(&json, A1).unwrap(), Disk::default());
    // What goes with the machine is everything of its owner, and nothing else.
    let mine = volumes_of(&json, A1).unwrap();
    assert_eq!(mine.len(), 3, "{mine:?}");
}

#[test]
fn each_setting_decides_each_moment() {
    use AutoPoints::*;
    use MachineNetwork::{Approved, None as NoNet, Open};
    for network in [NoNet, Approved, Open] {
        assert_eq!(makes_point(Off, Moment::GiveBack, network), None);
        assert_eq!(makes_point(Off, Moment::FirstAction, network), None);
        for auto in [Risky, EveryRun] {
            assert_eq!(
                makes_point(auto, Moment::GiveBack, network),
                Some(PointTrigger::GiveBack)
            );
        }
        assert_eq!(
            makes_point(EveryRun, Moment::FirstAction, network),
            Some(PointTrigger::BeforeRun)
        );
    }
    assert_eq!(makes_point(Risky, Moment::FirstAction, NoNet), None);
    assert_eq!(
        makes_point(Risky, Moment::FirstAction, Approved),
        Some(PointTrigger::BeforeRun)
    );
    assert_eq!(
        makes_point(Risky, Moment::FirstAction, Open),
        Some(PointTrigger::BeforeRun)
    );
}

#[test]
fn the_settings_default_to_risky_and_five_and_stay_in_range() {
    let read: RestoreSettings = serde_json::from_str("{}").unwrap();
    assert_eq!(read, RestoreSettings::default());
    assert_eq!((read.auto, read.keep), (AutoPoints::Risky, 5));
    let clamp = |keep| RestoreSettings { keep, ..read }.clamped().keep;
    assert_eq!((clamp(0), clamp(7), clamp(200)), (1, 7, 20));
}

#[test]
fn retention_keeps_the_newest_automatic_points_and_every_manual_one() {
    use PointTrigger::*;
    let points = [
        point(8, BeforeRun),
        point(7, Manual),
        point(6, GiveBack),
        point(5, BeforeRestore),
        point(4, BeforeRun),
        point(3, BeforeRun),
        point(2, Manual),
        point(1, GiveBack),
    ];
    // Six automatic ones, five kept: the oldest goes; no manual one ever does.
    assert_eq!(to_prune(&points, 5, None), [1]);
    assert_eq!(to_prune(&points, 3, None), [1, 3, 4]);
    assert_eq!(to_prune(&points, 6, None), Vec::<u32>::new());
    // The point just gone back to stays, though it is the oldest.
    assert_eq!(to_prune(&points, 3, Some(1)), [3, 4]);
    assert_eq!(to_prune(&[], 5, None), Vec::<u32>::new());
}

#[test]
fn a_shared_copy_needs_the_reserve_and_a_full_one_the_size_too() {
    assert_eq!(space_needed(5 << 30, CopyKind::Shared), RESERVE);
    assert_eq!(space_needed(5 << 30, CopyKind::Full), 6 << 30);
    assert_eq!(space_needed(u64::MAX, CopyKind::Full), u64::MAX);
}

#[test]
fn du_and_stat_are_read() {
    assert_eq!(read_size("320141224\t/var/x/_data\n"), Some(320_141_224));
    assert_eq!(read_size("du: cannot access"), None);
    assert_eq!(read_free("142058321 4096\n"), Some(142_058_321 * 4096));
    assert_eq!(read_free("142058321"), None);
    assert_eq!(read_free(""), None);
}
