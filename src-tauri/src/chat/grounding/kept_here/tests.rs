//! Where a confidential memory is kept, what makes it confidential, and that no stop, other
//! Cortex or file that cannot be read loses it or opens it.

use cortex_artifacts::Classification::{Confidential, Internal};

use super::*;
use crate::chat::memory::{self, Filing, Memories};

const OPEN: &str = "chat/memories.json";
const KEPT: &str = "chat/canvases/confidential-memories.json";

fn text(dir: &Path, file: &str) -> String {
    crate::chat::at_rest::read_to_string(dir.join(file)).unwrap_or_default()
}

/// Saves a memory that came from `chat`, and gives its id.
fn add(dir: &Path, fact: &str, chat: Option<&str>) -> String {
    let filing = Filing {
        conversation: chat.map(str::to_string),
        ..Filing::default()
    };
    let add = |m: &mut Memories| memory::add_filed(m, fact, "assistant", filing);
    change(dir, add).unwrap().1.id
}

fn now(dir: &Path, id: &str) -> Classification {
    let memories = memory::load(dir);
    let found = memories.items.iter().filter(|m| m.id == id);
    let classes: Vec<_> = found.map(|m| m.class.now()).collect();
    assert_eq!(classes.len(), 1, "one entry, once");
    classes[0]
}

fn mark(dir: &Path, id: &str, class: Classification) -> Result<bool, ChatError> {
    classify::<Memories>(dir, id, class)
}

fn chat(dir: &Path, id: &str, confidential: bool) {
    let mut chat = store::Conversation::new(id.into(), None, None);
    chat.confidential = confidential;
    store::save_conversation(dir, &chat).unwrap();
}

fn for_new_content(dir: &Path, class: Classification) {
    let mut settings = crate::chat::privacy::load(dir);
    settings.default_classification = class;
    crate::chat::privacy::save(dir, &settings).unwrap();
}

#[test]
fn only_a_new_memory_takes_the_class_for_new_content() {
    let folder = tempfile::tempdir().unwrap();
    let dir = folder.path();
    let old = add(dir, "Likes tea", None);
    for_new_content(dir, Confidential);
    let new = add(dir, "Earns MARKER", None);
    assert_eq!((now(dir, &old), now(dir, &new)), (Internal, Confidential));
    assert!(text(dir, OPEN).contains("tea") && !text(dir, OPEN).contains("MARKER"));
    assert!(text(dir, KEPT).contains("MARKER") && !text(dir, KEPT).contains("tea"));
    // What the person chose counts from then on.
    for_new_content(dir, Internal);
    settle(dir).unwrap();
    assert_eq!(now(dir, &new), Confidential);
    assert!(mark(dir, &new, Internal).unwrap());
    assert!(text(dir, OPEN).contains("MARKER") && !text(dir, KEPT).contains("MARKER"));
    assert!(!mark(dir, "nobody", Internal).unwrap());
}

#[test]
fn a_memory_is_as_confidential_as_its_chat_is_now() {
    let folder = tempfile::tempdir().unwrap();
    let dir = folder.path();
    chat(dir, "one", false);
    let id = add(dir, "Earns MARKER", Some("one"));
    let unknown = add(dir, "Likes tea", Some("never-there"));
    assert_eq!(now(dir, &id), Internal);
    chat(dir, "one", true);
    // Looked up when it is read, also before it was moved.
    assert!(text(dir, OPEN).contains("MARKER"));
    assert_eq!(now(dir, &id), Confidential);
    settle(dir).unwrap();
    assert!(!text(dir, OPEN).contains("MARKER"));
    // Neither a correction nor the person's choice opens it while the chat is there.
    change(dir, |m: &mut Memories| {
        memory::replace(m, &id, "Earns MARKER more", "user", None, false)
    })
    .unwrap();
    assert_eq!(now(dir, &id), Confidential);
    mark(dir, &id, Internal).unwrap();
    assert_eq!(now(dir, &id), Confidential);
    chat(dir, "one", false);
    assert_eq!((now(dir, &id), now(dir, &unknown)), (Internal, Internal));
}

#[test]
fn a_deleted_chat_leaves_its_class() {
    let folder = tempfile::tempdir().unwrap();
    let dir = folder.path();
    chat(dir, "one", false);
    let id = add(dir, "Earns MARKER", Some("one"));
    chat(dir, "one", true);
    store::delete_conversation(dir, "one").unwrap();
    assert_eq!(now(dir, &id), Confidential, "from the trash");
    // Not for good while the class cannot be kept.
    std::fs::create_dir_all(dir.join(KEPT)).unwrap();
    assert!(delete_chats_forever(dir, None).is_err());
    std::fs::remove_dir(dir.join(KEPT)).unwrap();
    assert_eq!(now(dir, &id), Confidential);
    delete_chats_forever(dir, None).unwrap();
    assert_eq!(now(dir, &id), Confidential);
    // Nothing holds it any more, so the person can open it.
    mark(dir, &id, Internal).unwrap();
    assert_eq!(now(dir, &id), Internal);
}

/// The same for a page: its chat is not deleted for good while the page's class cannot be kept.
#[test]
fn a_deleted_chat_waits_for_its_pages_too() {
    use crate::chat::knowledge;
    let folder = tempfile::tempdir().unwrap();
    let dir = folder.path();
    chat(dir, "one", false);
    let from = ["<chat id=\"one\"/>".to_string()];
    knowledge::write(dir, None, "Pay", "MARKER", "assistant", &from).unwrap();
    chat(dir, "one", true);
    store::delete_conversation(dir, "one").unwrap();
    let kept = dir.join("chat/canvases/confidential-knowledge.json");
    std::fs::create_dir_all(&kept).unwrap();
    assert!(delete_chats_forever(dir, None).is_err());
    std::fs::remove_dir(&kept).unwrap();
    delete_chats_forever(dir, None).unwrap();
    assert!(knowledge::load(dir)[0].stays());
}

/// The clean-up at start leaves old deleted chats while a memory would lose its class with them.
#[test]
fn an_old_deleted_chat_waits_for_its_memories() {
    let folder = tempfile::tempdir().unwrap();
    let dir = folder.path();
    chat(dir, "one", false);
    let id = add(dir, "Earns MARKER", Some("one"));
    chat(dir, "one", true);
    store::delete_conversation(dir, "one").unwrap();
    let deleted = dir.join("chat/trash/one.json");
    let days = |n: u64| std::time::SystemTime::now() - std::time::Duration::from_secs(n * 86_400);
    let file = std::fs::File::options().write(true).open(&deleted);
    file.unwrap().set_modified(days(31)).unwrap();
    let old_backup = dir.join("chat/backups/2020-01-01");
    std::fs::create_dir_all(&old_backup).unwrap();

    std::fs::create_dir_all(dir.join(KEPT)).unwrap();
    daily(dir);
    assert!(deleted.exists(), "it waits");
    assert!(!old_backup.exists(), "the rest of the day's work is done");
    assert_eq!(now(dir, &id), Confidential);
    std::fs::remove_dir(dir.join(KEPT)).unwrap();
    daily(dir);
    assert!(!deleted.exists(), "the next start");
    assert_eq!(now(dir, &id), Confidential);
}

/// The first write or the second one fails, as on a full disk or when Cortex is stopped there.
#[cfg(unix)]
#[test]
fn a_stop_between_the_two_files_loses_and_opens_nothing() {
    use std::os::unix::fs::PermissionsExt as _;
    let folder = tempfile::tempdir().unwrap();
    let dir = folder.path();
    let id = add(dir, "Earns MARKER", None);
    let other = add(dir, "Owes MARKER", None);
    mark(dir, &other, Confidential).unwrap();
    let closed = |part: &str, closed: bool| {
        let mode = std::fs::Permissions::from_mode(if closed { 0o500 } else { 0o700 });
        std::fs::set_permissions(dir.join(part), mode).unwrap();
    };
    // It becomes confidential, and the open file cannot be written any more.
    closed("chat", true);
    let stopped = mark(dir, &id, Confidential);
    closed("chat", false);
    assert!(stopped.is_err());
    assert!(text(dir, OPEN).contains("Earns") && text(dir, KEPT).contains("Earns"));
    assert_eq!(
        (now(dir, &id), now(dir, &other)),
        (Confidential, Confidential)
    );
    settle(dir).unwrap();
    assert!(!text(dir, OPEN).contains("MARKER"));
    assert_eq!(now(dir, &id), Confidential);
    // It is opened, and the confidential file cannot be written any more.
    closed("chat/canvases", true);
    let stopped = mark(dir, &id, Internal);
    closed("chat/canvases", false);
    assert!(stopped.is_err());
    assert_eq!(
        (now(dir, &id), now(dir, &other)),
        (Confidential, Confidential)
    );
    // One is opened while another becomes confidential: the open file waits for the other one.
    let third = add(dir, "Lent MARKER", None);
    closed("chat", true);
    let stopped = change(dir, |m: &mut Memories| {
        for item in &mut m.items {
            let to = if item.id == third {
                Confidential
            } else {
                Internal
            };
            item.class.classification = Some(to);
        }
        Ok(())
    });
    closed("chat", false);
    assert!(stopped.is_err());
    for id in [&id, &other, &third] {
        assert_eq!(now(dir, id), Confidential);
    }
}

#[test]
fn changes_made_at_once_are_all_kept() {
    let folder = tempfile::tempdir().unwrap();
    let dir = folder.path();
    std::thread::scope(|all| {
        for k in 0..8 {
            all.spawn(move || {
                let id = add(dir, &format!("Fact {k}"), None);
                if k % 2 == 0 {
                    mark(dir, &id, Confidential).unwrap();
                }
            });
        }
    });
    let stay = |m: &&memory::Memory| m.stays();
    let memories = memory::load(dir);
    assert_eq!(memories.items.len(), 8);
    assert_eq!(memories.items.iter().filter(stay).count(), 4);
}

#[test]
fn what_cannot_be_read_stays_and_is_not_written_over() {
    let folder = tempfile::tempdir().unwrap();
    let dir = folder.path();
    let id = add(dir, "Earns MARKER", None);
    mark(dir, &id, Confidential).unwrap();
    let unknown = text(dir, KEPT).replace("\"confidential\"", "\"top-secret\"");
    crate::chat::at_rest::write(dir.join(KEPT), &unknown).unwrap();
    assert_eq!(now(dir, &id), Confidential);

    crate::chat::at_rest::write(dir.join(KEPT), "damaged").unwrap();
    assert!(memory::load(dir).items.is_empty());
    let other = add(dir, "Likes tea", None);
    assert!(mark(dir, &other, Confidential).is_err());
    assert_eq!(text(dir, KEPT), "damaged");
    assert!(text(dir, OPEN).contains("tea"));
}

/// An earlier Cortex knows the open file only, and drops the fields that it does not know.
#[test]
fn an_earlier_cortex_leaves_the_confidential_ones_as_they_are() {
    use crate::chat::sync;
    let (ours, theirs) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (dir, earlier) = (ours.path(), theirs.path());
    let id = add(dir, "Earns MARKER", None);
    mark(dir, &id, Confidential).unwrap();
    add(dir, "Likes tea", None);
    let shared = tempfile::tempdir().unwrap();
    let remote = shared.path().join(sync::DIR_NAME);
    let key = sync::unlock(&remote, "a passphrase").unwrap();
    let between = || {
        for side in [dir, earlier, dir] {
            assert!(sync::sync_once(side, &remote, &key).errors.is_empty());
        }
    };
    between();
    assert!(!text(earlier, OPEN).contains("MARKER") && text(earlier, KEPT) == text(dir, KEPT));
    let mut list: serde_json::Value = serde_json::from_str(&text(earlier, OPEN)).unwrap();
    for item in list["items"].as_array_mut().unwrap() {
        item.as_object_mut()
            .unwrap()
            .retain(|field, _| !["classification", "byChat"].contains(&field.as_str()));
        item["text"] = "Likes coffee".into();
    }
    crate::chat::at_rest::write(earlier.join(OPEN), list.to_string()).unwrap();
    between();
    assert_eq!(memory::load(dir).items.len(), 2);
    assert!(text(dir, OPEN).contains("coffee"));
    assert_eq!(now(dir, &id), Confidential);
    // One that is in both files is confidential.
    let kept: serde_json::Value = serde_json::from_str(&text(dir, KEPT)).unwrap();
    list["items"].as_array_mut().unwrap().push(kept[0].clone());
    crate::chat::at_rest::write(dir.join(OPEN), list.to_string()).unwrap();
    assert_eq!(now(dir, &id), Confidential);
}

/// Every 2 minutes, mostly with nothing to do: no file is written then, and no version kept.
#[test]
fn settling_what_is_settled_writes_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let dir = folder.path();
    chat(dir, "one", true);
    chat(dir, "two", true);
    add(dir, "Earns MARKER", Some("one"));
    add(dir, "Owes MARKER", Some("two"));
    add(dir, "Likes tea", None);
    let from = ["<chat id=\"one\"/>".to_string()];
    crate::chat::knowledge::write(dir, None, "Pay", "MARKER", "assistant", &from).unwrap();
    store::delete_conversation(dir, "two").unwrap();
    settle(dir).unwrap();
    let files = || {
        let all = walkdir::WalkDir::new(dir).into_iter().map(Result::unwrap);
        let files = all.filter(|e| e.file_type().is_file() && !e.path().ends_with("lock"));
        let seen = files.map(|e| {
            (
                e.path().to_owned(),
                e.metadata().unwrap().modified().unwrap(),
            )
        });
        seen.collect::<std::collections::BTreeMap<_, _>>()
    };
    let before = files();
    assert!(before.keys().any(|f| f.ends_with(KEPT)));
    settle(dir).unwrap();
    assert_eq!(files(), before);
}

/// The copy of each day has the confidential lists too, apart from the open ones and as encrypted as
/// they are, for as long as the others.
#[test]
fn the_daily_copy_has_the_confidential_lists() {
    use crate::chat::at_rest;
    if !crate::chat::audit::isolated("the_daily_copy_has_the_confidential_lists") {
        return;
    }
    for encrypted in [false, true] {
        let folder = tempfile::tempdir().unwrap();
        let dir = folder.path();
        let id = add(dir, "Earns MARKER", None);
        add(dir, "Likes tea", None);
        mark(dir, &id, Confidential).unwrap();
        let page = crate::chat::knowledge::write(dir, None, "Pay", "MARKER", "user", &[]).unwrap();
        classify::<Vec<crate::chat::knowledge::Page>>(dir, &page.id, Confidential).unwrap();
        if encrypted {
            at_rest::enable_with(dir, [7; 32]).unwrap();
        }
        let old = dir.join("chat/backups/2020-01-01/state");
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("confidential-memories.json"), "[]").unwrap();
        daily(dir);
        assert!(!old.exists());
        let day = std::fs::read_dir(dir.join("chat/backups")).unwrap();
        let day = day.map(|e| e.unwrap().path()).next().unwrap().join("state");
        for list in ["memories", "knowledge"] {
            let kept = format!("chat/canvases/confidential-{list}.json");
            let copy = std::fs::read(day.join(format!("confidential-{list}.json"))).unwrap();
            assert_eq!(copy, std::fs::read(dir.join(kept)).unwrap(), "{list}");
            assert_eq!(copy.starts_with(at_rest::MAGIC), encrypted);
            let open = at_rest::read_to_string(day.join(format!("{list}.json"))).unwrap();
            assert!(!open.contains("MARKER"));
        }
        // The first of the day stays.
        mark(dir, &id, Internal).unwrap();
        daily(dir);
        let copy = at_rest::read_to_string(day.join("confidential-memories.json")).unwrap();
        assert!(copy.contains("MARKER"));
    }
}
