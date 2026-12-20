//! Civil dates, current permissions and links from real local records.
use super::*;
use chrono::Duration;
use project_tasks::stored::{self, Author, Owner};

fn chat(dir: &Path, id: &str) -> store::Conversation {
    let mut c = store::Conversation::new(id.into(), None, None);
    c.title = "Hidden from the index".into();
    store::save_conversation(dir, &c).unwrap();
    c
}

#[test]
fn private_deleted_and_missing_sources_leave_no_counts() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let mut c = chat(dir, "c");
    c.temporary = true;
    submitted(dir, &c, "temp");
    c.temporary = false;
    c.confidential = true;
    submitted(dir, &c, "secret");
    assert!(month(dir, None, None, 0).unwrap().since.is_none());
    c.confidential = false;
    submitted(dir, &c, "first");
    submitted(dir, &c, "again");
    started(dir, &c, "run", None, None);
    started(dir, &c, "run", None, None);
    let result = month(dir, None, None, 0).unwrap();
    assert_eq!(result.items.len(), 2);
    assert_eq!(result.days[&result.today].runs, 1);
    assert!(
        !std::fs::read_to_string(store::chat_dir(dir).join("activity-days.json"))
            .unwrap()
            .contains(&c.title)
    );
    c.confidential = true;
    store::save_conversation(dir, &c).unwrap();
    assert!(month(dir, None, None, 0).unwrap().days.is_empty());
    let mut c = chat(dir, "deleted");
    submitted(dir, &c, "gone");
    store::delete_conversation(dir, &c.id).unwrap();
    c.id = "missing".into();
    submitted(dir, &c, "missing");
    assert!(month(dir, None, None, 0).unwrap().days.is_empty());
    index::change(dir, |h| {
        assert!(h.events.is_empty());
        ((), false)
    })
    .unwrap();
}

fn project(id: &str) -> store::Project {
    serde_json::from_value(serde_json::json!({"id":id,"name":id})).unwrap()
}

#[test]
fn moves_do_not_transfer_history_and_failed_changes_do_not_count() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let a = project("one");
    let b = project("two");
    store::save_projects(dir, &[a.clone(), b.clone()]).unwrap();
    let mut c = chat(dir, "c");
    c.project_id = Some(a.id.clone());
    submitted(dir, &c, "turn");
    c.project_id = Some(b.id.clone());
    store::save_conversation(dir, &c).unwrap();
    for p in [&a, &b] {
        assert!(month(dir, None, Some(p.id.clone()), 0)
            .unwrap()
            .items
            .is_empty());
    }
    assert_eq!(
        month(dir, None, None, 0).unwrap().items[0].project.as_ref(),
        Some(&b.id)
    );
    let store = ArtifactStore::local(dir);
    let owner = Owner::Project(&a);
    assert!(
        stored::update(&store, owner, Author::Person, "Failed", |l| l.set_done(
            "missing",
            true,
            Utc::now()
        ))
        .is_err()
    );
    let (id, _) = stored::update(&store, owner, Author::Person, "Added", |l| {
        l.add("Task", Default::default(), Default::default(), Utc::now())
    })
    .unwrap();
    stored::update(&store, owner, Author::Person, "Completed", |l| {
        l.set_done(&id, true, Utc::now())
    })
    .unwrap();
    let result = month(dir, None, Some(a.id.clone()), 0).unwrap();
    assert_eq!(result.items.len(), 1);
    assert_eq!(result.items[0].id, id);
    stored::update(&store, owner, Author::Person, "Deleted", |l| l.remove(&id)).unwrap();
    assert!(month(dir, None, Some(a.id), 0).unwrap().items.is_empty());
}

#[test]
fn midnight_and_both_dst_changes_follow_the_current_zone() {
    let zone = chrono_tz::Europe::Berlin;
    let year = Utc::now().year() + 1;
    for (m, hours) in [(3, 23), (10, 25)] {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let mut day = NaiveDate::from_ymd_opt(year, m, 31).unwrap();
        while day.weekday() != chrono::Weekday::Sun {
            day = day.pred_opt().unwrap();
        }
        let midnight = zone
            .from_local_datetime(&day.and_hms_opt(0, 0, 0).unwrap())
            .unwrap()
            .with_timezone(&Utc);
        let next = midnight + Duration::hours(hours);
        for (i, t) in [
            midnight - Duration::seconds(1),
            midnight,
            next - Duration::seconds(1),
            next,
        ]
        .into_iter()
        .enumerate()
        {
            let id = i.to_string();
            let mut c = chat(dir, &id);
            c.updated_at = t;
            submitted(dir, &c, &id);
        }
        let get = |zone: &chrono_tz::Tz| {
            query(dir, Some(day), None, 0, next + Duration::days(1), zone)
                .unwrap()
                .items
                .into_iter()
                .map(|r| r.id)
                .collect::<Vec<_>>()
        };
        assert_eq!(get(&zone), ["2", "1"]);
        assert_eq!(get(&chrono_tz::UTC), ["3", "2"]);
    }
}

#[test]
fn bounded_pages_retention_and_incomplete_history() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let mut c = chat(dir, "c");
    c.updated_at = Utc::now() - Duration::days(367);
    submitted(dir, &c, "expired");
    for i in 0..=PAGE {
        started(dir, &c, &i.to_string(), None, None);
    }
    let first = month(dir, None, None, 0).unwrap();
    assert_eq!(first.items.len(), PAGE);
    assert!(first.more);
    let last = month(dir, None, None, PAGE).unwrap();
    assert_eq!(last.items.len(), 1);
    assert!(!last.more);
    assert!(month(
        dir,
        Some(Local::now().date_naive() + Duration::days(1)),
        None,
        0
    )
    .is_err());
    let path = store::chat_dir(dir).join("activity-days.json");
    let bytes = std::fs::read(&path).unwrap();
    std::fs::write(&path, "broken").unwrap();
    submitted(dir, &c, "failed");
    assert!(month(dir, None, None, 0).is_err());
    std::fs::write(path, bytes).unwrap();
    assert!(month(dir, None, None, 0).unwrap().incomplete);
    index::change(dir, |h| {
        assert_eq!(h.events.len(), PAGE + 1);
        ((), false)
    })
    .unwrap();
}
