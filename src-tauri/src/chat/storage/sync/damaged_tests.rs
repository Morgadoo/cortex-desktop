//! A file that was damaged on one device: it is not sent, it does not win, and a good copy takes its
//! place.

use super::order_tests::{all, delete, write, Shared};
use super::tests::{device, text};
use super::*;

const CONFIDENTIAL: &str = "chat/canvases/confidential-memories.json";
const LISTS: [&str; 11] = [
    "chat/memories.json",
    "chat/knowledge.json",
    CONFIDENTIAL,
    "chat/canvases/confidential-knowledge.json",
    "chat/canvases/confidential-chats.json",
    "chat/projects.json",
    "chat/agents.json",
    "chat/instructions.json",
    "chat/conversations/c1.json",
    "chat/artifact-store/items.json",
    "chat/artifact-store/opened.json",
];
const OTHER: &str = "skills/other/SKILL.md";
const GOOD: &str = r#"[{"id":"1","text":"first words"}]"#;

fn sync(shared: &Shared, dir: &tempfile::TempDir) -> Report {
    sync_once(dir.path(), &shared.place(), &shared.key())
}

fn damages() -> [&'static str; 4] {
    ["", &GOOD[..GOOD.len() / 2], "7", "\0\0\0\0"]
}

const SKILL: &str = "skills/s/SKILL.md";

/// The files that `damage` is damage in: any text can be a skill.
fn damaged_by(damage: &str) -> Vec<&'static str> {
    let skill = [SKILL].into_iter();
    let skill = skill.filter(|_| damage.is_empty() || damage.contains('\0'));
    LISTS.into_iter().chain(skill).collect()
}

/// Makes `item` a later change, by an earlier Cortex, to `text`.
fn holding(item: &mut serde_json::Value, text: &str) {
    use base64::Engine as _;
    item["hash"] = sha256(text.as_bytes()).into();
    item["content"] = base64::engine::general_purpose::STANDARD
        .encode(text)
        .into();
    item["counts"]["earlier"] = 1.into();
    item["modified"] = (now_ms() + 60_000).into();
}

#[test]
fn a_damaged_list_is_not_sent_and_the_good_one_takes_its_place() {
    for damage in damages() {
        for newer in [None, Some(r#"[{"id":"1","text":"second words"}]"#)] {
            let files = damaged_by(damage);
            let shared = Shared::new();
            let (a, b) = (device(&[]), device(&[]));
            files.iter().for_each(|rel| write(&a, rel, GOOD));
            shared.sync(&a);
            shared.sync(&b);
            files.iter().for_each(|rel| write(&a, rel, damage));
            write(&a, OTHER, "# Other");
            if let Some(newer) = newer {
                files.iter().for_each(|rel| write(&b, rel, newer));
                shared.sync(&b);
            }
            let report = shared.sync(&a);
            assert_eq!(report.sent, 1, "the rest goes on: {report:?}");
            assert!(report.damaged.is_empty() && report.kept.is_empty());
            assert_eq!(report.mended.len(), files.len());
            shared.sync(&b);
            for rel in files {
                for dir in [&a, &b] {
                    assert_eq!(
                        text(dir.path(), rel).unwrap(),
                        newer.unwrap_or(GOOD),
                        "{rel}"
                    );
                }
                let of = |name: &&String| name.ends_with(&format!("/{rel}"));
                let aside = report.mended.iter().find(of).unwrap();
                assert_eq!(text(a.path(), aside).unwrap(), damage, "{rel}");
            }
            assert_eq!(text(b.path(), OTHER).unwrap(), "# Other");
            for dir in [&a, &b] {
                assert_eq!(shared.sync(dir), Report::default(), "settled");
            }
        }
    }
}

/// With no good copy to take, it stays as it is, named, and the others get nothing of it.
#[test]
fn a_damaged_list_without_a_good_copy_is_left_and_named() {
    for deleted in [false, true] {
        for damage in damages() {
            let shared = Shared::new();
            let (a, b) = (device(&[]), device(&[]));
            if deleted {
                write(&a, CONFIDENTIAL, GOOD);
                shared.sync(&a);
                shared.sync(&b);
                delete(&b, CONFIDENTIAL);
                shared.sync(&b);
            }
            write(&a, CONFIDENTIAL, damage);
            write(&a, OTHER, "# Other");
            for sent in [1, 0] {
                let report = shared.sync(&a);
                assert_eq!(report.damaged, [CONFIDENTIAL]);
                assert_eq!((report.sent, report.deleted), (sent, 0), "{report:?}");
                assert_eq!(report.totals().errors, 1);
            }
            shared.sync(&b);
            assert!(text(b.path(), CONFIDENTIAL).is_none());
            assert_eq!(text(b.path(), OTHER).unwrap(), "# Other");
            assert_eq!(text(a.path(), CONFIDENTIAL).unwrap(), damage);
        }
    }
}

/// The person deleted every entry, or an agent emptied its notebook.
#[test]
fn a_list_without_entries_goes_to_the_others() {
    const NOTEBOOK: &str = "chat/agents/a1/notebook.md";
    for emptied in ["[]", "{\"items\": []}\n"] {
        let of = |rel: &str| if rel == NOTEBOOK { "" } else { emptied };
        let files = || LISTS.into_iter().chain([NOTEBOOK]);
        let shared = Shared::new();
        let (a, b) = (device(&[]), device(&[]));
        files().for_each(|rel| write(&a, rel, GOOD));
        shared.sync(&a);
        shared.sync(&b);
        files().for_each(|rel| write(&a, rel, of(rel)));
        assert_eq!(shared.sync(&a).sent, files().count());
        assert_eq!(shared.sync(&b).received, files().count());
        for rel in files() {
            assert_eq!(text(b.path(), rel).unwrap(), of(rel), "{rel}");
        }
    }
}

/// An earlier Cortex sends a damaged file as any other change.
#[test]
fn a_damaged_list_that_arrives_replaces_no_good_one() {
    for damage in damages() {
        for changed_here in [false, true] {
            let files = damaged_by(damage);
            let shared = Shared::new();
            let (a, b, joins) = (device(&[]), device(&[]), device(&[]));
            files.iter().for_each(|rel| write(&a, rel, GOOD));
            shared.sync(&a);
            shared.sync(&b);
            for rel in &files {
                shared.edit(rel, |item| holding(item, damage));
            }
            let good = if changed_here { "[2]" } else { GOOD };
            if changed_here {
                files.iter().for_each(|rel| write(&b, rel, good));
            }
            // One that has none does not take it, and leaves it there.
            let report = sync(&shared, &joins);
            assert_eq!(report.errors.len(), files.len(), "{report:?}");
            assert_eq!((report.received, report.sent), (0, 0));
            let report = shared.sync(&b);
            assert_eq!(
                (report.sent, report.received),
                (files.len(), 0),
                "{report:?}"
            );
            // The good one is there for the others again.
            shared.sync(&joins);
            shared.sync(&a);
            for rel in files {
                for dir in [&a, &b, &joins] {
                    assert_eq!(text(dir.path(), rel).unwrap(), good, "{rel}");
                }
            }
        }
    }
}

/// The copy in the sync folder is damaged too: neither takes the place of the other.
#[test]
fn a_damaged_copy_is_no_good_one() {
    for damage in damages() {
        let shared = Shared::new();
        let a = device(&[(CONFIDENTIAL, GOOD)]);
        shared.sync(&a);
        shared.edit(CONFIDENTIAL, |item| holding(item, damage));
        write(&a, CONFIDENTIAL, "{ cut");
        let report = shared.sync(&a);
        assert_eq!(report.damaged, [CONFIDENTIAL], "{report:?}");
        assert_eq!((report.sent, report.received), (0, 0));
        assert_eq!(text(a.path(), CONFIDENTIAL).unwrap(), "{ cut");
    }
}

/// With encryption on, the good copy and the one that was set aside are encrypted as the rest.
#[test]
fn what_takes_the_place_of_a_damaged_list_is_encrypted() {
    use crate::chat::at_rest;
    if !crate::chat::audit::isolated("what_takes_the_place_of_a_damaged_list_is_encrypted") {
        return;
    }
    let shared = Shared::new();
    let (a, b) = (device(&[(CONFIDENTIAL, GOOD)]), device(&[]));
    shared.sync(&a);
    shared.sync(&b);
    at_rest::enable_with(a.path(), [7; 32]).unwrap();
    std::fs::write(a.path().join(CONFIDENTIAL), "").unwrap();
    let report = shared.sync(&a);
    for rel in [CONFIDENTIAL, &report.mended[0]] {
        let stored = std::fs::read(a.path().join(rel)).unwrap();
        assert!(stored.starts_with(at_rest::MAGIC), "{rel}");
    }
    assert_eq!(text(a.path(), CONFIDENTIAL).unwrap(), GOOD);
    // One that does not open may be whole, with another key: it stays and is not sent.
    std::fs::write(a.path().join(CONFIDENTIAL), at_rest::MAGIC).unwrap();
    let report = sync(&shared, &a);
    assert_eq!((report.errors.len(), report.sent), (1, 0), "{report:?}");
    assert!(all(&b, "chat/canvases").iter().all(|list| list == GOOD));
    let stored = std::fs::read(a.path().join(CONFIDENTIAL)).unwrap();
    assert_eq!(stored, at_rest::MAGIC);
}
