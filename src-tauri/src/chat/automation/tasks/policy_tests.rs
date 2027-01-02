//! R6.19: next runs every few hours and across daylight saving in Lisbon, missed runs that run
//! once (or not, as the task says), and Run now.

use super::*;
use chrono::Timelike;
use chrono_tz::Europe::Lisbon;

fn utc(raw: &str) -> DateTime<Utc> {
    raw.parse().unwrap()
}

fn task(frequency: Frequency) -> Task {
    Task {
        id: "t1".into(),
        title: "Brief".into(),
        prompt: "News".into(),
        frequency,
        agent_id: None,
        model: None,
        enabled: true,
        allow_changes: false,
        act_outside: None,
        act_outside_asked: None,
        saved_by_person: false,
        connections: Vec::new(),
        created_at: Utc::now(),
        last_run: None,
        last_conversation: None,
        last_status: None,
        next_run: None,
        seen: None,
        reply_in: None,
        webhook: None,
        comments: Vec::new(),
        policy: RunPolicy::default(),
        runs: Vec::new(),
    }
}

/// A saved task whose next run was due at `due` (as if the computer was off since).
fn saved_due(dir: &Path, mut t: Task, due: DateTime<Utc>) {
    t.next_run = Some(due);
    store(dir, &[t]).unwrap();
}

fn daily() -> Frequency {
    Frequency::Daily {
        time: "09:00".into(),
    }
}

#[test]
fn every_few_hours_runs_on_multiples_of_its_interval() {
    let every = |every, minute| Frequency::Hourly { every, minute };
    // 10:00 in Lisbon in winter is 10:00 UTC.
    let after = utc("2027-01-11T10:00:00Z");
    let next = |f: &Frequency, after| next_run_in(f, after, Lisbon).unwrap().unwrap();
    assert_eq!(next(&every(3, 15), after), utc("2027-01-11T12:15:00Z"));
    assert_eq!(next(&every(1, 0), after), utc("2027-01-11T11:00:00Z"));
    assert_eq!(next(&every(12, 30), after), utc("2027-01-11T12:30:00Z"));
    // After the last slot of the day comes midnight.
    assert_eq!(
        next(&every(6, 0), utc("2027-01-11T18:00:00Z")),
        utc("2027-01-12T00:00:00Z")
    );
    for bad in [every(5, 0), every(0, 0), every(2, 60)] {
        assert!(next_run_in(&bad, after, Lisbon).is_err(), "{bad:?}");
    }
    assert_eq!(describe(&every(1, 5)), "Hourly at minute 5");
    assert_eq!(describe(&every(3, 15)), "Every 3 hours at minute 15");
}

#[test]
fn daily_runs_follow_lisbon_across_daylight_saving() {
    let at = |time: &str| Frequency::Daily { time: time.into() };
    let next = |f: &Frequency, after| next_run_in(f, after, Lisbon).unwrap().unwrap();
    // 28 March 2027: 01:00 becomes 02:00, so 01:30 does not exist that night. The run comes at
    // the first valid instant (02:00 summer time, 01:00 UTC), and at 01:30 the night after.
    let spring = utc("2027-03-27T12:00:00Z");
    let first = next(&at("01:30"), spring);
    assert_eq!(first, utc("2027-03-28T01:00:00Z"));
    assert_eq!(next(&at("01:30"), first), utc("2027-03-29T00:30:00Z"));
    // 9:00 is 9:00 UTC before the change and 8:00 UTC after it.
    assert_eq!(next(&at("09:00"), spring), utc("2027-03-28T08:00:00Z"));
    // 31 October 2027: 02:00 becomes 01:00, so 01:30 happens twice; it runs once.
    let autumn = utc("2027-10-30T12:00:00Z");
    let first = next(&at("01:30"), autumn);
    assert_eq!(first, utc("2027-10-31T00:30:00Z"));
    assert_eq!(next(&at("01:30"), first), utc("2027-11-01T01:30:00Z"));
    // Local wall time stays 01:30 on both sides.
    for t in [first, utc("2027-11-01T01:30:00Z")] {
        let local = t.with_timezone(&Lisbon);
        assert_eq!((local.hour(), local.minute()), (1, 30));
    }
}

#[test]
fn hourly_runs_keep_every_real_hour_across_daylight_saving() {
    let hourly = Frequency::Hourly {
        every: 1,
        minute: 30,
    };
    let mut at = utc("2027-03-28T00:00:00Z");
    let mut seen = Vec::new();
    for _ in 0..4 {
        at = next_run_in(&hourly, at, Lisbon).unwrap().unwrap();
        seen.push(at);
    }
    // 00:30 winter, then 01:30 is skipped: 02:30 summer (01:30 UTC), 03:30, 04:30.
    assert_eq!(
        seen,
        [
            utc("2027-03-28T00:30:00Z"),
            utc("2027-03-28T01:30:00Z"),
            utc("2027-03-28T02:30:00Z"),
            utc("2027-03-28T03:30:00Z"),
        ]
    );
}

/// The plan's check: a run missed while the computer was off runs only once at the start.
#[test]
fn a_missed_run_runs_only_once_at_startup() {
    let dir = tempfile::tempdir().unwrap();
    let now = Utc::now();
    // Due three days ago: three daily slots passed, with "once" so age does not matter.
    let mut t = task(daily());
    t.policy.missed = MissedRuns::Once;
    saved_due(dir.path(), t, now - chrono::Duration::days(3));
    let started = take_due(dir.path(), now);
    assert_eq!(started.len(), 1, "one run, not one per missed day");
    assert!(take_due(dir.path(), now).is_empty());
    assert!(take_due(dir.path(), now + chrono::Duration::seconds(30)).is_empty());
    let saved = &load(dir.path())[0];
    assert_eq!(saved.last_status, Some(TaskStatus::Running));
    assert!(saved.next_run.unwrap() > now, "the next run is from now");
}

#[test]
fn by_default_a_run_missed_by_less_than_a_day_runs_once_and_an_older_one_does_not() {
    let dir = tempfile::tempdir().unwrap();
    let now = Utc::now();
    saved_due(dir.path(), task(daily()), now - chrono::Duration::hours(5));
    assert_eq!(take_due(dir.path(), now).len(), 1);
    saved_due(dir.path(), task(daily()), now - chrono::Duration::hours(30));
    assert!(take_due(dir.path(), now).is_empty());
    let saved = &load(dir.path())[0];
    assert_eq!(saved.last_status, Some(TaskStatus::Skipped));
    assert_eq!(saved.last_run, None);
    assert!(saved.enabled && saved.next_run.unwrap() > now);
}

#[test]
fn skip_waits_for_the_next_time_but_a_slightly_late_tick_still_runs() {
    let dir = tempfile::tempdir().unwrap();
    let now = Utc::now();
    let mut t = task(daily());
    t.policy.missed = MissedRuns::Skip;
    saved_due(dir.path(), t.clone(), now - chrono::Duration::hours(2));
    assert!(take_due(dir.path(), now).is_empty());
    let saved = &load(dir.path())[0];
    assert_eq!(saved.last_status, Some(TaskStatus::Skipped));
    assert!(saved.next_run.unwrap() > now);
    assert!(take_due(dir.path(), now).is_empty(), "nothing left to run");
    // Found a minute late (the scheduler's own tick), it is not missed.
    saved_due(dir.path(), t, now - chrono::Duration::minutes(1));
    assert_eq!(take_due(dir.path(), now).len(), 1);
}

#[test]
fn within_n_hours_and_a_skipped_one_time_task_ends() {
    let dir = tempfile::tempdir().unwrap();
    let now = Utc::now();
    let mut t = task(daily());
    t.policy.missed = MissedRuns::Within { hours: 3 };
    saved_due(dir.path(), t.clone(), now - chrono::Duration::hours(2));
    assert_eq!(take_due(dir.path(), now).len(), 1);
    saved_due(dir.path(), t, now - chrono::Duration::hours(4));
    assert!(take_due(dir.path(), now).is_empty());
    let mut once = task(Frequency::Once {
        date: "2020-01-01".into(),
        time: "09:00".into(),
    });
    once.policy.missed = MissedRuns::Skip;
    saved_due(dir.path(), once, now - chrono::Duration::days(1));
    assert!(take_due(dir.path(), now).is_empty());
    let saved = &load(dir.path())[0];
    assert!(!saved.enabled, "a missed one-time task is over");
    assert_eq!(saved.last_status, Some(TaskStatus::Skipped));
}

#[test]
fn run_now_leaves_the_schedule_alone_and_refuses_a_second_run() {
    let dir = tempfile::tempdir().unwrap();
    save(dir.path(), task(daily())).unwrap();
    let before = load(dir.path())[0].clone();
    let started = start_now(dir.path(), "t1", |_| false).unwrap();
    assert_eq!(started.id, "t1");
    let after = &load(dir.path())[0];
    assert_eq!(after.next_run, before.next_run);
    assert!(after.enabled);
    assert_eq!(after.last_status, Some(TaskStatus::Running));
    assert!(start_now(dir.path(), "t1", |task| task == "t1").is_err());
    assert!(start_now(dir.path(), "nope", |_| false).is_err());
}

#[test]
fn the_policy_reads_back_with_defaults_and_its_wait_is_bounded() {
    let t: Task = serde_json::from_value(serde_json::json!({
        "id": "t1", "title": "x", "prompt": "y",
        "frequency": { "kind": "hourly", "every": 2 },
        "createdAt": "2026-12-17T10:00:00Z",
    }))
    .unwrap();
    assert_eq!(t.policy, RunPolicy::default());
    assert_eq!(t.policy.missed, MissedRuns::Within { hours: 24 });
    assert_eq!(
        t.frequency,
        Frequency::Hourly {
            every: 2,
            minute: 0
        }
    );
    let policy: RunPolicy = serde_json::from_value(serde_json::json!({
        "missed": { "kind": "skip" }, "onApproval": "refuse", "waitHours": 1000,
    }))
    .unwrap();
    assert_eq!(policy.on_approval, OnApproval::Refuse);
    assert_eq!(policy.wait(), std::time::Duration::from_secs(168 * 3600));
    assert!(!policy.keep_awake);
    for (text, status) in [
        ("\"skipped\"", TaskStatus::Skipped),
        ("\"timed_out\"", TaskStatus::TimedOut),
    ] {
        assert_eq!(serde_json::from_str::<TaskStatus>(text).unwrap(), status);
        assert_eq!(serde_json::to_string(&status).unwrap(), text);
    }
}
