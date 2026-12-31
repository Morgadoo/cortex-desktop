//! Sync of what is kept as several files: deleted on one device while it changes on another.

use super::order_tests::{all, delete, write, Shared};
use super::tests::{device, text};
use super::*;
use cortex_artifacts::{
    Actor, AiGenerated, ArtifactType, Classification, Encoding, Envelope, Slug, Source, Uuid7,
};
use cortex_store::artifacts::{ArtifactStore, ContentFile, Create, Save};

const DOCUMENT: &str = "source/document.md";
const PICTURE: &str = "assets/picture.txt";

fn source() -> Source {
    Source {
        path: DOCUMENT.try_into().unwrap(),
        format: Slug::try_from("markdown").unwrap(),
        media_type: "text/markdown".try_into().unwrap(),
        encoding: Some(Encoding::Utf8),
    }
}

/// A document and a picture that every version has.
fn files(document: &str) -> Vec<ContentFile> {
    [(DOCUMENT, document), (PICTURE, "the same picture")]
        .map(|(path, text)| ContentFile {
            path: path.try_into().unwrap(),
            media_type: "text/plain".try_into().unwrap(),
            bytes: text.as_bytes().to_vec(),
        })
        .into()
}

fn store(dir: &tempfile::TempDir) -> ArtifactStore {
    // Sealed files need a key, and the key is one for the whole process.
    ArtifactStore::open(
        dir.path().join("chat/artifact-store"),
        cortex_artifacts::StoreKind::Sealed,
    )
}

fn create(dir: &tempfile::TempDir, document: &str) -> Uuid7 {
    let new = Create {
        artifact_type: ArtifactType::Document,
        title: "Plan".into(),
        source: source(),
        files: files(document),
        author: Actor::local_user(),
        ai_generated: AiGenerated::None,
        origin: None,
        classification: Classification::default(),
    };
    store(dir).create(new).unwrap().id
}

fn save(dir: &tempfile::TempDir, id: &Uuid7, document: &str) {
    let new = Save {
        source: source(),
        files: files(document),
        author: Actor::local_user(),
        message: None,
        title: None,
    };
    store(dir).save(id, new).unwrap();
}

/// Opens every version, as the window does, and returns their documents.
fn versions(dir: &tempfile::TempDir, id: &Uuid7) -> Vec<String> {
    let envelope: Envelope = store(dir).load(id).unwrap();
    let manifest = store(dir).manifests().into_iter().next().unwrap();
    for beside in [DOCUMENT, PICTURE] {
        assert!(manifest.with_file_name(beside).is_file(), "{beside}");
    }
    let document = |version| {
        let files = store(dir).files(version).unwrap();
        let text = |path: &str| {
            let (_, bytes) = files.iter().find(|(p, _)| p.as_str() == path).unwrap();
            String::from_utf8(bytes.clone()).unwrap()
        };
        assert_eq!(text(PICTURE), "the same picture");
        text(DOCUMENT)
    };
    envelope.versions.iter().map(document).collect()
}

#[test]
fn an_artifact_deleted_on_one_device_and_saved_on_the_other_opens_on_both() {
    for deleted_first in [true, false] {
        let shared = Shared::new();
        let (a, b) = (device(&[]), device(&[]));
        let id = create(&a, "one");
        save(&a, &id, "two");
        shared.sync(&a);
        shared.sync(&b);
        store(&a).delete(&id).unwrap();
        save(&b, &id, "three");
        let order = if deleted_first { [&a, &b] } else { [&b, &a] };
        for dir in order.into_iter().chain([&a, &b, &a]) {
            shared.sync(dir);
        }
        for dir in [&a, &b] {
            assert_eq!(versions(dir, &id), ["one", "two", "three"]);
        }
        assert_eq!(shared.sync(&b), Report::default(), "settled");
        // Deleted with no change since: it goes, and leaves nothing.
        store(&a).delete(&id).unwrap();
        for dir in [&a, &b, &a] {
            shared.sync(dir);
        }
        for dir in [&a, &b] {
            assert!(store(dir).manifests().is_empty());
            assert!(all(dir, "chat/artifact-store/blobs").is_empty());
        }
    }
}

#[test]
fn a_file_that_another_artifact_uses_outlives_the_one_that_is_deleted() {
    let shared = Shared::new();
    let (a, b) = (device(&[]), device(&[]));
    let gone = create(&a, "gone");
    shared.sync(&a);
    shared.sync(&b);
    // It has the same picture, and the other device does not know it yet.
    let stays = create(&b, "stays");
    store(&a).delete(&gone).unwrap();
    for dir in [&a, &b, &a, &b] {
        shared.sync(dir);
    }
    for dir in [&a, &b] {
        assert!(store(dir).load(&gone).is_err());
        assert_eq!(versions(dir, &stays), ["stays"]);
    }
}

#[test]
fn an_artifact_that_cannot_be_read_keeps_every_file() {
    let shared = Shared::new();
    let (a, b) = (device(&[]), device(&[]));
    let id = create(&a, "one");
    shared.sync(&a);
    shared.sync(&b);
    let before = all(&b, "chat/artifact-store/blobs").len();
    let year = store(&b).manifests()[0]
        .ancestors()
        .nth(2)
        .unwrap()
        .to_path_buf();
    let other = year.join("other");
    std::fs::create_dir_all(&other).unwrap();
    std::fs::write(other.join("artifact.json"), "{ damaged").unwrap();
    store(&a).delete(&id).unwrap();
    shared.sync(&a);
    let report = shared.sync(&b);
    assert_eq!(all(&b, "chat/artifact-store/blobs").len(), before);
    // It is named, as long as the deletions wait for it.
    let folder = named(other.strip_prefix(b.path()).unwrap());
    assert_eq!(report.unread, [folder.as_str()]);
    assert_eq!(shared.sync(&b).unread, [folder.as_str()]);
    std::fs::remove_dir_all(&other).unwrap();
    assert!(shared.sync(&b).unread.is_empty());
    assert!(all(&b, "chat/artifact-store/blobs").is_empty());
}

#[test]
fn an_artifact_that_cannot_be_read_does_not_break_another() {
    let shared = Shared::new();
    let (a, b) = (device(&[]), device(&[]));
    let (id, damaged) = (create(&a, "one"), create(&a, "damaged"));
    shared.sync(&a);
    shared.sync(&b);
    // The tree of one is gone on B, which goes on with the other.
    let tree = &store(&b).load(&damaged).unwrap().versions[0].content_hash;
    let tree = cortex_artifacts::BlobKey::of(tree);
    std::fs::remove_file(store(&b).root().join(tree.as_str())).unwrap();
    save(&b, &id, "two");
    store(&a).delete(&id).unwrap();
    store(&a).delete(&damaged).unwrap();
    // The same artifact is still in use on B.
    let manifest = store(&b).manifests();
    let of_damaged = manifest
        .iter()
        .find(|m| m.to_string_lossy().contains(&damaged.to_string()));
    let rel = named(of_damaged.unwrap().strip_prefix(b.path()).unwrap());
    write(&b, &rel, &format!("{}\n", text(b.path(), &rel).unwrap()));
    shared.sync(&a);
    let report = shared.sync(&b);
    assert_eq!(report.unread.len(), 1, "{report:?}");
    shared.sync(&a);
    let opened = |dir: &tempfile::TempDir| {
        let store = store(dir);
        let envelope = store.load(&id).unwrap();
        let read = |v| store.files(v).unwrap().len();
        envelope.versions.iter().map(read).collect::<Vec<_>>()
    };
    assert_eq!(opened(&a), [2, 2], "all of it came back");
    assert_eq!(opened(&b), [2, 2]);
    // The window gives its title, which the settings do not hold.
    let settings = Settings {
        last_unread: vec![report.unread[0].clone(), "chat/gone".into()],
        ..Settings::default()
    };
    save_settings(b.path(), &settings).unwrap();
    let saved = text(b.path(), "chat/sync.json").unwrap();
    assert!(!saved.contains("Plan"));
    assert_eq!(shown_settings(b.path()).last_unread, ["Plan", "chat/gone"]);
}

#[test]
fn a_skill_deleted_on_one_device_and_changed_on_the_other_keeps_its_files() {
    let (main, notes) = ("skills/s/SKILL.md", "skills/s/notes.md");
    for deleted_first in [true, false] {
        for changed in [main, notes] {
            let shared = Shared::new();
            let (a, b) = (device(&[(main, "# S"), (notes, "notes")]), device(&[]));
            shared.sync(&a);
            shared.sync(&b);
            delete(&a, main);
            delete(&a, notes);
            write(&b, changed, "changed");
            let order = if deleted_first { [&a, &b] } else { [&b, &a] };
            for dir in order.into_iter().chain([&a, &b, &a]) {
                shared.sync(dir);
            }
            for dir in [&a, &b] {
                let expected = |path, before| if path == changed { "changed" } else { before };
                assert_eq!(text(dir.path(), main).unwrap(), expected(main, "# S"));
                assert_eq!(text(dir.path(), notes).unwrap(), expected(notes, "notes"));
            }
            // One file of it deleted, or all with no change since, goes as before.
            delete(&a, notes);
            shared.sync(&a);
            shared.sync(&b);
            assert!(text(b.path(), notes).is_none() && text(b.path(), main).is_some());
            delete(&a, main);
            shared.sync(&a);
            shared.sync(&b);
            assert!(text(b.path(), main).is_none());
        }
    }
}
