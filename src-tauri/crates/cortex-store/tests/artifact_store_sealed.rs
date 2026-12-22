//! The artifact store under encryption at rest: sealed by default (decision B5), with the
//! switch on or off. A test binary of its own: the at-rest key is process-wide, so this test
//! must not share a process with tests that turn encryption on and off for other folders.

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

/// Every file under the store, which must all be sealed and say nothing about the content.
fn assert_sealed(store: &ArtifactStore, files_expected: usize) {
    let on_disk: Vec<_> = walkdir::WalkDir::new(store.root())
        .into_iter()
        .flatten()
        .filter(|e| e.file_type().is_file())
        .map(|e| e.into_path())
        .collect();
    assert_eq!(on_disk.len(), files_expected, "{on_disk:?}");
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
}

fn create(store: &ArtifactStore, text: &str) -> cortex_artifacts::Envelope {
    store
        .create(Create {
            artifact_type: ArtifactType::Document,
            title: TITLE.into(),
            source: source(),
            files: files(text),
            author: Actor::local_user(),
            ai_generated: AiGenerated::None,
            origin: None,
            classification: cortex_artifacts::Classification::default(),
        })
        .unwrap()
}

/// One test, in order: the at-rest key is process-wide, so the steps must not run in parallel.
#[test]
fn the_store_is_sealed_by_default_and_whatever_the_switch_says() {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path();

    // Default settings: the switch is off. At start the app holds the key (as `unlock` does with
    // the keychain's key), and the artifact store alone is sealed.
    assert!(!at_rest::marker(config).enabled);
    at_rest::unlock(config.to_path_buf(), Some([3u8; 32]));
    let store = ArtifactStore::local(config);
    let created = create(&store, &format!("# Plan\n{SECRET}."));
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
    // A manifest, the source view, and two file blobs and two tree blobs.
    assert_sealed(&store, 6);
    let other = config.join("chat/knowledge.json");
    at_rest::write(&other, "plain notes").unwrap();
    assert_eq!(std::fs::read_to_string(&other).unwrap(), "plain notes");
    // The activity log is sealed too, with the switch off (R6.11).
    let audit = config.join("chat/audit/seg-00000001.jsonl");
    std::fs::create_dir_all(audit.parent().unwrap()).unwrap();
    at_rest::write(&audit, "the merger tool call").unwrap();
    assert!(std::fs::read(&audit).unwrap().starts_with(at_rest::MAGIC));
    assert_eq!(
        at_rest::read_to_string(&audit).unwrap(),
        "the merger tool call"
    );

    // With the key, everything reads back, also after reopening the store.
    let store = ArtifactStore::open(store.root().to_path_buf(), StoreKind::Sealed);
    let envelope = store.load(&created.id).unwrap();
    assert_eq!(envelope.title, TITLE);
    assert_eq!(envelope.versions.len(), 2);
    let first = store.files(&envelope.versions[0]).unwrap();
    assert_eq!(first[0].1, format!("# Plan\n{SECRET}.").into_bytes());

    // A file left in the clear (written while no key was in hand) is sealed at the next start.
    let stray = store.root().join("artifacts/stray.json");
    std::fs::write(&stray, "merger notes").unwrap();
    at_rest::unlock(config.to_path_buf(), Some([3u8; 32]));
    assert_sealed(&store, 7);
    std::fs::remove_file(&stray).unwrap();

    // The switch on seals the rest of the folder with the same key; off, the store stays sealed.
    let key = at_rest::held_key().unwrap();
    at_rest::enable_with(config, key).unwrap();
    assert!(std::fs::read(&other).unwrap().starts_with(at_rest::MAGIC));
    at_rest::disable_files(config).unwrap();
    at_rest::hold(config, key);
    assert_eq!(std::fs::read_to_string(&other).unwrap(), "plain notes");
    assert!(
        std::fs::read(&audit).unwrap().starts_with(at_rest::MAGIC),
        "turning the switch off keeps the activity log sealed"
    );
    assert_sealed(&store, 6);
    assert_eq!(store.load(&created.id).unwrap().versions.len(), 2);

    // When it was last opened is one more file of the store, sealed, naming no title.
    store.mark_opened(&created.id).unwrap();
    assert_sealed(&store, 7);
    assert!(store.opened().contains_key(&created.id.to_string()));

    sealed_run_references(config);

    // Without the key, the store is locked rather than written in the clear.
    let locked_dir = tempfile::tempdir().unwrap();
    at_rest::unlock(locked_dir.path().to_path_buf(), None);
    let locked = ArtifactStore::local(locked_dir.path());
    let err = locked
        .create(Create {
            artifact_type: ArtifactType::Document,
            title: TITLE.into(),
            source: source(),
            files: files("x"),
            author: Actor::local_user(),
            ai_generated: AiGenerated::None,
            origin: None,
            classification: cortex_artifacts::Classification::default(),
        })
        .unwrap_err();
    assert!(err.is_locked(), "{err}");
    let log = locked_dir.path().join("chat/audit/head.json");
    std::fs::create_dir_all(log.parent().unwrap()).unwrap();
    assert!(
        at_rest::write(&log, "{}").is_err(),
        "without the key nothing reaches the activity log in the clear"
    );

    // A plain store (a folder chosen for a Projeto, R4.6) is never sealed.
    let chosen = config.join("chat/artifact-store-plain-choice");
    let plain = ArtifactStore::open(&chosen, StoreKind::Plain);
    create(&plain, "visible text");
    let manifest = walkdir::WalkDir::new(&chosen)
        .into_iter()
        .flatten()
        .find(|e| e.file_name() == "artifact.json")
        .unwrap();
    assert!(std::fs::read_to_string(manifest.path())
        .unwrap()
        .contains(TITLE));
}

fn sealed_run_references(config: &std::path::Path) {
    use cortex_artifacts::{Classification, Invocation};
    let store = ArtifactStore::local(config);
    let mut id = None;
    for (run, classification) in [
        ("first", Classification::Internal),
        ("second", Classification::Restricted),
        ("third", Classification::Public),
    ] {
        let invocation: Invocation = serde_json::from_value(serde_json::json!({
            "agentRun":{"agentId":"reviewer","agentName":"merger","taskId":"daily","runId":run,
                "trigger":"manual","startedAt":"2026-12-16T10:00:00Z","endedAt":"2026-12-16T10:02:11Z"},
            "chatId":"chat-1","model":"merger-model","effort":"deep","place":"computer"
        })).unwrap();
        let created = store
            .put_run_output(
                id.as_ref(),
                Create {
                    artifact_type: ArtifactType::Document,
                    title: TITLE.into(),
                    source: source(),
                    files: files(SECRET),
                    author: Actor::local_user(),
                    ai_generated: AiGenerated::Generated,
                    origin: None,
                    classification,
                },
                &invocation,
                true,
                "Report".into(),
            )
            .unwrap();
        id = Some(created.id);
    }
    assert_sealed(&store, 11);
    let reopened = ArtifactStore::local(config).load(&id.unwrap()).unwrap();
    assert_eq!(reopened.versions.len(), 1);
    assert_eq!(reopened.provenance.run_outputs.unwrap().len(), 3);
    assert_eq!(reopened.classification, Classification::Restricted);
    assert!(reopened.classification.stays_here());
}
