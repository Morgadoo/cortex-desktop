use super::*;
use cortex_store::at_rest;
use rig_core::completion::message::Message;

const KEY: [u8; 32] = [31; 32];

fn chat(dir: &Path, id: &str, text: &str, change: impl FnOnce(&mut store::Conversation)) {
    let mut chat = store::Conversation::new(id.into(), None, None);
    chat.messages.push(Message::user(text));
    change(&mut chat);
    store::save_conversation(dir, &chat).unwrap();
}

fn sent(dir: &Path, text: &str, id: &str) {
    add(dir, vec![(text.into(), id.into())]).unwrap();
}

/// As if it was sent some days ago.
fn days_ago(dir: &Path) {
    let earlier = |t: &mut Typed| t.at -= chrono::Duration::days(3);
    change(dir, |list| list.iter_mut().for_each(earlier)).unwrap();
}

/// The key is process-wide: runs the test `name` alone in a process of its own.
fn alone(name: &str) -> bool {
    if std::env::var_os("CORTEX_TYPED_TEST").is_some() {
        return true;
    }
    let name = format!("chat::grounding::typed::tests::{name}");
    let ran = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", &name])
        .env("CORTEX_TYPED_TEST", "1")
        .status()
        .unwrap();
    assert!(ran.success());
    false
}

#[test]
fn newest_first_once_each_and_three_hundred_at_most() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    chat(d, "one", "a", |_| ());
    for text in ["a", "b", "a"] {
        sent(d, text, "one");
    }
    assert_eq!(offered(d).unwrap(), ["a", "b"]);
    for i in 0..305 {
        sent(d, &i.to_string(), "one");
    }
    let all = offered(d).unwrap();
    assert_eq!((all.len(), all[0].as_str()), (300, "304"));
}

#[test]
fn temporary_and_confidential_chats_leave_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    chat(d, "temporary", "x", |c| c.temporary = true);
    chat(d, "confidential", "x", |c| c.confidential = true);
    chat(d, "open", "x", |_| ());
    for id in ["temporary", "confidential"] {
        sent(d, id, id);
    }
    assert!(!FILE.path(d).exists());
    // One that became confidential later is offered no more, unless another chat has it too.
    sent(d, "only there", "open");
    sent(d, "both", "open");
    chat(d, "other", "x", |_| ());
    sent(d, "both", "other");
    chat(d, "open", "x", |c| c.confidential = true);
    assert_eq!(offered(d).unwrap(), ["both"]);
}

#[test]
fn what_was_sent_leaves_with_the_last_chat_that_has_it() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    for id in ["one", "two"] {
        chat(d, id, "x", |_| ());
        sent(d, "both", id);
        sent(d, id, id);
    }
    // In the bin a chat can still be put back.
    store::delete_conversation(d, "one").unwrap();
    forget(d, &[]).unwrap();
    assert_eq!(offered(d).unwrap().len(), 3);
    crate::chat::kept_here::delete_chats_forever(d, Some("one")).unwrap();
    assert_eq!(offered(d).unwrap(), ["two", "both"]);
    store::delete_conversation(d, "two").unwrap();
    crate::chat::kept_here::delete_chats_forever(d, None).unwrap();
    assert!(offered(d).unwrap().is_empty());
}

/// Cortex ended between the two steps, or an earlier one deleted the chat.
#[test]
fn a_start_forgets_what_a_chat_that_is_gone_left() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    chat(d, "one", "x", |_| ());
    chat(d, "two", "x", |_| ());
    sent(d, "one", "one");
    sent(d, "two", "two");
    sent(d, "just sent", "unsaved");
    std::fs::remove_file(d.join("chat/conversations/one.json")).unwrap();
    crate::chat::kept_here::daily(d);
    assert_eq!(offered(d).unwrap().len(), 3, "it waits a day");
    days_ago(d);
    // Where the chats cannot be looked at, none counts as gone.
    let chats = d.join("chat/conversations");
    std::fs::rename(&chats, d.join("away")).unwrap();
    forget(d, &[]).unwrap();
    std::fs::rename(d.join("away"), &chats).unwrap();
    assert_eq!(offered(d).unwrap().len(), 3);
    crate::chat::kept_here::daily(d);
    assert_eq!(offered(d).unwrap(), ["two"]);
}

#[test]
fn what_the_window_kept_is_taken_over_with_its_chats() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    chat(d, "one", "Say \"hi\"\nto Ana, over 5 €", |_| ());
    chat(d, "secret", "the secret plan", |c| c.confidential = true);
    chat(d, "binned", "binned words", |_| ());
    store::delete_conversation(d, "binned").unwrap();
    sent(d, "newer", "one");
    let old = || {
        let all = [
            "Say \"hi\"\nto Ana, over 5 €",
            "the secret plan",
            "binned words",
            "of no chat",
        ];
        all.map(String::from).to_vec()
    };
    take_over(d, old()).unwrap();
    let now = offered(d).unwrap();
    assert_eq!(now.len(), 4, "the secret one is not offered: {now:?}");
    assert!(!now.contains(&"the secret plan".into()));
    // Twice, as by two windows or after a stop: nothing is there twice.
    take_over(d, old()).unwrap();
    assert_eq!(FILE.load(d).len(), 5);
    crate::chat::kept_here::delete_chats_forever(d, None).unwrap();
    store::delete_conversation(d, "one").unwrap();
    crate::chat::kept_here::delete_chats_forever(d, None).unwrap();
    assert_eq!(offered(d).unwrap(), ["of no chat"]);
    clear(d).unwrap();
    assert!(offered(d).unwrap().is_empty());
}

#[test]
fn two_windows_lose_nothing_of_each_other() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    chat(d, "one", "x", |_| ());
    std::thread::scope(|s| {
        for window in 0..4 {
            s.spawn(move || (0..20).for_each(|i| sent(d, &format!("{window} {i}"), "one")));
        }
    });
    assert_eq!(offered(d).unwrap().len(), 80);
}

#[test]
fn one_that_is_damaged_is_not_written_over_but_can_be_cleared() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    chat(d, "one", "x", |_| ());
    sent(d, "a", "one");
    std::fs::write(FILE.path(d), "{broken").unwrap();
    assert!(add(d, vec![("b".into(), "one".into())]).is_err());
    assert!(take_over(d, vec!["c".into()]).is_err());
    assert_eq!(std::fs::read(FILE.path(d)).unwrap(), b"{broken");
    clear(d).unwrap();
    assert!(offered(d).unwrap().is_empty());
}

/// As on a full disk: nothing can be written beside the file.
#[cfg(unix)]
#[test]
fn what_cannot_be_written_is_an_error_and_leaves_the_file() {
    use std::os::unix::fs::PermissionsExt as _;
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    chat(d, "one", "x", |_| ());
    sent(d, "a", "one");
    let folder = FILE.path(d).parent().unwrap().to_path_buf();
    let mode = |m| std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(m)).unwrap();
    mode(0o500);
    if std::fs::write(folder.join("probe"), "").is_ok() {
        return mode(0o700); // An administrator can write anywhere.
    }
    let (new, old) = (
        add(d, vec![("b".into(), "one".into())]),
        take_over(d, vec!["c".into()]),
    );
    mode(0o700);
    assert!(new.is_err() && old.is_err());
    assert_eq!(offered(d).unwrap(), ["a"]);
}

#[test]
fn it_is_encrypted_with_the_rest_and_waits_while_the_key_is_missing() {
    if !alone("it_is_encrypted_with_the_rest_and_waits_while_the_key_is_missing") {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    chat(d, "one", "x", |_| ());
    sent(d, "before", "one");
    at_rest::enable_with(d, KEY).unwrap();
    sent(d, "after", "one");
    let kept = std::fs::read(FILE.path(d)).unwrap();
    assert!(kept.starts_with(at_rest::MAGIC));
    at_rest::unlock(d.to_owned(), None);
    assert!(add(d, vec![("locked".into(), "one".into())]).is_err());
    assert!(take_over(d, vec!["old".into()]).is_err());
    assert!(forget(d, &["one".into()]).is_err() && clear(d).is_err() && offered(d).is_err());
    assert_eq!(std::fs::read(FILE.path(d)).unwrap(), kept);
    at_rest::unlock(d.to_owned(), Some(KEY));
    assert_eq!(offered(d).unwrap(), ["after", "before"]);
}

/// With encryption off only the artifacts are locked, and a chat that names one cannot be judged.
#[test]
fn a_message_about_an_artifact_is_not_lost_while_only_artifacts_are_locked() {
    if !alone("a_message_about_an_artifact_is_not_lost_while_only_artifacts_are_locked") {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    at_rest::enable_with(d, KEY).unwrap();
    at_rest::disable_and_hold(d).unwrap();
    let plan = crate::chat::canvas::write(d, "one", None, Some("Plan"), "# Plan", "assistant");
    let mention = format!(r#"Read <artifact id="{}" title="Plan"/>"#, plan.unwrap().id);
    chat(d, "one", &mention, |_| ());
    chat(d, "secret", &mention, |c| c.confidential = true);
    at_rest::unlock(d.to_owned(), None);
    sent(d, "Read", "one");
    sent(d, "secret", "secret");
    assert!(offered(d).unwrap().is_empty(), "it may be confidential");
    at_rest::unlock(d.to_owned(), Some(KEY));
    assert_eq!(offered(d).unwrap(), ["Read"]);
}
