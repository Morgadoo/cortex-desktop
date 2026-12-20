//! Signal boundaries and progress that must be left alone.
use super::*;
use serde_json::json;

fn check(v: Verdict, step: usize, warn: usize, stop: usize, signal: Signal) {
    if step == warn {
        assert!(
            matches!(v, Verdict::Nudge(ref n) if n.contains(NUDGE_MARK)),
            "{v:?}"
        );
    } else if step == stop {
        assert_eq!(v, Verdict::Stop(signal));
    } else {
        assert_eq!(v, Verdict::Fine, "step {step}");
    }
}

#[test]
fn same_call_ignores_key_order_whitespace_and_success() {
    let mut g = StuckGuard::default();
    let a = json!({"path":" a ","items":[" x"]});
    let b = json!({"items":["x "],"path":"a"});
    for i in 1..=6 {
        let failed = i % 2 == 0;
        let v = g.record(
            "fs_edit",
            if failed { &a } else { &b },
            &i.to_string(),
            failed,
            None,
        );
        if i == 3 {
            assert!(
                matches!(&v,Verdict::Nudge(n) if n.contains("`fs_edit`") && n.contains("3 times"))
            );
        }
        check(v, i, 3, 6, Signal::Repeat);
    }
    assert_eq!(
        g.record("fs_edit", &json!({"path":"b"}), "", true, None),
        Verdict::Fine
    );
    assert_eq!(g.record("fs_read", &b, "", false, None), Verdict::Fine);
}

#[test]
fn two_and_three_call_cycles_require_matching_results() {
    for period in [2, 3] {
        let mut g = StuckGuard::default();
        for i in 1..=18 {
            let args = json!({"path":format!("file{}",i%period)});
            check(
                g.record("read", &args, &args.to_string(), false, None),
                i,
                12,
                18,
                Signal::Cycle,
            );
        }
        assert_eq!(
            g.record("read", &json!({"path":"file1"}), "changed", false, None),
            Verdict::Fine
        );
    }
}

#[test]
fn growing_build_output_is_safe_until_it_freezes() {
    for tool in [
        "terminal_read",
        "terminal_output",
        "wait_for_job",
        "job__wait",
    ] {
        let mut g = StuckGuard::default();
        for i in 1..100 {
            assert_eq!(
                g.record(tool, &json!({}), &"x".repeat(i), false, None),
                Verdict::Fine
            );
        }
        for i in 1..=6 {
            check(
                g.record(tool, &json!({}), "frozen", false, None),
                i,
                3,
                6,
                Signal::Repeat,
            );
        }
    }
}

#[test]
fn only_new_resources_or_changes_reset_idle() {
    let mut g = StuckGuard::default();
    for i in 0..100 {
        assert_eq!(
            g.record("read", &json!({"path":i.to_string()}), "", false, None),
            Verdict::Fine
        );
    }
    for changed in [false, true] {
        let v = g.record(
            "bash__run",
            &json!({"command":"make"}),
            "",
            false,
            Some(changed),
        );
        assert_eq!(v, Verdict::Fine);
        for i in 1..=80 {
            let v = if i % 2 == 0 {
                g.record(
                    "run",
                    &json!({"command":" make ","timeout":i}),
                    "",
                    false,
                    Some(false),
                )
            } else {
                g.record("read", &json!({"path":i.to_string()}), "", false, None)
            };
            check(v, i, 40, 80, Signal::Idle);
        }
    }
}

#[test]
fn edit_test_fix_with_changing_results_is_healthy() {
    let mut g = StuckGuard::default();
    for i in 0..100 {
        assert_eq!(
            g.record(
                "filesystem__fs_edit",
                &json!({"path":"a"}),
                "ok",
                false,
                Some(true)
            ),
            Verdict::Fine
        );
        assert_eq!(
            g.record(
                "bash__run",
                &json!({"command":"test"}),
                &i.to_string(),
                true,
                Some(false)
            ),
            Verdict::Fine
        );
    }
}

#[test]
fn tools_and_substantive_answers_break_announcements() {
    let mut g = StuckGuard::default();
    g.answer(true);
    g.answer(false);
    assert_eq!(g.answer(true), Verdict::Fine);
    g.record("read", &json!({}), "", false, None);
    for i in 1..=4 {
        check(g.answer(true), i, 2, 4, Signal::Announcement);
    }
}
