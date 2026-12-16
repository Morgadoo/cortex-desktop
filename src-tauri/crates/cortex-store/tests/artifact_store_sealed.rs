//! The artifact store under encryption at rest. A test binary of its own: the at-rest key is
//! process-wide, so this test must not share a process with tests that turn encryption on and
//! off for other folders.

use cortex_artifacts::{
    Actor, AiGenerated, ArtifactType, Encoding, Saved, Slug, Source, StoreKind,
};
use cortex_store::artifacts::{ArtifactStore, ContentFile, Create, Save};
use cortex_store::at_rest;

const SECRET: &str = "the merger closes on Friday";
const TITLE: &str = "Confidential merger plan";

fn source() -> Source {
    Source {
        path: "source/document.md".try_into().unwrap(),
        format: Slug::try_from("markdown").unwrap(),
        media_type: "text/markdown".try_into().unwrap(),
        encoding: Some(Encoding::Utf8),
    }
}

fn files(text: &str) -> Vec<ContentFile> {
    vec![ContentFile {
        path: "source/document.md".try_into().unwrap(),
        media_type: "text/markdown".try_into().unwrap(),
        bytes: text.as_bytes().to_vec(),
    }]
}

#[test]
fn nothing_is_on_disk_in_the_clear_while_encryption_is_on() {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path();
    at_rest::enable_with(config, [3u8; 32]).unwrap();
    let store = ArtifactStore::local(config);
    let created = store
        .create(Create {
            artifact_type: ArtifactType::Document,
            title: TITLE.into(),
            source: source(),
            files: files(&format!("# Plan\n{SECRET}.")),
            author: Actor::local_user(),
            ai_generated: AiGenerated::None,
            origin: None,
        })
        .unwrap();
    let (_, saved) = store
        .save(
            &created.id,
            Save {
                source: source(),
                files: files(&format!("# Plan\n{SECRET}, at noon.")),
                author: Actor::local_user(),
                message: None,
                title: None,
            },
        )
        .unwrap();
    assert!(matches!(saved, Saved::Added(_)));

    let on_disk: Vec<_> = walkdir::WalkDir::new(store.root())
        .into_iter()
        .flatten()
        .filter(|e| e.file_type().is_file())
        .map(|e| e.into_path())
        .collect();
    // A manifest, the source view, and two file blobs and two tree blobs.
    assert_eq!(on_disk.len(), 6, "{on_disk:?}");
    for path in &on_disk {
        let raw = std::fs::read(path).unwrap();
        let text = String::from_utf8_lossy(&raw);
        assert!(
            raw.starts_with(at_rest::MAGIC),
            "{} is sealed",
            path.display()
        );
        assert!(!text.contains("merger"), "{} leaks content", path.display());
        let name = path.to_string_lossy().to_lowercase();
        assert!(!name.contains("merger"), "{name} leaks the title");
    }

    // With the key, everything reads back, also after reopening the store.
    let store = ArtifactStore::open(store.root().to_path_buf(), StoreKind::Sealed);
    let envelope = store.load(&created.id).unwrap();
    assert_eq!(envelope.title, TITLE);
    assert_eq!(envelope.versions.len(), 2);
    let first = store.files(&envelope.versions[0]).unwrap();
    assert_eq!(first[0].1, format!("# Plan\n{SECRET}.").into_bytes());

    // Turning encryption off writes the store back in the clear, like the rest of the folder.
    at_rest::disable_files(config).unwrap();
    let manifest = walkdir::WalkDir::new(store.root())
        .into_iter()
        .flatten()
        .find(|e| e.file_name() == "artifact.json")
        .unwrap();
    assert!(std::fs::read_to_string(manifest.path())
        .unwrap()
        .contains(TITLE));
}
