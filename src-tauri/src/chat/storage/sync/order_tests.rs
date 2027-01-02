//! Sync over a shared folder where earlier copies come back, and files that change on two devices.

use super::tests::{device, text};
use super::*;

const MEMORIES: &str = "chat/memories.json";
const CHAT: &str = "chat/conversations/c1.json";

pub(super) struct Shared {
    folder: tempfile::TempDir,
    key: [u8; 32],
}

impl Shared {
    pub(super) fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let key = unlock(&folder.path().join(DIR_NAME), "synthetic sync fixture").unwrap();
        Self { folder, key }
    }

    pub(super) fn sync(&self, dir: &tempfile::TempDir) -> Report {
        let report = sync_once(dir.path(), &self.folder.path().join(DIR_NAME), &self.key);
        assert!(report.errors.is_empty(), "{report:?}");
        report
    }

    pub(super) fn place(&self) -> PathBuf {
        self.folder.path().join(DIR_NAME)
    }

    pub(super) fn key(&self) -> [u8; 32] {
        self.key
    }

    fn item(&self, rel: &str) -> PathBuf {
        let items = self.folder.path().join(DIR_NAME).join(ITEMS);
        items.join(item_name(&self.key, rel))
    }

    /// The item of `rel` as it is now, to be put back later.
    fn copy(&self, rel: &str) -> Vec<u8> {
        std::fs::read(self.item(rel)).unwrap()
    }

    fn put_back(&self, rel: &str, item: &[u8]) {
        std::fs::write(self.item(rel), item).unwrap();
    }

    /// Changes the item of `rel` with the shared key.
    pub(super) fn edit(&self, rel: &str, change: impl FnOnce(&mut serde_json::Value)) {
        let plain = open(&self.key, &self.copy(rel)).unwrap();
        let mut item: serde_json::Value = serde_json::from_slice(&plain).unwrap();
        change(&mut item);
        let sealed = seal(&self.key, &serde_json::to_vec(&item).unwrap()).unwrap();
        self.put_back(rel, &sealed);
    }
}

pub(super) fn write(dir: &tempfile::TempDir, rel: &str, text: &str) {
    let path = dir.path().join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    crate::chat::at_rest::write(path, text).unwrap();
}

pub(super) fn delete(dir: &tempfile::TempDir, rel: &str) {
    std::fs::remove_file(dir.path().join(rel)).unwrap();
}

/// Sets the date of a file, in seconds from now.
fn dated(dir: &tempfile::TempDir, rel: &str, seconds: i64) {
    let now = std::time::SystemTime::now();
    let by = std::time::Duration::from_secs(seconds.unsigned_abs());
    let date = if seconds < 0 { now - by } else { now + by };
    let file = std::fs::File::options()
        .write(true)
        .open(dir.path().join(rel))
        .unwrap();
    file.set_modified(date).unwrap();
}

/// The files under `rel`, and what they hold.
pub(super) fn all(dir: &tempfile::TempDir, rel: &str) -> Vec<String> {
    let mut found: Vec<String> = walkdir::WalkDir::new(dir.path().join(rel))
        .into_iter()
        .flatten()
        .filter(|e| e.file_type().is_file())
        .map(|e| String::from_utf8_lossy(&std::fs::read(e.path()).unwrap()).into_owned())
        .collect();
    found.sort();
    found
}

#[test]
fn an_earlier_copy_put_back_changes_nothing() {
    for rel in [MEMORIES, CHAT] {
        let shared = Shared::new();
        let (a, b) = (device(&[(rel, "[1]")]), device(&[]));
        shared.sync(&a);
        shared.sync(&b);
        let first = shared.copy(rel);
        write(&a, rel, "[2]");
        shared.sync(&a);
        shared.sync(&b);
        let second = shared.copy(rel);
        // Also on a device whose clock says that its file is older than the copy.
        dated(&b, rel, -1_000_000);
        shared.put_back(rel, &first);
        let report = shared.sync(&b);
        assert_eq!((report.received, report.sent), (0, 1), "{report:?}");
        assert!(report.conflicts.is_empty());
        assert_eq!(text(b.path(), rel).unwrap(), "[2]");
        shared.sync(&a);
        assert_eq!(text(a.path(), rel).unwrap(), "[2]");
        // A deletion that was undone since, put back.
        delete(&a, rel);
        shared.sync(&a);
        shared.sync(&b);
        assert!(text(b.path(), rel).is_none());
        let deletion = shared.copy(rel);
        // Then the file from before the deletion: it does not come back.
        shared.put_back(rel, &second);
        assert_eq!(shared.sync(&b).received, 0);
        assert!(text(b.path(), rel).is_none());
        write(&b, rel, "[3]");
        shared.sync(&b);
        shared.sync(&a);
        shared.put_back(rel, &deletion);
        assert_eq!(shared.sync(&a).deleted, 0);
        assert_eq!(text(a.path(), rel).unwrap(), "[3]");
        assert_eq!(shared.sync(&b), Report::default());
    }
}

#[test]
fn a_file_changed_on_two_devices_is_kept_twice() {
    // Whichever is the later one, and whichever syncs first.
    for a_is_later in [true, false] {
        let shared = Shared::new();
        let (a, b) = (device(&[(MEMORIES, "[]")]), device(&[]));
        shared.sync(&a);
        shared.sync(&b);
        write(&a, MEMORIES, "[\"a\"]");
        write(&b, MEMORIES, "[\"b\"]");
        dated(&a, MEMORIES, if a_is_later { 60 } else { -60 });
        shared.sync(&a);
        let report = shared.sync(&b);
        assert_eq!(report.conflicts, [MEMORIES]);
        let (stays, other) = match a_is_later {
            true => ("[\"a\"]", "[\"b\"]"),
            false => ("[\"b\"]", "[\"a\"]"),
        };
        assert_eq!(text(b.path(), MEMORIES).unwrap(), stays);
        assert_eq!(text(b.path(), &report.kept[0]).unwrap(), other);
        assert!(report.kept[0].starts_with("chat/sync-kept/"));
        shared.sync(&a);
        assert_eq!(text(a.path(), MEMORIES).unwrap(), stays);
        // Settled: nothing is kept again.
        for dir in [&b, &a, &b] {
            assert_eq!(shared.sync(dir).conflicts.len(), 0);
        }
        assert_eq!(all(&b, "chat/sync-kept"), [other]);
    }
}

#[test]
fn a_chat_changed_on_two_devices_becomes_two_chats() {
    let shared = Shared::new();
    let chat = |says: &str| format!(r#"{{"id":"c1","title":"Trip","messages":["{says}"]}}"#);
    let (a, b) = (device(&[(CHAT, &chat("before"))]), device(&[]));
    shared.sync(&a);
    shared.sync(&b);
    write(&a, CHAT, &chat("from a"));
    write(&b, CHAT, &chat("from b"));
    dated(&a, CHAT, -60);
    shared.sync(&a);
    let report = shared.sync(&b);
    assert_eq!(
        (report.conflicts, report.kept),
        (vec![CHAT.into()], vec!["Trip (2)".into()])
    );
    // Both devices end with both chats.
    for dir in [&b, &a, &b] {
        shared.sync(dir);
    }
    assert_eq!(all(&a, "chat/conversations"), all(&b, "chat/conversations"));
    let chats = all(&a, "chat/conversations");
    assert_eq!(chats.len(), 2);
    for says in ["from a", "from b"] {
        assert!(chats.iter().any(|c| c.contains(says)), "{chats:?}");
    }
    for file in std::fs::read_dir(a.path().join("chat/conversations")).unwrap() {
        let file = file.unwrap();
        let read = std::fs::read_to_string(file.path()).unwrap();
        let chat: serde_json::Value = serde_json::from_str(&read).unwrap();
        let name = file.file_name().to_string_lossy().into_owned();
        assert_eq!(name, format!("{}.json", chat["id"].as_str().unwrap()));
    }
}

#[test]
fn a_change_outlives_a_deletion_on_another_device() {
    for a_deletes in [true, false] {
        let shared = Shared::new();
        let (a, b) = (device(&[(MEMORIES, "[]")]), device(&[]));
        shared.sync(&a);
        shared.sync(&b);
        let (deletes, writes) = if a_deletes { (&a, &b) } else { (&b, &a) };
        delete(deletes, MEMORIES);
        write(writes, MEMORIES, "[1]");
        for dir in [&a, &b, &a, &b] {
            shared.sync(dir);
        }
        for dir in [&a, &b] {
            assert_eq!(text(dir.path(), MEMORIES).unwrap(), "[1]");
        }
    }
}

/// An item that does not say what it came after, as those of an earlier version.
#[test]
fn an_item_without_counts_undoes_nothing() {
    for (deleted, kept) in [(false, 1), (true, 0)] {
        let shared = Shared::new();
        let a = device(&[(MEMORIES, "[1]")]);
        shared.sync(&a);
        write(&a, MEMORIES, "[2]");
        shared.sync(&a);
        shared.edit(MEMORIES, |item| {
            let content = base64::engine::general_purpose::STANDARD.encode(b"[0]");
            item.as_object_mut().unwrap().remove("counts");
            item["modified"] = 1.into();
            item["deleted"] = deleted.into();
            item["hash"] = if deleted {
                "".into()
            } else {
                sha256(b"[0]").into()
            };
            item["content"] = if deleted { "".into() } else { content.into() };
        });
        let report = shared.sync(&a);
        assert_eq!((report.deleted, report.kept.len()), (0, kept), "{report:?}");
        assert_eq!(text(a.path(), MEMORIES).unwrap(), "[2]");
        let empty = device(&[]);
        shared.sync(&empty);
        assert_eq!(text(empty.path(), MEMORIES).unwrap(), "[2]");
    }
}

/// The state is lost (a crash before it was written, a restored folder): nothing is undone.
#[test]
fn a_lost_state_loses_no_change() {
    let shared = Shared::new();
    let (a, b) = (device(&[(MEMORIES, "[1]")]), device(&[]));
    shared.sync(&a);
    let before = std::fs::read(state_path(a.path())).unwrap();
    write(&a, MEMORIES, "[2]");
    shared.sync(&a);
    shared.sync(&b);
    // The state from before the last sync, and a change made since.
    std::fs::write(state_path(a.path()), before).unwrap();
    assert_eq!(
        shared.sync(&a).conflicts.len(),
        0,
        "the same file is no conflict"
    );
    write(&a, MEMORIES, "[3]");
    std::fs::remove_file(state_path(a.path())).unwrap();
    write(&b, MEMORIES, "[4]");
    shared.sync(&b);
    let report = shared.sync(&a);
    assert_eq!(report.conflicts, [MEMORIES]);
    let mut versions = all(&a, "chat/sync-kept");
    versions.push(text(a.path(), MEMORIES).unwrap());
    versions.sort();
    assert_eq!(versions, ["[3]", "[4]"]);
}

/// What is only about the list of chats, or about when something was opened, makes no second chat
/// and no copy to look at.
#[test]
fn small_differences_do_not_make_a_second_chat() {
    let opened = "chat/artifact-store/opened.json";
    let shared = Shared::new();
    let chat = |title: &str| format!(r#"{{"id":"c1","title":"{title}","messages":["hi"]}}"#);
    let at = |id: &str, day: u8| format!(r#""{id}":"2026-12-{day}T10:00:00Z""#);
    let (a, b) = (
        device(&[(CHAT, &chat("Trip")), (opened, "{}")]),
        device(&[]),
    );
    shared.sync(&a);
    shared.sync(&b);
    write(&a, CHAT, &chat("From a"));
    write(&b, CHAT, &chat("From b"));
    write(&a, opened, &format!("{{{},{}}}", at("x", 20), at("y", 21)));
    write(&b, opened, &format!("{{{},{}}}", at("x", 22), at("z", 19)));
    shared.sync(&a);
    let report = shared.sync(&b);
    assert_eq!(report.conflicts, [CHAT]);
    assert!(report.kept[0].starts_with("chat/sync-kept/"), "{report:?}");
    for dir in [&b, &a, &b, &a] {
        assert!(shared.sync(dir).conflicts.is_empty());
    }
    let all_times = format!("{{{},{},{}}}", at("x", 22), at("y", 21), at("z", 19));
    for dir in [&a, &b] {
        assert_eq!(all(dir, "chat/conversations").len(), 1);
        assert_eq!(text(dir.path(), opened).unwrap(), all_times);
    }
}

/// What a sync service leaves when two devices write one item before it mirrors either.
#[test]
fn a_file_with_another_name_is_left_and_the_rest_syncs() {
    let shared = Shared::new();
    let (a, b) = (device(&[(MEMORIES, "[]")]), device(&[]));
    shared.sync(&a);
    shared.sync(&b);
    let before = shared.copy(MEMORIES);
    write(&b, MEMORIES, "[\"b\"]");
    shared.sync(&b);
    let of_b = shared.copy(MEMORIES);
    shared.put_back(MEMORIES, &before);
    write(&a, MEMORIES, "[\"a\"]");
    dated(&a, MEMORIES, 60);
    shared.sync(&a);
    let item = shared.item(MEMORIES);
    let id = item.file_stem().unwrap().to_string_lossy();
    let names = [
        format!("{id} (1).cortex"),
        format!("{id} (conflicted copy 2026-12-31).cortex"),
        format!("{id}.sync-conflict-20261231-101500-ABCDEFG.cortex"),
    ];
    // From the middle: some disks list files as they were made, others the newest first.
    for name in names[1..].iter().chain(&names[..1]) {
        std::fs::write(item.with_file_name(name), &of_b).unwrap();
    }
    write(&a, CHAT, "[1]");
    assert_eq!(shared.sync(&a).extra, names);
    let report = shared.sync(&b);
    assert_eq!(report.kept.len(), 1, "both versions are here: {report:?}");
    assert_eq!(text(b.path(), &report.kept[0]).unwrap(), "[\"b\"]");
    assert_eq!(text(b.path(), MEMORIES).unwrap(), "[\"a\"]");
    assert_eq!(text(b.path(), CHAT).unwrap(), "[1]");
    assert!(names.iter().all(|name| item.with_file_name(name).exists()));
    // Nor is an item of a kind that only a newer Cortex syncs one to delete.
    let newer = "chat/of-a-newer-cortex.json";
    shared.put_back(newer, &shared.copy(MEMORIES));
    shared.edit(newer, |item| item["path"] = newer.into());
    let report = shared.sync(&a);
    assert_eq!(report.extra.len(), 3, "{report:?}");
    assert!(shared.item(newer).exists() && text(a.path(), newer).is_none());
    // One in the place of another item still stops it: that item is not missing.
    std::fs::copy(&item, shared.item(CHAT)).unwrap();
    let remote = shared.folder.path().join(DIR_NAME);
    let report = sync_once(a.path(), &remote, &shared.key);
    assert_eq!((report.errors.len(), report.sent), (1, 0), "{report:?}");
}

#[test]
fn a_copied_data_folder_counts_as_another_device() {
    let shared = Shared::new();
    let desktop = device(&[(MEMORIES, "[0]")]);
    if versions::mark_of(desktop.path()).is_none() {
        return; // This file system cannot tell a copy.
    }
    for n in 1..4 {
        write(&desktop, MEMORIES, &format!("[{n}]"));
        shared.sync(&desktop);
    }
    // The laptop starts from a copy of the whole folder.
    let laptop = device(&[]);
    std::fs::create_dir_all(laptop.path().join("chat")).unwrap();
    for file in [MEMORIES, "chat/sync-state.json"] {
        std::fs::copy(desktop.path().join(file), laptop.path().join(file)).unwrap();
    }
    assert_eq!(shared.sync(&laptop).conflicts.len(), 0, "nothing changed");
    // Without the service between them, one changes it once and the other twice.
    let before = shared.copy(MEMORIES);
    write(&laptop, MEMORIES, "[\"laptop\"]");
    dated(&laptop, MEMORIES, -60);
    shared.sync(&laptop);
    shared.put_back(MEMORIES, &before);
    for text in ["[\"desktop\"]", "[\"desktop again\"]"] {
        write(&desktop, MEMORIES, text);
        shared.sync(&desktop);
    }
    let report = shared.sync(&laptop);
    assert_eq!(report.kept.len(), 1, "{report:?}");
    assert_eq!(
        text(laptop.path(), &report.kept[0]).unwrap(),
        "[\"laptop\"]"
    );
}

fn chat(title: &str, messages: &[&str]) -> String {
    let said = serde_json::to_string(messages).unwrap();
    format!(r#"{{"id":"c1","title":"{title}","messages":{said}}}"#)
}

/// Puts the state of `dir` as an earlier Cortex kept it: a hash for each file.
fn earlier_state(dir: &tempfile::TempDir) {
    let path = state_path(dir.path());
    let read = std::fs::read_to_string(&path).unwrap();
    let state: serde_json::Value = serde_json::from_str(&read).unwrap();
    let synced: BTreeMap<&String, &serde_json::Value> = state["files"]
        .as_object()
        .unwrap()
        .iter()
        .filter(|(_, version)| version["hash"].is_string())
        .map(|(path, version)| (path, &version["hash"]))
        .collect();
    let earlier = serde_json::json!({ "store": state["store"], "synced": synced });
    std::fs::write(path, earlier.to_string()).unwrap();
}

/// Takes the counts out of the item of `rel`, as an earlier Cortex writes it.
fn without_counts(shared: &Shared, rel: &str) {
    shared.edit(rel, |item| {
        item.as_object_mut().unwrap().remove("counts");
    });
}

#[test]
fn the_first_sync_after_updating_makes_no_second_chat() {
    let other = "chat/conversations/c2.json";
    let gone = "chat/conversations/c3.json";
    let shared = Shared::new();
    let start = chat("Trip", &["hi"]);
    let (a, b) = (
        device(&[(CHAT, &start), (other, &start), (gone, &start)]),
        device(&[]),
    );
    shared.sync(&a);
    shared.sync(&b);
    // B goes on with one chat; A, meanwhile, with another, and deletes the third.
    write(&b, CHAT, &chat("Trip", &["hi", "from b"]));
    shared.sync(&b);
    write(&a, other, &chat("Trip", &["hi", "from a"]));
    delete(&a, gone);
    for dir in [&a, &b] {
        earlier_state(dir);
    }
    for rel in [CHAT, other, gone] {
        without_counts(&shared, rel);
    }
    for dir in [&a, &b, &a, &b] {
        let report = shared.sync(dir);
        assert!(report.kept.is_empty(), "{report:?}");
    }
    for dir in [&a, &b] {
        assert_eq!(all(dir, "chat/conversations").len(), 2);
        let read = |rel| text(dir.path(), rel).unwrap();
        assert_eq!(read(CHAT), chat("Trip", &["hi", "from b"]));
        assert_eq!(read(other), chat("Trip", &["hi", "from a"]));
    }
}

#[test]
fn a_chat_that_only_went_on_is_one_chat() {
    let shared = Shared::new();
    let a = device(&[(CHAT, &chat("Trip", &["hi"]))]);
    shared.sync(&a);
    // An earlier Cortex on another device goes on with it, more than once.
    for messages in [&["hi", "1"][..], &["hi", "1", "2"]] {
        let longer = chat("Trip", messages);
        shared.edit(CHAT, |item| {
            item.as_object_mut().unwrap().remove("counts");
            item["modified"] = 1.into();
            item["hash"] = sha256(longer.as_bytes()).into();
            item["content"] = base64::engine::general_purpose::STANDARD
                .encode(&longer)
                .into();
        });
        assert!(shared.sync(&a).kept.is_empty());
        assert_eq!(text(a.path(), CHAT).unwrap(), longer);
    }
    // What the person changed besides, or other words, is not lost.
    let one = chat("Trip", &["hi"]);
    for (other, order) in [
        (
            chat("Trip", &["hi", "more"]),
            Some(std::cmp::Ordering::Less),
        ),
        (chat("Trip", &["other", "more"]), None),
        (chat("Another name", &["hi", "more"]), None),
        (
            one.replace("}", r#","unread":true}"#),
            Some(std::cmp::Ordering::Equal),
        ),
        (one.replace("}", r#","tags":["home"]}"#), None),
        (one.replace("}", r#","cutThoughts":[[1,{}]]}"#), None),
        // A reply was stopped while it thought, and the chat went on.
        (
            chat("Trip", &["hi", "more"]).replace("}", r#","cutThoughts":[[1,{}]]}"#),
            Some(std::cmp::Ordering::Less),
        ),
    ] {
        let found = kept::went_on(CHAT, one.as_bytes(), other.as_bytes());
        assert_eq!(found, order, "{other}");
    }
    assert!(kept::went_on(MEMORIES, one.as_bytes(), one.as_bytes()).is_none());
}

#[test]
fn a_device_that_joins_adds_its_records_and_replaces_none() {
    let list = |path: &str, records: &str| match path {
        MEMORIES => format!(r#"{{"enabled":true,"items":[{records}]}}"#),
        _ => format!("[{records}]"),
    };
    let ids = |dir: &tempfile::TempDir, path: &str| {
        let read: serde_json::Value =
            serde_json::from_str(&text(dir.path(), path).unwrap()).unwrap();
        let records = read
            .get("items")
            .unwrap_or(&read)
            .as_array()
            .unwrap()
            .clone();
        let id = |r: &serde_json::Value| r["id"].as_str().unwrap().to_string();
        records.iter().map(id).collect::<Vec<_>>()
    };
    let lists = [
        MEMORIES,
        "chat/projects.json",
        "chat/agents.json",
        "chat/knowledge.json",
    ];
    for path in lists {
        let shared = Shared::new();
        let (one, two) = (r#"{"id":"1","name":"one"}"#, r#"{"id":"2","name":"two"}"#);
        let a = device(&[(path, &list(path, &format!("{one},{two}")))]);
        shared.sync(&a);
        let joining = device(&[(path, &list(path, r#"{"id":"3","name":"mine"}"#))]);
        dated(&joining, path, 60);
        let report = shared.sync(&joining);
        assert!(report.kept.is_empty(), "nothing is lost: {report:?}");
        for dir in [&joining, &a] {
            shared.sync(dir);
        }
        for dir in [&a, &joining] {
            assert_eq!(ids(dir, path), ["1", "2", "3"], "{path}");
        }
        // Its own version of a record that is there is set aside, and said.
        let other = r#"{"id":"1","name":"another"}"#;
        let joining = device(&[(path, &list(path, other))]);
        dated(&joining, path, 60);
        let report = shared.sync(&joining);
        assert_eq!(report.kept.len(), 1);
        let kept = text(joining.path(), &report.kept[0]).unwrap();
        assert!(kept.contains("another"));
        assert!(!text(joining.path(), path).unwrap().contains("another"));
        // From then on it is one of the devices: what it removes is removed.
        write(&joining, path, &list(path, one));
        shared.sync(&joining);
        shared.sync(&a);
        assert_eq!(ids(&a, path), ["1"]);
    }
    // So is what it had chosen around the list.
    let shared = Shared::new();
    let off = r#"{"enabled":false,"items":[]}"#;
    let (a, joining) = (
        device(&[(MEMORIES, &list(MEMORIES, ""))]),
        device(&[(MEMORIES, off)]),
    );
    shared.sync(&a);
    let report = shared.sync(&joining);
    assert_eq!(text(joining.path(), &report.kept[0]).unwrap(), off);
    let instructions = "chat/instructions.json";
    let shared = Shared::new();
    let a = device(&[(instructions, r#"{"custom":"ours"}"#)]);
    let joining = device(&[(instructions, r#"{"custom":"mine"}"#)]);
    dated(&joining, instructions, 60);
    shared.sync(&a);
    let report = shared.sync(&joining);
    assert!(text(joining.path(), instructions).unwrap().contains("ours"));
    let kept = text(joining.path(), &report.kept[0]).unwrap();
    assert!(kept.contains("mine"));
}

#[test]
fn what_is_set_aside_from_an_artifact_is_encrypted_with_the_switch_off() {
    use crate::chat::at_rest;
    if !crate::chat::audit::isolated(
        "what_is_set_aside_from_an_artifact_is_encrypted_with_the_switch_off",
    ) {
        return;
    }
    let dir = device(&[]);
    at_rest::unlock(dir.path().to_owned(), Some([7; 32]));
    assert!(!at_rest::marker(dir.path()).enabled);
    let place = Place::open(dir.path()).unwrap();
    let keep = |path| kept::keep(dir.path(), &place, path, b"words", b"").unwrap();
    let artifact = dir
        .path()
        .join(keep("chat/artifact-store/artifacts/2026/x/source/a.md"));
    let raw = std::fs::read(&artifact).unwrap();
    assert!(raw.starts_with(at_rest::MAGIC));
    assert_eq!(at_rest::read(&artifact).unwrap(), b"words");
    // The rest follows the switch, so the person can read it.
    let memories = dir.path().join(keep(MEMORIES));
    assert_eq!(std::fs::read(memories).unwrap(), b"words");
}

/// A turn read the chat before the other device's messages arrive, and saves all of it after.
#[test]
fn a_chat_that_is_answering_waits_for_the_next_sync() {
    let shared = Shared::new();
    let (a, b) = (device(&[(CHAT, &chat("Trip", &["hi"]))]), device(&[]));
    shared.sync(&a);
    shared.sync(&b);
    let remote = shared.folder.path().join(DIR_NAME);
    write(&b, CHAT, &chat("Trip", &["hi", "from b"]));
    write(&b, MEMORIES, "[]");
    shared.sync(&b);
    let state = crate::chat::ChatState::default();
    let _turn = state.begin("c1").unwrap();
    let none = HashSet::new();
    let other = HashSet::from(["c1".to_string()]);
    for (here, elsewhere) in [(Some(&state), &none), (None, &other)] {
        let answering = Answering { here, elsewhere };
        sync_with(a.path(), &remote, &shared.key, answering);
        assert_eq!(text(a.path(), CHAT).unwrap(), chat("Trip", &["hi"]));
        assert!(text(a.path(), MEMORIES).is_some(), "the rest syncs");
    }
    write(&a, CHAT, &chat("Trip", &["hi", "from a"]));
    state.finish("c1");
    let answering = Answering {
        here: Some(&state),
        elsewhere: &none,
    };
    let report = sync_with(a.path(), &remote, &shared.key, answering);
    assert_eq!(report.kept.len(), 1, "{report:?}");
    let chats = all(&a, "chat/conversations").join("");
    assert!(chats.contains("from a") && chats.contains("from b"));
}

/// An earlier Cortex does not know what a chat's tools read, and drops it from the chats it saves.
/// The text is still in the messages, so the chat that stays and the one set aside both keep the ids.
#[test]
fn what_the_tools_of_a_chat_read_survives_an_earlier_cortex() {
    const READ: &str = "01890a5d-ac96-774b-bcce-b302099a8057";
    let knows = |text: &str| {
        text.replacen(
            "\"messages\"",
            &format!(r#""toolsRead":{{"artifacts":["{READ}"]}},"messages""#),
            1,
        )
    };
    let went_on = chat("Trip", &["hi", "the plan", "more"]);
    let other = chat("Trip", &["hi", "the plan", "other"]);
    let ours = chat("Trip", &["hi", "the plan"]);
    for (mine, theirs, chats) in [
        (knows(&ours), went_on.clone(), 1),
        (went_on.clone(), knows(&ours), 1),
        (knows(&ours), ours.clone(), 1),
        (knows(&went_on), other.clone(), 2),
        (went_on.clone(), knows(&other), 2),
    ] {
        let shared = Shared::new();
        let a = device(&[(CHAT, &chat("Trip", &["hi"]))]);
        shared.sync(&a);
        write(&a, CHAT, &mine);
        shared.edit(CHAT, |item| {
            item.as_object_mut().unwrap().remove("counts");
            item["modified"] = (now_ms() + 60_000).into();
            item["hash"] = sha256(theirs.as_bytes()).into();
            item["content"] = base64::engine::general_purpose::STANDARD
                .encode(&theirs)
                .into();
        });
        let b = device(&[]);
        for dir in [&a, &a, &b, &a] {
            shared.sync(dir);
        }
        for dir in [&a, &b] {
            let found = all(dir, "chat/conversations");
            assert_eq!(found.len(), chats, "{mine} / {theirs}");
            assert!(found.iter().all(|c| c.contains(READ)), "{found:?}");
        }
        assert_eq!(shared.sync(&b), Report::default(), "settled");
    }
}

/// Messages deleted on one device, while the other did nothing or went on with the chat.
#[test]
fn deleted_messages_go_on_the_other_device_unless_it_went_on() {
    use crate::chat::store;
    use rig_core::completion::message::Message;
    const READ: &str = "01890a5d-ac96-774b-bcce-b302099a8057";
    let add = |chat: &mut store::Conversation, text: &str| {
        chat.times.push((chat.messages.len(), chrono::Utc::now()));
        chat.messages.push(Message::user(text));
        chat.messages.push(Message::assistant(text));
    };
    let asked = |dir: &tempfile::TempDir, id: &str| -> Vec<String> {
        let chat = store::load_conversation(dir.path(), id).unwrap();
        // What the tools read for a deleted message still decides which model may read the chat.
        assert!(chat.tools_read.artifacts.contains(READ));
        let turns = store::view(&chat).turns.into_iter();
        turns
            .filter(|t| t.role == "user")
            .map(|t| match &t.parts[0] {
                store::Part::Text { text } => text.clone(),
                _ => String::new(),
            })
            .collect()
    };
    for (deleted, goes_on, left, chats) in [
        ("a", false, &["b", "c"][..], 1),
        ("c", false, &["a", "b"], 1),
        // As a file that is deleted here and changed there: the longer chat stays.
        ("c", true, &["a", "b", "c", "d"], 1),
        // Neither has all that the other one says: both are kept.
        ("a", true, &["a", "b", "c", "d"], 2),
    ] {
        let shared = Shared::new();
        let (a, b) = (device(&[]), device(&[]));
        let mut chat = store::Conversation::new("c1".into(), None, None);
        chat.tools_read.artifacts.insert(READ.into());
        ["a", "b", "c"].iter().for_each(|text| add(&mut chat, text));
        store::save_conversation(a.path(), &chat).unwrap();
        shared.sync(&a);
        shared.sync(&b);
        let turns = store::view(&chat).turns;
        let at = ["a", "b", "c"].iter().position(|t| *t == deleted).unwrap();
        let shown = store::Shown {
            index: turns[2 * at].index,
            time: turns[2 * at].time,
            text: deleted.into(),
        };
        store::edit_conversation::<_, StoreError>(a.path(), "c1", |chat| {
            store::check_shown(chat, &[&shown])?;
            store::delete_exchange(chat, shown.index)
        })
        .unwrap();
        if goes_on {
            store::edit_conversation::<_, StoreError>(b.path(), "c1", |chat| {
                add(chat, "d");
                Ok(())
            })
            .unwrap();
        }
        // The third time takes a second chat to where the message was deleted.
        for dir in [&a, &b, &a, &b, &a, &b] {
            shared.sync(dir);
        }
        for dir in [&a, &b] {
            let ids: Vec<String> = cortex_store::index::list(dir.path())
                .into_iter()
                .map(|c| c.id)
                .collect();
            let all: BTreeSet<Vec<String>> = ids.iter().map(|id| asked(dir, id)).collect();
            assert_eq!(all.len(), chats, "{deleted} {goes_on}: {all:?}");
            assert!(all.iter().any(|one| one == left), "{deleted}: {all:?}");
            if chats == 2 {
                assert!(all.iter().any(|one| *one == ["b", "c"]), "{all:?}");
            }
        }
    }
}

const NOTES: &str = "skills/trip/notes.txt";

#[test]
fn the_largest_file_that_syncs_still_arrives() {
    let shared = Shared::new();
    let (a, b) = (device(&[]), device(&[]));
    let largest = "x".repeat(MAX_FILE as usize);
    write(&a, NOTES, &largest);
    assert_eq!(shared.sync(&a).sent, 1);
    assert_eq!(shared.sync(&b).received, 1);
    assert!(text(b.path(), NOTES).is_some_and(|got| got == largest));
}

/// Neither the one that is too large nor the others are sent, taken or deleted, on any device.
#[test]
fn an_item_that_is_too_large_is_said_and_nothing_changes() {
    let shared = Shared::new();
    let (a, b) = (device(&[(NOTES, "packed"), (MEMORIES, "[]")]), device(&[]));
    shared.sync(&a);
    shared.sync(&b);
    let item = shared.item(NOTES);
    let good = shared.copy(NOTES);
    let file = std::fs::File::options().write(true).open(&item).unwrap();
    file.set_len(MAX_ITEM + 1).unwrap();
    write(&a, MEMORIES, "[1]");
    delete(&b, NOTES);
    let before = shared.copy(MEMORIES);
    for dir in [&a, &b] {
        let report = sync_once(dir.path(), &shared.place(), &shared.key());
        let name = item_name(&shared.key(), NOTES);
        assert_eq!(report.errors, [format!("{name}: {TOO_LARGE}")]);
        assert_eq!((report.sent, report.received, report.deleted), (0, 0, 0));
        assert_eq!(item.metadata().unwrap().len(), MAX_ITEM + 1);
        assert_eq!(shared.copy(MEMORIES), before);
    }
    assert_eq!(text(a.path(), NOTES).as_deref(), Some("packed"));
    // Once it is whole again, all goes on as it would have.
    shared.put_back(NOTES, &good);
    assert_eq!(shared.sync(&a).sent, 1);
    assert_eq!(shared.sync(&b).deleted, 1);
    assert_eq!(text(b.path(), MEMORIES).as_deref(), Some("[1]"));
}

/// The files have a size and hold nothing.
#[cfg(unix)]
#[test]
fn all_the_items_together_have_a_limit_and_other_files_do_not_count() {
    let shared = Shared::new();
    let a = device(&[(NOTES, "packed")]);
    shared.sync(&a);
    let sized = |name: String, size: u64| {
        let file = std::fs::File::create(shared.item(NOTES).with_file_name(name)).unwrap();
        file.set_len(size).unwrap();
    };
    sized("copy of an item.cortex".into(), 2 * place::MAX_ITEMS);
    assert_eq!(shared.sync(&a).extra.len(), 1);
    for n in 0..=place::MAX_ITEMS / MAX_ITEM {
        sized(format!("{n:040x}.cortex"), MAX_ITEM);
    }
    write(&a, NOTES, "unpacked");
    let before = shared.copy(NOTES);
    let report = sync_once(a.path(), &shared.place(), &shared.key());
    assert_eq!(report.errors, [TOO_MUCH]);
    assert_eq!((report.sent, report.received, report.deleted), (0, 0, 0));
    assert_eq!(shared.copy(NOTES), before);
}

/// Settings says both in the person's language.
#[test]
fn the_limits_are_listed_in_settings() {
    let page = include_str!("../../../../../webview/pages/app/settings/profile.ts");
    for said in [TOO_LARGE, TOO_MUCH] {
        assert!(page.contains(&format!("'{said}'")), "{said}");
    }
}
