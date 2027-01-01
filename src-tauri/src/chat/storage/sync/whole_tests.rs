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

/// Which artifact has the versions of what is in one file, that every device changes.
#[test]
fn a_device_that_joins_hides_no_earlier_versions() {
    use cortex_store::artifacts::Item as Kept;
    const INDEX: &str = "chat/artifact-store/items.json";
    let item = |name: &str| Kept {
        name: name.into(),
        artifact_type: ArtifactType::Workflow,
        subtype: None,
    };
    let values = |texts: &[&str]| -> Vec<Vec<u8>> {
        texts.iter().map(|text| text.as_bytes().to_vec()).collect()
    };
    let production = Slug::try_from("production").unwrap();
    let shared = Shared::new();
    let (a, joining) = (device(&[]), device(&[]));
    let flow = item("workflows/w");
    let of_a = store(&a);
    of_a.keep_item(&flow, &values(&["1", "2"])).unwrap();
    of_a.mark_item(&flow, b"1", &production).unwrap();
    let memories = of_a.keep_item(&item("memories/all"), &values(&["a", "b"]));
    let memories = memories.unwrap().id;
    shared.sync(&a);
    let of_joining = store(&joining);
    for name in ["memories/all", "workflows/mine"] {
        of_joining.keep_item(&item(name), &values(&["j"])).unwrap();
    }
    // Its index is the later one.
    let later = std::time::SystemTime::now() + std::time::Duration::from_secs(60);
    let index = std::fs::File::options()
        .write(true)
        .open(joining.path().join(INDEX));
    index.unwrap().set_modified(later).unwrap();
    let complete = |store: &ArtifactStore| {
        let found = store.item("workflows/w").unwrap().expect("its versions");
        assert_eq!(found.versions.len(), 2);
        assert_eq!(found.versions[0].channel, Some(production.clone()));
        assert!(store.item("workflows/mine").unwrap().is_some());
        let found = store.item("memories/all").unwrap().unwrap();
        assert_eq!(found.id, memories, "the shared one stays");
    };
    assert!(shared.sync(&joining).kept.is_empty());
    complete(&of_joining);
    for dir in [&joining, &a, &joining] {
        shared.sync(dir);
    }
    complete(&of_a);
    assert_eq!(shared.sync(&a), Report::default(), "settled");
    // An index without them, as an earlier Cortex could leave: each device adds what it has.
    write(&a, INDEX, r#"{"formatVersion": 1, "items": {}}"#);
    shared.sync(&a);
    assert!(of_a.item("workflows/w").unwrap().is_some());
}

/// An artifact (a task list is one) whose manifest is damaged on one device is left as it is there,
/// and its damage is no change to send: the other device keeps the one it can read.
#[test]
fn a_damaged_manifest_does_not_replace_the_one_elsewhere() {
    for cut_to_nothing in [true, false] {
        let shared = Shared::new();
        let (a, b) = (device(&[]), device(&[]));
        let id = create(&a, "one");
        shared.sync(&a);
        shared.sync(&b);
        let manifest = store(&b).manifests().remove(0);
        let whole = std::fs::read_to_string(&manifest).unwrap();
        let damaged = match cut_to_nothing {
            true => "",
            false => &whole[..whole.len() / 2],
        };
        std::fs::write(&manifest, damaged).unwrap();
        let report = shared.sync(&b);
        let folder = manifest.parent().unwrap().strip_prefix(b.path()).unwrap();
        assert_eq!(report.unread, [named(folder)], "it is named");
        shared.sync(&a);
        shared.sync(&b);
        assert_eq!(versions(&a, &id), ["one"]);
        assert_eq!(std::fs::read_to_string(&manifest).unwrap(), damaged);
        // Repaired, it goes on.
        std::fs::write(&manifest, &whole).unwrap();
        assert!(shared.sync(&b).unread.is_empty());
        assert_eq!(versions(&b, &id), ["one"]);
    }
}

/// The same for the contents: no stored file of an artifact is empty, so one that is was damaged.
#[test]
fn a_stored_file_that_became_empty_does_not_replace_the_one_elsewhere() {
    let shared = Shared::new();
    let (a, b) = (device(&[]), device(&[]));
    let id = create(&a, "one");
    shared.sync(&a);
    shared.sync(&b);
    let blobs: Vec<_> = walkdir::WalkDir::new(store(&b).root().join("blobs"))
        .into_iter()
        .flatten()
        .filter(|e| e.metadata().is_ok_and(|m| m.is_file() && m.len() > 0))
        .collect();
    assert!(!blobs.is_empty());
    for blob in &blobs {
        std::fs::write(blob.path(), "").unwrap();
    }
    let place = shared.place();
    let report = sync_once(b.path(), &place, &shared.key());
    assert_eq!((report.sent, report.errors.len()), (0, blobs.len()));
    shared.sync(&a);
    assert_eq!(versions(&a, &id), ["one"]);
}

/// What an artifact is made of stays as it is on the device where it was damaged, and is not sent.
#[test]
fn damaged_contents_of_an_artifact_are_not_sent() {
    for of in ["blobs", "artifacts"] {
        for damage in ["7", "cut"] {
            let shared = Shared::new();
            let (a, b) = (device(&[]), device(&[]));
            create(&a, "words");
            shared.sync(&a);
            let of = a.path().join("chat/artifact-store").join(of);
            let files = walkdir::WalkDir::new(of).into_iter().flatten();
            let of_store = |e: &walkdir::DirEntry| {
                e.path().ends_with("artifact.json") || e.path().to_string_lossy().contains("blobs")
            };
            let files = files.filter(|e| e.file_type().is_file() && of_store(e));
            let files: Vec<PathBuf> = files.map(|e| e.path().to_owned()).collect();
            assert!(!files.is_empty());
            let good: Vec<Vec<u8>> = files.iter().map(|f| std::fs::read(f).unwrap()).collect();
            for file in &files {
                std::fs::write(file, damage).unwrap();
            }
            let report = sync_once(a.path(), &shared.place(), &shared.key());
            assert_eq!(report.errors.len() + report.unread.len(), files.len());
            assert_eq!((report.sent, report.received), (0, 0), "{report:?}");
            shared.sync(&b);
            for (file, good) in files.iter().zip(good) {
                assert_eq!(std::fs::read(file).unwrap(), damage.as_bytes());
                let there = b.path().join(file.strip_prefix(a.path()).unwrap());
                assert_eq!(std::fs::read(there).unwrap(), good);
            }
        }
    }
}
