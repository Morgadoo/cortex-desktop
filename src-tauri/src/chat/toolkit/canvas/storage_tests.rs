use super::*;
use crate::chat::canvas::{serve, write_kind};
use crate::chat::store::{save_conversation, Conversation};

/// Each save of a copy counts one more, as the script in the app does.
fn sequence() -> u64 {
    static SENT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    SENT.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1
}

fn app_in(dir: &Path, chat: &str, title: &str) -> String {
    let page = "<!doctype html><html><head></head><body>x</body></html>";
    write_kind(dir, chat, None, Some(title), page, "assistant", Some("app"))
        .unwrap()
        .id
}

fn values(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

fn page(dir: &Path, memory: &Memory, id: &str) -> String {
    let path = format!("/{id}/");
    let response = served(dir, memory, &path, serve(dir, &path));
    assert_eq!(response.status(), 200);
    String::from_utf8_lossy(response.body()).into_owned()
}

#[test]
fn an_app_page_starts_with_what_it_stored_and_nothing_of_another() {
    let dir = tempfile::tempdir().unwrap();
    let (dir, memory) = (dir.path(), Memory::default());
    let (mine, other) = (app_in(dir, "c", "Budget"), app_in(dir, "c", "Other"));
    let stored = values(&[("maio-77", "</script><b>500")]);
    assert_eq!(
        save(dir, &memory, &mine, "one", 0, sequence(), stored).unwrap(),
        SaveOutcome::Saved
    );
    let html = page(dir, &memory, &mine);
    assert!(
        html.starts_with("<!doctype html><html><head><script>"),
        "{html}"
    );
    assert!(html.contains(r#""maio-77":"\u003c/script>\u003cb>500""#));
    assert!(!page(dir, &memory, &other).contains("maio-77"));
    // An older version of the app gets the same data.
    let older = format!("/{mine}@1/");
    let response = served(dir, &memory, &older, serve(dir, &older));
    assert!(String::from_utf8_lossy(response.body()).contains("maio-77"));
    // While it is the only version it saves; once there is a newer one it only reads.
    assert!(String::from_utf8_lossy(response.body()).contains(r#""older":false"#));
    let newer = "<!doctype html><html><head></head><body>y</body></html>";
    write_kind(dir, "c", Some(&mine), None, newer, "assistant", Some("app")).unwrap();
    let response = served(dir, &memory, &older, serve(dir, &older));
    assert!(String::from_utf8_lossy(response.body()).contains(r#""older":true"#));
    assert!(page(dir, &memory, &mine).contains(r#""older":false"#));
    // Only pages of apps: the diagram frame's page is passed on as it is.
    let diagram = serve(dir, "/_diagram/");
    let passed = served(dir, &memory, "/_diagram/", serve(dir, "/_diagram/"));
    assert_eq!(passed.body(), diagram.body());
}

#[test]
fn a_copy_that_missed_a_save_does_not_write() {
    let dir = tempfile::tempdir().unwrap();
    let (dir, memory) = (dir.path(), Memory::default());
    let id = app_in(dir, "c", "Budget");
    let put = |copy, revision, v: &str| {
        save(
            dir,
            &memory,
            &id,
            copy,
            revision,
            sequence(),
            values(&[("a", v)]),
        )
        .unwrap()
    };
    assert_eq!(put("one", 0, "1"), SaveOutcome::Saved);
    // The same copy goes on from what it loaded.
    assert_eq!(put("one", 0, "2"), SaveOutcome::Saved);
    assert_eq!(put("two", 0, "old"), SaveOutcome::Stale);
    assert_eq!(size(dir, &memory, &id).unwrap(), 2);
    clear(dir, &memory, &id).unwrap();
    assert_eq!(put("one", 0, "back"), SaveOutcome::Stale);
    assert_eq!(size(dir, &memory, &id).unwrap(), 0);
}

#[test]
fn one_app_keeps_a_bounded_amount() {
    let dir = tempfile::tempdir().unwrap();
    let (dir, memory) = (dir.path(), Memory::default());
    let id = app_in(dir, "c", "Budget");
    let big = "x".repeat(APP_LIMIT);
    let full = save(
        dir,
        &memory,
        &id,
        "one",
        0,
        sequence(),
        values(&[("a", &big)]),
    )
    .unwrap();
    assert_eq!(full, SaveOutcome::Full);
    assert_eq!(size(dir, &memory, &id).unwrap(), 0);
    assert!(save(dir, &memory, "../x", "one", 0, sequence(), values(&[])).is_err());
}

#[test]
fn a_temporary_chats_app_writes_nothing_to_disk_and_deleting_takes_the_data() {
    let dir = tempfile::tempdir().unwrap();
    let (dir, memory) = (dir.path(), Memory::default());
    let mut chat = Conversation::new("t".into(), None, None);
    chat.temporary = true;
    save_conversation(dir, &chat).unwrap();
    let id = app_in(dir, "t", "Budget");
    let store = ArtifactStore::local(dir);
    let uuid: Uuid7 = id.parse().unwrap();
    let stored = values(&[("a", "1")]);
    save(dir, &memory, &id, "one", 0, sequence(), stored.clone()).unwrap();
    assert!(page(dir, &memory, &id).contains(r#""a":"1""#));
    assert_eq!(store.app_data(&uuid).unwrap(), AppData::default());
    // Once the chat is kept, the next save puts it on disk.
    chat.temporary = false;
    save_conversation(dir, &chat).unwrap();
    assert_eq!(
        save(dir, &memory, &id, "one", 0, sequence(), stored.clone()).unwrap(),
        SaveOutcome::Saved
    );
    assert_eq!(store.app_data(&uuid).unwrap().values, stored);
    store.delete(&uuid).unwrap();
    assert!(size(dir, &memory, &id).is_err());
}
