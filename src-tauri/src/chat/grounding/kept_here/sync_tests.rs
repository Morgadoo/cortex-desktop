//! The confidential memories and pages in the sync (R5.10): in order, whole when two devices changed
//! them, encrypted with the rest, and never named as something foreign or left out.

use cortex_artifacts::Classification::{self, Confidential, Internal};

use super::*;
use crate::chat::kept_here;
use crate::chat::knowledge::{self, Page};
use crate::chat::memory::{self, Memories};
use crate::chat::sync::{self, Report};

const KEPT: [&str; 2] = [
    "chat/canvases/confidential-memories.json",
    "chat/canvases/confidential-knowledge.json",
];
const OPEN: [&str; 2] = ["chat/memories.json", "chat/knowledge.json"];

/// A sync folder that the devices of a test share.
struct Shared {
    folder: tempfile::TempDir,
    key: [u8; 32],
}

impl Shared {
    fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let key = sync::unlock(&folder.path().join(sync::DIR_NAME), "a passphrase").unwrap();
        Self { folder, key }
    }

    fn sync(&self, dir: &tempfile::TempDir) -> Report {
        let remote = self.folder.path().join(sync::DIR_NAME);
        let report = sync::sync_once(dir.path(), &remote, &self.key);
        assert!(report.errors.is_empty(), "{report:?}");
        report
    }

    /// All that is in it now, to be put back later.
    fn copy(&self) -> Vec<(std::path::PathBuf, Vec<u8>)> {
        let items = self.folder.path().join(sync::DIR_NAME).join("items");
        let files = std::fs::read_dir(items).unwrap().map(|e| e.unwrap().path());
        files
            .map(|f| (f.clone(), std::fs::read(f).unwrap()))
            .collect()
    }
}

fn device() -> tempfile::TempDir {
    tempfile::tempdir().unwrap()
}

fn text(dir: &Path, rel: &str) -> Option<String> {
    crate::chat::at_rest::read_to_string(dir.join(rel)).ok()
}

/// Saves the memory `text` and a page with that title, and gives their ids.
fn add(dir: &Path, text: &str) -> [String; 2] {
    let add = |m: &mut Memories| memory::add(m, text, "user");
    let fact = kept_here::change(dir, add).unwrap().1.id;
    let page = knowledge::write(dir, None, text, text, "user", &[]).unwrap();
    [fact, page.id]
}

fn mark(dir: &Path, [fact, page]: &[String; 2], class: Classification) {
    assert!(kept_here::classify::<Memories>(dir, fact, class).unwrap());
    assert!(kept_here::classify::<Vec<Page>>(dir, page, class).unwrap());
}

fn now(dir: &Path, [fact, page]: &[String; 2]) -> [Option<Classification>; 2] {
    let memories = memory::load(dir).items;
    let pages = knowledge::load(dir);
    [
        memories
            .iter()
            .find(|m| m.id == *fact)
            .map(|m| m.class.now()),
        pages.iter().find(|p| p.id == *page).map(|p| p.class.now()),
    ]
}

const STAYS: [Option<Classification>; 2] = [Some(Confidential); 2];

fn dated(dir: &Path, seconds: u64) {
    let date = std::time::SystemTime::now() + std::time::Duration::from_secs(seconds);
    for rel in KEPT.iter().chain(&OPEN) {
        if let Ok(file) = std::fs::File::options().write(true).open(dir.join(rel)) {
            file.set_modified(date).unwrap();
        }
    }
}

#[test]
fn a_class_goes_to_the_other_device_and_an_earlier_copy_undoes_nothing() {
    let shared = Shared::new();
    let (a, b) = (device(), device());
    let one = add(a.path(), "Earns MARKER");
    shared.sync(&a);
    shared.sync(&b);
    let before = shared.copy();
    mark(a.path(), &one, Confidential);
    for dir in [&a, &b] {
        let report = shared.sync(dir);
        assert!(report.conflicts.is_empty() && report.extra.is_empty() && report.unread.is_empty());
    }
    assert_eq!(now(b.path(), &one), STAYS);
    for (kept, open) in KEPT.iter().zip(OPEN) {
        assert!(text(b.path(), kept).unwrap().contains("MARKER"));
        assert!(!text(b.path(), open).unwrap().contains("MARKER"));
    }
    assert!(before.len() > OPEN.len());
    for (file, item) in &before {
        std::fs::write(file, item).unwrap();
    }
    for dir in [&b, &a] {
        shared.sync(dir);
        assert_eq!(now(dir.path(), &one), STAYS);
        assert!(!text(dir.path(), OPEN[0]).unwrap().contains("MARKER"));
    }
    // And back again, when the person opens it on the other one.
    mark(b.path(), &one, Internal);
    shared.sync(&b);
    shared.sync(&a);
    assert_eq!(now(a.path(), &one), [Some(Internal); 2]);
    assert_eq!(shared.sync(&b), Report::default());
}

/// Each device marked another entry before they synced: both stay confidential on both, whichever
/// is the later one, and nothing is lost.
#[test]
fn marks_made_on_two_devices_are_both_kept() {
    for a_is_later in [true, false] {
        let shared = Shared::new();
        let (a, b) = (device(), device());
        let (one, two) = (add(a.path(), "Earns MARKER"), add(a.path(), "Owes MARKER"));
        let third = add(a.path(), "Likes tea");
        mark(a.path(), &third, Confidential);
        shared.sync(&a);
        shared.sync(&b);
        mark(a.path(), &one, Confidential);
        mark(b.path(), &two, Confidential);
        dated(if a_is_later { a.path() } else { b.path() }, 60);
        // What is joined on one device is sent by its next sync.
        for dir in [&a, &b, &a, &b, &a, &b] {
            shared.sync(dir);
        }
        for dir in [&a, &b] {
            for entry in [&one, &two, &third] {
                assert_eq!(now(dir.path(), entry), STAYS, "{a_is_later}");
            }
        }
        for dir in [&a, &b, &a] {
            assert!(shared.sync(dir).conflicts.is_empty(), "settled");
        }
    }
}

/// The same entry changed on both: one is in use, still confidential, and the other is set aside.
#[test]
fn an_entry_changed_on_two_devices_is_kept_twice() {
    let shared = Shared::new();
    let (a, b) = (device(), device());
    let one = add(a.path(), "Earns MARKER");
    mark(a.path(), &one, Confidential);
    shared.sync(&a);
    shared.sync(&b);
    for (dir, text) in [(&a, "Earns AAA"), (&b, "Earns BBB")] {
        let set = |m: &mut Memories| memory::replace(m, &one[0], text, "user", None, false);
        kept_here::change(dir.path(), set).unwrap();
        knowledge::write(dir.path(), Some(&one[1]), "Pay", text, "user", &[]).unwrap();
    }
    shared.sync(&a);
    let report = shared.sync(&b);
    // The versions of both lists are set aside too; these are the lists themselves, by name.
    let aside = KEPT.map(|rel| {
        let of = |name: &&String| name.ends_with(&format!("/{rel}"));
        let found: Vec<&String> = report.kept.iter().filter(of).collect();
        assert_eq!(found.len(), 1, "{rel}: {report:?}");
        text(b.path(), found[0]).unwrap()
    });
    shared.sync(&a);
    assert_eq!(now(a.path(), &one), STAYS);
    for (rel, other) in KEPT.iter().zip(aside) {
        let stays = text(b.path(), rel).unwrap();
        assert!(stays.contains("AAA") != stays.contains("BBB"));
        assert!(other.contains("AAA") != stays.contains("AAA"));
        assert_eq!(text(a.path(), rel).unwrap(), stays);
    }
}

/// A device that never synced, where another one has confidential entries already.
#[test]
fn a_device_that_joins_keeps_and_opens_none() {
    let shared = Shared::new();
    let (a, joining) = (device(), device());
    let (one, mine) = (
        add(a.path(), "Earns MARKER"),
        add(joining.path(), "Owes MARKER"),
    );
    mark(a.path(), &one, Confidential);
    mark(joining.path(), &mine, Confidential);
    dated(joining.path(), 60);
    for dir in [&a, &joining, &a, &joining, &a] {
        shared.sync(dir);
    }
    for dir in [&a, &joining] {
        assert_eq!(
            (now(dir.path(), &one), now(dir.path(), &mine)),
            (STAYS, STAYS)
        );
    }
}

#[test]
fn a_deleted_file_of_them_is_a_deletion_and_not_a_foreign_file() {
    let shared = Shared::new();
    let (a, b) = (device(), device());
    let one = add(a.path(), "Earns MARKER");
    mark(a.path(), &one, Confidential);
    shared.sync(&a);
    shared.sync(&b);
    std::fs::remove_file(a.path().join(KEPT[0])).unwrap();
    assert_eq!(shared.sync(&a).deleted, 1);
    assert_eq!(shared.sync(&b).deleted, 1);
    assert_eq!(now(b.path(), &one), [None, Some(Confidential)]);
}

/// Encryption turned on, also when it stopped halfway and is finished at the next start; and the sync
/// carries what is inside.
#[test]
fn they_are_encrypted_with_the_rest() {
    use crate::chat::at_rest;
    if !crate::chat::audit::isolated("they_are_encrypted_with_the_rest") {
        return;
    }
    let dir = device();
    let root = dir.path();
    let one = add(root, "Earns MARKER");
    mark(root, &one, Confidential);
    let raw = |rel: &str| std::fs::read(root.join(rel)).unwrap();
    let sealed = || KEPT.iter().all(|rel| raw(rel).starts_with(at_rest::MAGIC));
    let plain = KEPT.map(raw);
    assert!(!sealed());
    let key = [7; 32];
    at_rest::enable_with(root, key).unwrap();
    assert!(sealed() && at_rest::status(root).waiting.is_empty());
    assert_eq!(now(root, &one), STAYS);
    // As it is when it stops halfway.
    std::fs::write(
        root.join("chat/encryption.json"),
        r#"{"enabled":true,"finished":false}"#,
    )
    .unwrap();
    for (rel, bytes) in KEPT.iter().zip(&plain) {
        std::fs::write(root.join(rel), bytes).unwrap();
    }
    at_rest::unlock(root.to_owned(), Some(key));
    let status = at_rest::status(root);
    assert!(sealed() && status.encrypted_at_start == 2 && status.waiting.is_empty());
    assert_eq!(status.plain, 0);
    assert_eq!(now(root, &one), STAYS);
    let shared = Shared::new();
    let other = device();
    shared.sync(&dir);
    shared.sync(&other);
    assert_eq!(now(other.path(), &one), STAYS);
    // A plain copy that came from elsewhere since waits for the person, and nothing is written over it.
    std::fs::write(root.join(KEPT[0]), &plain[0]).unwrap();
    assert_eq!(at_rest::status(root).waiting, [KEPT[0]]);
    assert!(memory::load(root).items.is_empty());
    let two = |m: &mut Memories| memory::add(m, "Likes tea", "user");
    let id = kept_here::change(root, two).unwrap().1.id;
    assert!(kept_here::classify::<Memories>(root, &id, Confidential).is_err());
    assert_eq!(raw(KEPT[0]), plain[0]);
    at_rest::accept(root, &[KEPT[0].to_string()]).unwrap();
    assert_eq!(now(root, &one), STAYS);
}

/// One device opens an entry while the other one changes the open list: it is in use, or the person is
/// told where it was set aside.
#[test]
fn an_entry_opened_here_while_the_list_changes_there_is_not_gone() {
    for a_is_later in [true, false] {
        let shared = Shared::new();
        let (a, b) = (device(), device());
        let one = add(a.path(), "Earns MARKER");
        mark(a.path(), &one, Confidential);
        shared.sync(&a);
        shared.sync(&b);
        mark(a.path(), &one, Internal);
        add(b.path(), "Likes tea");
        dated(if a_is_later { a.path() } else { b.path() }, 60);
        shared.sync(&a);
        let report = shared.sync(&b);
        shared.sync(&a);
        for dir in [&a, &b] {
            let used = now(dir.path(), &one).iter().all(Option::is_some);
            let aside = report.kept.iter().filter_map(|rel| text(b.path(), rel));
            let aside = aside.filter(|text| text.contains("MARKER")).count();
            assert!(used || aside > 0);
        }
    }
}

/// What the joining costs: an entry deleted here while the other device marks another one.
#[test]
fn an_entry_deleted_while_the_other_device_marks_one() {
    let shared = Shared::new();
    let (a, b) = (device(), device());
    let (one, two) = (add(a.path(), "Earns MARKER"), add(a.path(), "Owes MARKER"));
    mark(a.path(), &one, Confidential);
    shared.sync(&a);
    shared.sync(&b);
    let delete = |m: &mut Memories| Ok(memory::remove(m, &one[0]));
    kept_here::change(a.path(), delete).unwrap();
    knowledge::delete(a.path(), &one[1]).unwrap();
    mark(b.path(), &two, Confidential);
    for dir in [&a, &b, &a, &b, &a, &b] {
        shared.sync(dir);
    }
    for dir in [&a, &b] {
        assert!(now(dir.path(), &one)
            .iter()
            .all(|class| *class != Some(Internal)));
        assert_eq!(now(dir.path(), &two), STAYS);
    }
}

/// The lists and the versions of them that sync set aside are Cortex's own: encrypted when encryption
/// is turned on, named when one could not be, and a plain copy that comes later waits for the person.
#[cfg(unix)]
#[test]
fn encryption_treats_them_as_the_ordinary_lists() {
    use crate::chat::at_rest;
    use std::os::unix::fs::PermissionsExt as _;
    if !crate::chat::audit::isolated("encryption_treats_them_as_the_ordinary_lists") {
        return;
    }
    let shared = Shared::new();
    let (a, b) = (device(), device());
    let one = add(a.path(), "Earns MARKER");
    mark(a.path(), &one, Confidential);
    shared.sync(&a);
    shared.sync(&b);
    for (dir, text) in [(&a, "Earns AAA"), (&b, "Earns BBB")] {
        let set = |m: &mut Memories| memory::replace(m, &one[0], text, "user", None, false);
        kept_here::change(dir.path(), set).unwrap();
        knowledge::write(dir.path(), Some(&one[1]), "Pay", text, "user", &[]).unwrap();
    }
    shared.sync(&a);
    let aside = shared.sync(&b).kept;
    let of_lists = |name: &&String| KEPT.iter().any(|rel| name.ends_with(&format!("/{rel}")));
    let mut ours: Vec<String> = aside.iter().filter(of_lists).cloned().collect();
    assert_eq!(ours.len(), 2, "{aside:?}");
    ours.extend(KEPT.map(String::from));
    ours.sort();
    let root = b.path();
    let raw = |rel: &String| std::fs::read(root.join(rel)).unwrap();
    let sealed = |rel: &String| raw(rel).starts_with(at_rest::MAGIC);
    let plain: Vec<Vec<u8>> = ours.iter().map(raw).collect();
    assert!(!ours.iter().any(sealed));
    let writable = |on: bool| {
        for rel in &ours {
            let folder = root.join(rel).parent().unwrap().to_owned();
            let mode = std::fs::Permissions::from_mode(if on { 0o700 } else { 0o500 });
            std::fs::set_permissions(folder, mode).unwrap();
        }
    };
    writable(false);
    if std::fs::write(root.join("chat/canvases/probe"), "").is_ok() {
        return writable(true); // An administrator can write anywhere.
    }
    let key = [7; 32];
    assert!(at_rest::enable_with(root, key).is_err());
    let mut failed: Vec<String> = at_rest::status(root)
        .failed
        .into_iter()
        .map(|f| f.path)
        .collect();
    failed.sort();
    assert_eq!(failed, ours);
    writable(true);
    at_rest::unlock(root.to_owned(), Some(key));
    assert!(ours.iter().all(sealed) && at_rest::status(root).failed.is_empty());
    for (rel, bytes) in ours.iter().zip(&plain) {
        std::fs::write(root.join(rel), bytes).unwrap();
    }
    for _ in 0..2 {
        assert_eq!(at_rest::status(root).waiting, ours);
        assert!(!ours.iter().any(sealed));
        assert!(memory::load(root).items.is_empty() && knowledge::load(root).is_empty());
        at_rest::unlock(root.to_owned(), Some(key));
    }
    at_rest::accept(root, &ours).unwrap();
    assert!(ours.iter().all(sealed) && at_rest::status(root).waiting.is_empty());
    assert_eq!(now(root, &one), STAYS);
}

/// A confidential list that was damaged is taken from the other device. What was marked here since the
/// last sync is in no list then; it comes back from the versions, as confidential as it was.
#[test]
fn a_damaged_confidential_list_opens_nothing() {
    use crate::chat::versions;
    for damage in ["", "[{\"id\""] {
        let shared = Shared::new();
        let (a, b) = (device(), device());
        let (one, two) = (add(a.path(), "Earns MARKER"), add(a.path(), "Owes MARKER"));
        mark(a.path(), &one, Confidential);
        shared.sync(&a);
        shared.sync(&b);
        let before = ["memories", "knowledge"].map(|kind| {
            let id = if kind == "memories" { "all" } else { "pages" };
            let all = versions::list(a.path(), kind, id).unwrap();
            (kind, id, all.len())
        });
        mark(a.path(), &two, Confidential);
        for rel in KEPT {
            std::fs::write(a.path().join(rel), damage).unwrap();
        }
        assert_eq!(shared.sync(&a).mended.len(), 2);
        shared.sync(&b);
        for dir in [&a, &b] {
            assert_eq!(now(dir.path(), &one), STAYS);
            assert_eq!(now(dir.path(), &two), [None, None]);
        }
        // Each version from before the second mark.
        for (kind, id, count) in before {
            let all = versions::list(a.path(), kind, id).unwrap();
            let earlier = all[all.len() - count..].iter();
            let has_it = earlier.filter(|v| v.value.to_string().contains("Owes"));
            let mut put_back = 0;
            for version in has_it {
                let value = version.value.clone();
                let done = match kind {
                    "memories" => {
                        restore::<Memories>(a.path(), serde_json::from_value(value).unwrap())
                    }
                    _ => restore::<Vec<Page>>(a.path(), serde_json::from_value(value).unwrap()),
                };
                done.unwrap();
                let class = now(a.path(), &two)[usize::from(kind == "knowledge")];
                assert_eq!(class, Some(Confidential), "{kind}");
                put_back += 1;
            }
            assert!(put_back > 0, "{kind}");
        }
    }
}

const CHATS: &str = "chat/canvases/confidential-chats.json";

fn save_chat(dir: &Path, id: &str, confidential: bool) {
    let mut chat = store::Conversation::new(id.into(), None, None);
    chat.confidential = confidential;
    store::save_conversation(dir, &chat).unwrap();
}

fn chat_stays(dir: &tempfile::TempDir, id: &str) -> bool {
    Chats::now(dir.path()).stay([id])
}

/// The other device had an older copy of the chat, still open: the id tells it, in the same sync that
/// takes the chat away, and after that copy is gone for good.
#[test]
fn a_chat_deleted_elsewhere_is_known_by_its_id() {
    let shared = Shared::new();
    let (a, b) = (device(), device());
    save_chat(a.path(), "one", false);
    shared.sync(&a);
    shared.sync(&b);
    save_chat(a.path(), "one", true);
    assert!(chat_stays(&a, "one") && !chat_stays(&b, "one"));
    kept_here::delete_chat(a.path(), "one").unwrap();
    shared.sync(&a);
    shared.sync(&b);
    assert!(store::is_gone(b.path(), "one"));
    assert!(chat_stays(&b, "one"), "the copy in its trash was open");
    for dir in [&a, &b] {
        kept_here::delete_chats_forever(dir.path(), None).unwrap();
        assert!(chat_stays(dir, "one"));
    }
}

/// The deletion came without the list, as from an earlier Cortex: this device adds the id itself, and
/// gives it to the others.
#[test]
fn a_device_adds_the_id_of_a_chat_that_a_sync_deleted() {
    let shared = Shared::new();
    let (a, b) = (device(), device());
    save_chat(a.path(), "one", true);
    shared.sync(&a);
    shared.sync(&b);
    store::delete_conversation(a.path(), "one").unwrap();
    std::fs::remove_dir_all(a.path().join("chat/trash")).unwrap();
    shared.sync(&a);
    shared.sync(&b);
    assert!(store::is_gone(b.path(), "one") && text(b.path(), CHATS).is_none());
    assert!(chat_stays(&b, "one") && !chat_stays(&a, "one"));
    kept_here::delete_chats_forever(b.path(), None).unwrap();
    assert!(chat_stays(&b, "one"));
    shared.sync(&b);
    shared.sync(&a);
    assert!(chat_stays(&a, "one"));
}

/// Both devices deleted a chat before they synced: both ids are kept.
#[test]
fn ids_added_on_two_devices_are_joined() {
    let shared = Shared::new();
    let (a, b) = (device(), device());
    for (dir, id) in [(&a, "one"), (&b, "two")] {
        save_chat(dir.path(), id, true);
        kept_here::delete_chat(dir.path(), id).unwrap();
        kept_here::delete_chats_forever(dir.path(), None).unwrap();
    }
    for dir in [&a, &b, &a, &b, &a] {
        shared.sync(dir);
    }
    for dir in [&a, &b] {
        let listed = text(dir.path(), CHATS).unwrap();
        assert!(listed.contains("one") && listed.contains("two"), "{listed}");
        assert!(chat_stays(dir, "one") && chat_stays(dir, "two"));
    }
}

/// The list was damaged: until it is whole again each chat that is gone counts as confidential, and the
/// good copy of the other device takes its place. A chat still in the trash is added to it again.
#[test]
fn a_damaged_list_of_chats_opens_nothing_and_is_mended() {
    for damage in ["", "[{\"id\""] {
        let shared = Shared::new();
        let (a, b) = (device(), device());
        save_chat(a.path(), "one", true);
        kept_here::delete_chat(a.path(), "one").unwrap();
        kept_here::delete_chats_forever(a.path(), None).unwrap();
        shared.sync(&a);
        shared.sync(&b);
        save_chat(a.path(), "two", true);
        kept_here::delete_chat(a.path(), "two").unwrap();
        std::fs::write(a.path().join(CHATS), damage).unwrap();
        assert!(["one", "two", "gone"].iter().all(|id| chat_stays(&a, id)));
        assert!(kept_here::delete_chats_forever(a.path(), None).is_err());
        let mended = shared.sync(&a).mended;
        assert!(
            mended.len() == 1 && mended[0].ends_with(CHATS),
            "{mended:?}"
        );
        assert!(chat_stays(&a, "one") && chat_stays(&a, "two") && !chat_stays(&a, "gone"));
        kept_here::delete_chats_forever(a.path(), None).unwrap();
        shared.sync(&a);
        shared.sync(&b);
        for dir in [&a, &b] {
            assert!(chat_stays(dir, "one") && chat_stays(dir, "two"));
        }
    }
}

#[test]
fn the_list_of_chats_is_encrypted_with_the_rest() {
    use crate::chat::at_rest;
    if !crate::chat::audit::isolated("the_list_of_chats_is_encrypted_with_the_rest") {
        return;
    }
    let dir = device();
    let root = dir.path();
    let go = |id: &str| {
        save_chat(root, id, true);
        kept_here::delete_chat(root, id).unwrap();
        kept_here::delete_chats_forever(root, None).unwrap();
    };
    go("one");
    at_rest::enable_with(root, [7; 32]).unwrap();
    let sealed = || {
        std::fs::read(root.join(CHATS))
            .unwrap()
            .starts_with(at_rest::MAGIC)
    };
    assert!(sealed() && chat_stays(&dir, "one"));
    go("two");
    assert!(sealed() && at_rest::status(root).waiting.is_empty());
    assert!(chat_stays(&dir, "one") && chat_stays(&dir, "two") && !chat_stays(&dir, "gone"));
}
