//! The confidential chats that are not there any more (R5.10): every way in which one goes leaves its
//! id, a chat that is there again counts as it is, and nothing is lost beside what is set apart.

use super::*;
use crate::chat::backup;
use crate::chat::decision_log::{Log, Source};
use crate::chat::project_tasks::{AddedBy, Details, List as Tasks, TaskSource};

const LIST: &str = "chat/canvases/confidential-chats.json";

fn chat(dir: &Path, id: &str, confidential: bool, temporary: bool) {
    let mut chat = store::Conversation::new(id.into(), None, None);
    chat.confidential = confidential;
    chat.temporary = temporary;
    store::save_conversation(dir, &chat).unwrap();
}

fn stays(dir: &Path, id: &str) -> bool {
    Chats::now(dir).stay([id])
}

fn expire(dir: &Path, id: &str) {
    let file = store::chat_dir(dir).join(format!("trash/{id}.json"));
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(40 * 86_400);
    let file = std::fs::File::options().write(true).open(file).unwrap();
    file.set_modified(old).unwrap();
}

/// In the trash, or there.
fn is_kept(dir: &Path, id: &str) -> bool {
    !store::is_gone(dir, id) || backup::deleted(dir, id).is_some()
}

#[test]
fn every_way_a_chat_goes_for_good_leaves_its_id() {
    type Way = fn(&Path) -> bool;
    let ways: [(&str, bool, Way); 4] = [
        ("one", false, |dir| {
            store::delete_conversation(dir, "secret").unwrap();
            delete_chats_forever(dir, Some("secret")).is_ok()
        }),
        ("all", false, |dir| {
            store::delete_conversation(dir, "secret").unwrap();
            delete_chats_forever(dir, None).is_ok()
        }),
        ("old", false, |dir| {
            store::delete_conversation(dir, "secret").unwrap();
            expire(dir, "secret");
            daily(dir);
            true
        }),
        ("temporary", true, |dir| delete_chat(dir, "secret").is_ok()),
    ];
    for (name, temporary, go) in ways {
        let folder = tempfile::tempdir().unwrap();
        let dir = folder.path();
        chat(dir, "secret", true, temporary);
        chat(dir, "open", false, false);
        // Not while its id cannot be written.
        std::fs::create_dir_all(dir.join(LIST)).unwrap();
        go(dir);
        assert!(is_kept(dir, "secret"), "{name}");
        std::fs::remove_dir(dir.join(LIST)).unwrap();
        if store::is_gone(dir, "secret") {
            backup::restore(dir, "secret").unwrap();
        }
        assert!(go(dir), "{name}");
        assert!(!is_kept(dir, "secret"), "{name}");
        assert!(stays(dir, "secret"), "{name}");
        assert!(!stays(dir, "open") && !stays(dir, "never-there"), "{name}");
        let listed = crate::chat::at_rest::read_to_string(dir.join(LIST)).unwrap();
        assert!(listed.contains("secret") && !listed.contains("open"));
    }
}

/// The person deletes it: its id is there at once, for a sync that comes before anything is settled.
#[test]
fn a_deleted_chat_is_listed_at_once() {
    let folder = tempfile::tempdir().unwrap();
    let dir = folder.path();
    chat(dir, "secret", true, false);
    delete_chat(dir, "secret").unwrap();
    let listed = crate::chat::at_rest::read_to_string(dir.join(LIST)).unwrap();
    assert!(listed.contains("secret"));
    // One that is only in the trash waits for nothing: it can be put back.
    chat(dir, "other", true, false);
    std::fs::remove_file(dir.join(LIST)).unwrap();
    std::fs::create_dir_all(dir.join(LIST)).unwrap();
    delete_chat(dir, "other").unwrap();
    assert!(stays(dir, "other"));
}

/// What a chat is now counts alone while it is there, whatever the list says: also one put back from the
/// trash or from a copy of another day, which was open then.
#[test]
fn a_chat_that_is_there_again_counts_as_it_is() {
    let folder = tempfile::tempdir().unwrap();
    let dir = folder.path();
    chat(dir, "one", true, false);
    delete_chat(dir, "one").unwrap();
    assert!(stays(dir, "one"));
    backup::restore(dir, "one").unwrap();
    assert!(stays(dir, "one"), "it is confidential itself");
    chat(dir, "one", false, false);
    assert!(!stays(dir, "one"));
    // Deleted again, the list counts: an id is never taken out of it.
    delete_chat(dir, "one").unwrap();
    assert!(stays(dir, "one"));
    backup::restore(dir, "one").unwrap();
    assert!(!stays(dir, "one"));
}

#[test]
fn a_list_that_cannot_be_read_opens_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let dir = folder.path();
    chat(dir, "open", false, false);
    std::fs::create_dir_all(dir.join("chat/canvases")).unwrap();
    std::fs::write(dir.join(LIST), "[{\"id\": ").unwrap();
    assert!(stays(dir, "gone") && !stays(dir, "open"));
    // And it is not written over.
    chat(dir, "secret", true, false);
    assert!(delete_chats_forever(dir, None).is_ok(), "nothing to add");
    store::delete_conversation(dir, "secret").unwrap();
    assert!(delete_chats_forever(dir, None).is_err());
    assert_eq!(
        std::fs::read_to_string(dir.join(LIST)).unwrap(),
        "[{\"id\": "
    );
}

#[derive(Clone, Debug, PartialEq)]
struct Bag(Vec<String>);

/// Runs `edit` beside those that begin with "s".
fn bag<R>(items: &str, edit: impl FnOnce(&mut Vec<String>) -> R) -> (String, R) {
    let mut bag = Bag(items.split_whitespace().map(str::to_string).collect());
    let edit = |b: &mut Bag| {
        assert!(!b.0.iter().any(|i| i.starts_with('s')), "{b:?}");
        edit(&mut b.0)
    };
    fn id(item: &String) -> &str {
        item
    }
    let made = beside(&mut bag, |b| &mut b.0, id, |i| i.starts_with('s'), edit);
    (bag.0.join(" "), made)
}

#[test]
fn what_is_set_apart_goes_back_to_its_place() {
    let after = |items: &str, edit: fn(&mut Vec<String>)| bag(items, edit).0;
    let items = "s1 a s2 s3 b c s4";
    assert_eq!(after(items, |_| ()), items);
    assert_eq!(after(items, |l| l.push("d".into())), "s1 a s2 s3 b c s4 d");
    assert_eq!(
        after(items, |l| l.insert(0, "d".into())),
        "s1 d a s2 s3 b c s4"
    );
    assert_eq!(after(items, |l| drop(l.remove(0))), "s1 s2 s3 b c s4");
    assert_eq!(after(items, |l| drop(l.remove(2))), "s1 a s2 s3 b s4");
    assert_eq!(after(items, Vec::clear), "s1 s2 s3 s4");
    assert_eq!(after(items, |l| l.reverse()), "s1 c s4 b a s2 s3");
    assert_eq!(after("s1 s2", |l| l.push("a".into())), "s1 s2 a");
    // Every order of a longer list: each one once, whatever the edit did.
    for seed in 0..500_usize {
        let names = (0..12).map(|n| match (seed >> (n % 9)) & 1 {
            1 => format!("s{n}"),
            _ => format!("o{n}"),
        });
        let names: Vec<String> = names.collect();
        let (left, ()) = bag(&names.join(" "), |l| {
            let by = seed % l.len().max(1);
            l.rotate_left(by);
            l.truncate(l.len() - seed % 3 * usize::from(l.len() > 3));
            l.push("new".into());
        });
        let left: Vec<&str> = left.split(' ').collect();
        let unique: std::collections::BTreeSet<&str> = left.iter().copied().collect();
        assert_eq!(unique.len(), left.len(), "{seed}: {left:?}");
        let apart = |all: Vec<&str>| -> Vec<String> {
            let apart = all.into_iter().filter(|n| n.starts_with('s'));
            apart.map(str::to_string).collect()
        };
        let before = apart(names.iter().map(String::as_str).collect());
        let mut now = apart(left);
        now.sort_by_key(|n| before.iter().position(|b| b == n));
        assert_eq!(now, before, "{seed}");
    }
}

/// An edit that is refused half way is saved by nobody, and the list it was given still has all.
#[test]
fn an_edit_that_fails_half_way_loses_nothing() {
    let (left, made) = bag("a s1 b", |l| {
        l.remove(0);
        Err::<(), _>("refused")
    });
    assert_eq!((left.as_str(), made), ("s1 b", Err("refused")));

    use crate::chat::project_tasks::stored::{self, Author, Owner};
    let folder = tempfile::tempdir().unwrap();
    let dir = folder.path();
    chat(dir, "one", true, false);
    let artifacts = crate::chat::artifacts::ArtifactStore::local(dir);
    let now = chrono::Utc::now();
    let add = |list: &mut Tasks, title: &str, from: &str| {
        let source = Some(TaskSource {
            chat: from.into(),
            ..TaskSource::default()
        });
        let details = Details {
            source,
            ..Details::default()
        };
        list.add(title, details, AddedBy::Person, now).unwrap()
    };
    let fill = |list: &mut Tasks| {
        add(list, "Secret", "one");
        Ok(add(list, "Buy tiles", "two"))
    };
    let (id, before) =
        stored::update(&artifacts, Owner::Person, Author::Person, "Added", fill).unwrap();
    let chats = Chats::now(dir);
    let edit = |list: &mut Tasks| {
        beside(
            list,
            |l| &mut l.tasks,
            |t| &t.id,
            |t| chats.stay(t.from()),
            |list| {
                assert_eq!(list.tasks.len(), 1);
                list.remove(&id)?;
                list.remove("t0000000").map(drop)
            },
        )
    };
    assert!(stored::update(&artifacts, Owner::Person, Author::Person, "Test", edit).is_err());
    assert_eq!(stored::load(&artifacts, "").unwrap(), before);
    let list = artifacts.list().remove(0);
    assert_eq!(list.versions.len(), 1);
}

/// For decisions, which nothing sorts afterwards; the limit and the same text count as if the others
/// were not there, and once the chat is open again, they do.
#[test]
fn a_decision_is_proposed_as_if_the_others_were_not_there() {
    let folder = tempfile::tempdir().unwrap();
    let dir = folder.path();
    chat(dir, "one", true, false);
    let from = |chat: &str| {
        Some(Source {
            chat: chat.into(),
            title: String::new(),
            message: None,
        })
    };
    let now = chrono::Utc::now();
    let mut log = Log::default();
    log.add("First", None, now).unwrap();
    for n in 0..20 {
        log.propose(&format!("Secret {n}"), from("one"), None, now)
            .unwrap();
    }
    log.add("Last", None, now).unwrap();
    let before: Vec<String> = log.decisions.iter().map(|d| d.id.clone()).collect();
    let chats = Chats::now(dir);
    let mut propose = |text: &str| log.propose_beside(&chats, text, from("two"), None, now);
    let same = propose("Secret 3").expect("as if it were not there");
    assert!(propose("Secret 3").is_none(), "this one it may know of");
    for n in 1..20 {
        assert!(propose(&format!("Open {n}")).is_some(), "{n}");
    }
    assert!(propose("One more").is_none(), "its own limit holds");
    let ids: Vec<String> = log.decisions.iter().map(|d| d.id.clone()).collect();
    assert_eq!(ids[..before.len()], before);
    assert_eq!(ids[before.len()], same);
    assert_eq!(ids.len(), before.len() + 20);
    chat(dir, "one", false, false);
    let open = Chats::now(dir);
    assert!(log
        .propose_beside(&open, "Secret 4", None, None, now)
        .is_none());
}

/// The model is asked about the same chats at every turn: nothing is read again until a file changes.
#[test]
fn a_chat_is_looked_at_without_reading_until_something_changes() {
    use cortex_store::io_stats::count;
    let folder = tempfile::tempdir().unwrap();
    let dir = folder.path();
    let plan = crate::chat::canvas::write(dir, "x", None, Some("Plan"), "x", "user").unwrap();
    let about = format!(r#"<artifact id="{}" title="Plan"/>"#, plan.id);
    for id in ["there", "trash"] {
        let mut c = store::Conversation::new(id.into(), None, None);
        c.messages
            .push(rig_core::completion::Message::user(about.clone()));
        store::save_conversation(dir, &c).unwrap();
    }
    store::delete_conversation(dir, "trash").unwrap();
    let all = ["there", "trash", "gone"];
    let ask = || count(|| all.map(|id| stays(dir, id)));
    ask();
    assert_eq!(ask(), ([false; 3], 0));
    let class = |class| {
        let artifacts = crate::chat::artifacts::ArtifactStore::local(dir);
        let id = plan.id.parse().unwrap();
        artifacts.set_classification(&id, class).unwrap();
    };
    class(Classification::Confidential);
    let (now, reads) = ask();
    assert!(now == [true, true, false] && reads > 0);
    assert_eq!(ask(), ([true, true, false], 0));
    class(Classification::Internal);
    assert_eq!(ask().0, [false; 3]);
    // One that cannot be read is asked about each time.
    let manifest = crate::chat::artifacts::ArtifactStore::local(dir)
        .manifests()
        .remove(0);
    let whole = std::fs::read(&manifest).unwrap();
    std::fs::write(&manifest, "{").unwrap();
    assert_eq!(ask().0, [true, true, false]);
    std::fs::write(&manifest, whole).unwrap();
    assert_eq!(ask().0, [false; 3]);
}
