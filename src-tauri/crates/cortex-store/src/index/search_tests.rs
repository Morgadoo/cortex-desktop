//! Compare the complete ordered response with the original scan, including fallback.

use super::*;
use crate::store::{delete_conversation, save_conversation};

#[test]
fn incremental_search_tracks_edits_and_visibility() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let mut chat = tests::conversation("first", "Sunrise", "evening");
    save_conversation(root, &chat).unwrap();
    save_conversation(root, &tests::conversation("other", "Other", "nothing")).unwrap();
    let (hits, reads) = crate::io_stats::files_read(|| search_chats(root, "venin"));
    assert_eq!(hits[0].id, "first");
    assert_eq!(reads, [text_path(root, "first")]);
    chat.title = "Setting".into();
    chat.messages = vec![rig_core::completion::Message::user("morning")];
    chat.confidential = true;
    save_conversation(root, &chat).unwrap();
    for query in ["sunrise", "evening"] {
        assert!(search_chats(root, query).is_empty());
    }
    assert!(search_chats_in(root, "morning", &|s| !s.confidential).is_empty());
    assert!(search_chats(root, "setting")[0].in_title);
    assert_eq!(search_chats(root, "morning")[0].id, "first");
    chat.temporary = true;
    save_conversation(root, &chat).unwrap();
    assert!(!text_path(root, "first").exists());
    assert!(search_chats(root, "setting").is_empty());
    delete_conversation(root, "other").unwrap();
    assert!(search_chats(root, "nothing").is_empty());
    assert!(!text_path(root, "other").exists());
}

#[test]
fn obsolete_snapshot_and_edits_during_rebuild_cannot_hide_new_messages() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    save_conversation(root, &tests::conversation("item", "Title", "before")).unwrap();
    list(root);
    let mut old = cache().remove(root).unwrap();
    old.version = INDEX_VERSION - 1;
    old.entries.get_mut("item").unwrap().summary = None;
    write_json(&index_dir(root).join("conversations.json"), &old).unwrap();

    assert_eq!(list(root).len(), 1);
    assert!(matches!(
        cache()[root].candidates,
        candidates::Candidates::Building(_)
    ));
    save_conversation(root, &tests::conversation("item", "Title", "edited")).unwrap();
    assert!(matches!(
        cache()[root].candidates,
        candidates::Candidates::Stale(_)
    ));
    assert_eq!(search_chats(root, "edited")[0].id, "item");
    assert!(search_chats(root, "before").is_empty());
}

#[test]
fn building_uses_scan_and_matches_indexed_order() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    for (id, title, said) in [
        ("a", "CAFÉ plaza", "Blue-berry \"yes\""),
        ("b", "blue", "Café plaza"),
        ("c", "Café", "plaza blue 🐦🐦🐦"),
        ("d", "Blue café", "no"),
    ] {
        save_conversation(root, &tests::conversation(id, title, said)).unwrap();
    }
    let run = || {
        [
            "CAFÉ",
            "blue café",
            "fé",
            "plaza missing",
            "ue-be",
            "\"yes\"",
            "🐦🐦🐦",
            "a blue",
            "",
        ]
        .map(|q| serde_json::to_value(search_chats(root, q)).unwrap())
    };
    let indexed = run();
    let (release, wait) = std::sync::mpsc::channel();
    let worker = std::thread::spawn(move || {
        let _ = wait.recv();
        None
    });
    cache().get_mut(root).unwrap().candidates = candidates::Candidates::Building(worker);
    assert_eq!(run(), indexed);
    release.send(()).unwrap();
    cache().remove(root);
    list(root);
    let candidates::Candidates::Building(worker) =
        std::mem::take(&mut cache().get_mut(root).unwrap().candidates)
    else {
        panic!("expected background rebuild")
    };
    let db = worker.join().unwrap().unwrap();
    cache().get_mut(root).unwrap().candidates = candidates::Candidates::Ready(db);
    assert_eq!(run(), indexed);
}
