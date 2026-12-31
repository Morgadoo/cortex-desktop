use super::*;

use cortex_artifacts::{BlobKey, Encoding, Slug};

mod routine_outputs;

fn markdown_source() -> Source {
    Source {
        path: "source/document.md".try_into().unwrap(),
        format: Slug::try_from("markdown").unwrap(),
        media_type: "text/markdown".try_into().unwrap(),
        encoding: Some(Encoding::Utf8),
    }
}

fn doc(text: &str) -> Vec<ContentFile> {
    vec![ContentFile {
        path: "source/document.md".try_into().unwrap(),
        media_type: "text/markdown".try_into().unwrap(),
        bytes: text.as_bytes().to_vec(),
    }]
}

fn create(store: &ArtifactStore, title: &str, text: &str) -> Envelope {
    store
        .create(Create {
            artifact_type: ArtifactType::Document,
            title: title.into(),
            source: markdown_source(),
            files: doc(text),
            author: Actor::local_user(),
            ai_generated: AiGenerated::None,
            origin: None,
            classification: cortex_artifacts::Classification::default(),
        })
        .unwrap()
}

fn save(store: &ArtifactStore, id: &Uuid7, text: &str) -> (Envelope, Saved) {
    store
        .save(
            id,
            Save {
                source: markdown_source(),
                files: doc(text),
                author: Actor::local_user(),
                message: None,
                title: None,
            },
        )
        .unwrap()
}

fn text_of(store: &ArtifactStore, version: &Version) -> String {
    let files = store.files(version).unwrap();
    String::from_utf8(files[0].1.clone()).unwrap()
}

/// Every blob file under the store.
fn blob_files(store: &ArtifactStore) -> Vec<PathBuf> {
    walkdir::WalkDir::new(store.root().join("blobs"))
        .into_iter()
        .flatten()
        .filter(|e| e.file_type().is_file())
        .map(|e| e.into_path())
        .collect()
}

#[test]
fn versions_grow_and_old_ones_stay_readable() {
    let dir = tempfile::tempdir().unwrap();
    let store = ArtifactStore::open(dir.path(), StoreKind::Sealed);
    let first = create(&store, "Plan", "draft 0");
    for n in 1..=60 {
        let (_, saved) = save(&store, &first.id, &format!("draft {n}"));
        assert!(matches!(saved, Saved::Added(_)));
    }
    let envelope = store.load(&first.id).unwrap();
    assert_eq!(envelope.versions.len(), 61, "no cap (C3)");
    assert_eq!(text_of(&store, &envelope.versions[0]), "draft 0");
    assert_eq!(
        text_of(&store, envelope.head_version().unwrap()),
        "draft 60"
    );
    assert_eq!(envelope.versions[1].parents, vec![envelope.versions[0].id]);
}

#[test]
fn an_unchanged_save_adds_no_version_and_writes_no_blob() {
    let dir = tempfile::tempdir().unwrap();
    let store = ArtifactStore::open(dir.path(), StoreKind::Sealed);
    let first = create(&store, "Plan", "same");
    let blobs = blob_files(&store);
    let (envelope, saved) = save(&store, &first.id, "same");
    assert_eq!(saved, Saved::Unchanged);
    assert_eq!(envelope.versions.len(), 1);
    assert_eq!(
        store.load(&first.id).unwrap(),
        first,
        "nothing was rewritten"
    );
    assert_eq!(blob_files(&store), blobs);
}

#[test]
fn identical_content_is_one_blob() {
    let dir = tempfile::tempdir().unwrap();
    let store = ArtifactStore::open(dir.path(), StoreKind::Sealed);
    let a = create(&store, "One", "the same text");
    // A file and its tree.
    assert_eq!(blob_files(&store).len(), 2);
    let b = create(&store, "Two", "the same text");
    assert_ne!(a.id, b.id);
    assert_eq!(a.versions[0].content_hash, b.versions[0].content_hash);
    assert_eq!(
        blob_files(&store).len(),
        2,
        "the second artifact wrote no blob"
    );
    // Going back to earlier content reuses its blobs too.
    save(&store, &a.id, "other");
    assert_eq!(blob_files(&store).len(), 4);
    save(&store, &a.id, "the same text");
    assert_eq!(blob_files(&store).len(), 4);
    assert_eq!(store.load(&a.id).unwrap().versions.len(), 3);
}

#[test]
fn a_title_change_alone_adds_no_version() {
    let dir = tempfile::tempdir().unwrap();
    let store = ArtifactStore::open(dir.path(), StoreKind::Sealed);
    let first = create(&store, "Plan", "text");
    let (envelope, saved) = store
        .save(
            &first.id,
            Save {
                source: markdown_source(),
                files: doc("text"),
                author: Actor::local_user(),
                message: None,
                title: Some("Trip plan".into()),
            },
        )
        .unwrap();
    assert_eq!(saved, Saved::Unchanged);
    assert_eq!(envelope.title, "Trip plan");
    assert_eq!(store.load(&first.id).unwrap().title, "Trip plan");
    assert_eq!(store.load(&first.id).unwrap().versions.len(), 1);
}

#[test]
fn the_store_reopens_with_everything() {
    let dir = tempfile::tempdir().unwrap();
    let id = {
        let store = ArtifactStore::open(dir.path(), StoreKind::Sealed);
        let first = create(&store, "Notes", "# Notes\nhello");
        save(&store, &first.id, "# Notes\nhello world");
        first.id
    };
    let store = ArtifactStore::open(dir.path(), StoreKind::Sealed);
    let listed = store.list();
    assert_eq!(listed.len(), 1);
    let envelope = store.load(&id).unwrap();
    assert_eq!(envelope, listed[0]);
    assert_eq!(envelope.versions.len(), 2);
    assert_eq!(text_of(&store, &envelope.versions[0]), "# Notes\nhello");
    assert_eq!(
        text_of(&store, envelope.head_version().unwrap()),
        "# Notes\nhello world"
    );
    // The head is also a plain file in the folder, for people.
    let folder = store.folder(&id).unwrap();
    assert_eq!(
        std::fs::read_to_string(folder.join("source/document.md")).unwrap(),
        "# Notes\nhello world"
    );
}

#[test]
fn a_damaged_blob_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let store = ArtifactStore::open(dir.path(), StoreKind::Sealed);
    let first = create(&store, "Plan", "the real text");
    let hash = ContentHash::of(b"the real text");
    let blob = under(store.root(), BlobKey::of(&hash).as_str());
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    std::io::Write::write_all(&mut gz, b"a forged text").unwrap();
    std::fs::write(&blob, gz.finish().unwrap()).unwrap();
    let err = store.files(&first.versions[0]).unwrap_err();
    assert!(err.to_string().contains("damaged"), "{err}");
}

#[test]
fn sealed_folders_hide_the_title_and_plain_ones_show_it() {
    let dir = tempfile::tempdir().unwrap();
    let sealed = ArtifactStore::open(dir.path().join("sealed"), StoreKind::Sealed);
    let plain = ArtifactStore::open(dir.path().join("plain"), StoreKind::Plain);
    let a = create(&sealed, "Plano secreto", "x");
    let b = create(&plain, "Plano secreto", "x");
    let a_folder = sealed.folder(&a.id).unwrap();
    assert_eq!(
        a_folder.file_name().unwrap().to_string_lossy(),
        a.id.to_string()
    );
    let names: Vec<String> = walkdir::WalkDir::new(sealed.root())
        .into_iter()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().to_lowercase())
        .collect();
    assert!(!names.iter().any(|n| n.contains("secreto")), "{names:?}");
    let b_folder = plain.folder(&b.id).unwrap();
    assert_eq!(
        b_folder.file_name().unwrap().to_string_lossy(),
        format!("plano-secreto-{}", b.id.last8())
    );
    assert_eq!(plain.load(&b.id).unwrap(), b);
    // Renaming keeps the folder.
    plain
        .save(
            &b.id,
            Save {
                source: markdown_source(),
                files: doc("x"),
                author: Actor::local_user(),
                message: None,
                title: Some("Another name".into()),
            },
        )
        .unwrap();
    assert_eq!(plain.folder(&b.id).unwrap(), b_folder);
}

#[test]
fn a_multi_file_version_round_trips() {
    let dir = tempfile::tempdir().unwrap();
    let store = ArtifactStore::open(dir.path(), StoreKind::Sealed);
    let file = |path: &str, media: &str, text: &str| ContentFile {
        path: path.try_into().unwrap(),
        media_type: media.try_into().unwrap(),
        bytes: text.as_bytes().to_vec(),
    };
    let source = Source {
        path: "source/index.html".try_into().unwrap(),
        format: Slug::try_from("html").unwrap(),
        media_type: "text/html".try_into().unwrap(),
        encoding: Some(Encoding::Utf8),
    };
    let files = vec![
        file("source/index.html", "text/html", "<link href=style.css>"),
        file("source/style.css", "text/css", "h1{color:red}"),
        file("source/js/app.js", "text/javascript", "1"),
    ];
    let app = store
        .create(Create {
            artifact_type: ArtifactType::App,
            title: "App".into(),
            source: source.clone(),
            files: files.clone(),
            author: Actor::local_user(),
            ai_generated: AiGenerated::Generated,
            origin: None,
            classification: cortex_artifacts::Classification::default(),
        })
        .unwrap();
    assert_eq!(app.assets.as_ref().unwrap().len(), 2);
    let back = store.files(&app.versions[0]).unwrap();
    let mut paths: Vec<&str> = back.iter().map(|(p, _)| p.as_str()).collect();
    paths.sort();
    assert_eq!(
        paths,
        ["source/index.html", "source/js/app.js", "source/style.css"]
    );
    // Dropping a file removes it from the folder's view, not from the history.
    let (after, _) = store
        .save(
            &app.id,
            Save {
                source,
                files: files[..2].to_vec(),
                author: Actor::local_user(),
                message: None,
                title: None,
            },
        )
        .unwrap();
    let folder = store.folder(&app.id).unwrap();
    assert!(!folder.join("source/js/app.js").exists());
    assert!(folder.join("source/style.css").exists());
    assert_eq!(after.assets.as_ref().unwrap().len(), 1);
    assert_eq!(store.files(&after.versions[0]).unwrap().len(), 3);
}

#[test]
fn an_invalid_manifest_is_not_listed() {
    let dir = tempfile::tempdir().unwrap();
    let store = ArtifactStore::open(dir.path(), StoreKind::Sealed);
    create(&store, "Good", "x");
    let bad = store.artifacts_dir().join("2026").join("not-an-artifact");
    std::fs::create_dir_all(&bad).unwrap();
    std::fs::write(bad.join(MANIFEST), r#"{"schemaVersion": 1}"#).unwrap();
    assert_eq!(store.list().len(), 1);
    assert!(matches!(
        store.load(&Uuid7::new()),
        Err(StoreError::NotFound { .. })
    ));
}

fn docx_export(from_version: Uuid7, bytes: &[u8]) -> NewExport {
    NewExport {
        format: Slug::try_from("docx").unwrap(),
        path: ExportPath::try_from("exports/document.docx").unwrap(),
        media_type: "application/vnd.openxmlformats-officedocument.wordprocessingml.document"
            .try_into()
            .unwrap(),
        bytes: bytes.to_vec(),
        tool: Some("test".into()),
        from_version,
    }
}

#[test]
fn an_export_is_recorded_with_its_version() {
    let dir = tempfile::tempdir().unwrap();
    let store = ArtifactStore::open(dir.path(), StoreKind::Plain);
    let first = create(&store, "Plan", "draft 0");
    let (second, _) = save(&store, &first.id, "draft 1");
    let envelope = store
        .record_export(&first.id, docx_export(second.head, b"PK fake docx"))
        .unwrap();
    let exports = envelope.exports.clone().unwrap();
    assert_eq!(exports.len(), 1);
    assert_eq!(exports[0].format.as_str(), "docx");
    assert_eq!(exports[0].path.as_str(), "exports/document.docx");
    assert_eq!(exports[0].from_version, second.head);
    assert_eq!(
        exports[0].content_hash,
        Some(ContentHash::of(b"PK fake docx"))
    );
    assert!(!envelope.is_out_of_date(&exports[0]));
    // Recorded on disk, valid, with the copy beside the manifest.
    let reread = store.load(&first.id).unwrap();
    assert_eq!(reread.exports, envelope.exports);
    reread.validate().unwrap();
    let copy = store
        .folder(&first.id)
        .unwrap()
        .join("exports")
        .join("document.docx");
    assert_eq!(std::fs::read(copy).unwrap(), b"PK fake docx");
}

#[test]
fn exporting_twice_keeps_one_entry() {
    let dir = tempfile::tempdir().unwrap();
    let store = ArtifactStore::open(dir.path(), StoreKind::Plain);
    let first = create(&store, "Plan", "draft 0");
    store
        .record_export(&first.id, docx_export(first.head, b"one"))
        .unwrap();
    let (second, _) = save(&store, &first.id, "draft 1");
    let envelope = store
        .record_export(&first.id, docx_export(second.head, b"two"))
        .unwrap();
    let exports = envelope.exports.unwrap();
    assert_eq!(exports.len(), 1);
    assert_eq!(exports[0].from_version, second.head);
}

#[test]
fn an_edit_makes_an_export_out_of_date() {
    let dir = tempfile::tempdir().unwrap();
    let store = ArtifactStore::open(dir.path(), StoreKind::Plain);
    let first = create(&store, "Plan", "draft 0");
    store
        .record_export(&first.id, docx_export(first.head, b"one"))
        .unwrap();
    let (edited, _) = save(&store, &first.id, "draft 1");
    let export = edited.exports.clone().unwrap().remove(0);
    assert_eq!(export.from_version, first.head);
    assert!(edited.is_out_of_date(&export));
    // The copy is left where it was by the save.
    let copy = store
        .folder(&first.id)
        .unwrap()
        .join("exports/document.docx");
    assert!(copy.is_file());
}

#[test]
fn an_export_from_an_unknown_version_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let store = ArtifactStore::open(dir.path(), StoreKind::Plain);
    let first = create(&store, "Plan", "draft 0");
    assert!(store
        .record_export(&first.id, docx_export(Uuid7::new(), b"x"))
        .is_err());
    assert!(store.load(&first.id).unwrap().exports.is_none());
}

#[test]
fn deleting_removes_the_folder_and_unshared_blobs() {
    let dir = tempfile::tempdir().unwrap();
    let store = ArtifactStore::open(dir.path(), StoreKind::Sealed);
    // "shared" is a file of both artifacts; "letter v2" only of the one deleted.
    let keep = create(&store, "Kept", "shared");
    let gone = create(&store, "Draft letter", "shared");
    save(&store, &gone.id, "letter v2");
    store
        .record_export(
            &gone.id,
            docx_export(store.load(&gone.id).unwrap().head, b"docx"),
        )
        .unwrap();
    let folder = store.folder(&gone.id).unwrap();
    assert_eq!(blob_files(&store).len(), 4, "two files and two trees");

    store.delete(&gone.id).unwrap();

    assert!(
        !folder.exists(),
        "the folder, its view and exports are gone"
    );
    assert!(matches!(
        store.load(&gone.id),
        Err(StoreError::NotFound { .. })
    ));
    // The shared file and its tree stay; the deleted artifact's own file and tree do not.
    assert_eq!(blob_files(&store).len(), 2);
    let kept = store.load(&keep.id).unwrap();
    assert_eq!(text_of(&store, kept.head_version().unwrap()), "shared");
}

/// Its file may be one that the deleted artifact had too.
#[test]
fn deleting_leaves_the_files_of_an_artifact_that_cannot_be_read() {
    let dir = tempfile::tempdir().unwrap();
    let store = ArtifactStore::open(dir.path(), StoreKind::Sealed);
    let damaged = create(&store, "Damaged", "shared");
    let gone = create(&store, "Gone", "shared");
    let manifest = store.folder(&damaged.id).unwrap().join(MANIFEST);
    let whole = std::fs::read(&manifest).unwrap();
    std::fs::write(&manifest, b"{").unwrap();

    store.delete(&gone.id).unwrap();

    std::fs::write(&manifest, whole).unwrap();
    let damaged = store.load(&damaged.id).unwrap();
    assert_eq!(text_of(&store, damaged.head_version().unwrap()), "shared");
}

/// "Could not be listed" is not "has none".
#[cfg(unix)]
#[test]
fn a_folder_that_cannot_be_listed_is_not_an_empty_one() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let store = ArtifactStore::open(dir.path(), StoreKind::Sealed);
    assert!(store.needed().unread.is_empty(), "no artifact yet");
    let closed = create(&store, "Closed", "shared");
    let gone = create(&store, "Gone", "shared");
    std::fs::write(store.artifacts_dir().join("note.txt"), "x").unwrap();
    assert!(store.needed().unread.is_empty());

    let folder = store.folder(&closed.id).unwrap();
    let year = folder.parent().unwrap().to_path_buf();
    let mode = |path: &Path, mode| {
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
    };
    mode(&folder, 0o000);
    // Who may read everything has nothing closed.
    if std::fs::read_dir(&folder).is_err() {
        assert_eq!(store.needed().unread, std::slice::from_ref(&folder));
        store.delete(&gone.id).unwrap();
        mode(&year, 0o000);
        assert_eq!(store.needed().unread, std::slice::from_ref(&year));
        assert_eq!(store.first_needed().unread, std::slice::from_ref(&year));
        mode(&year, 0o700);
    }
    mode(&folder, 0o700);
    let closed = store.load(&closed.id).unwrap();
    assert_eq!(text_of(&store, closed.head_version().unwrap()), "shared");
}

#[test]
fn deleting_an_unknown_id_is_not_found() {
    let dir = tempfile::tempdir().unwrap();
    let store = ArtifactStore::open(dir.path(), StoreKind::Sealed);
    create(&store, "Plan", "text");
    let unknown = Uuid7::new();
    assert!(matches!(
        store.delete(&unknown),
        Err(StoreError::NotFound { .. })
    ));
    assert_eq!(store.list().len(), 1);
}

#[test]
fn a_deleted_artifact_is_not_listed() {
    let dir = tempfile::tempdir().unwrap();
    for kind in [StoreKind::Sealed, StoreKind::Plain] {
        let store = ArtifactStore::open(dir.path().join(format!("{kind:?}")), kind);
        let a = create(&store, "One", "first");
        let b = create(&store, "Two", "second");
        store.delete(&a.id).unwrap();
        let listed: Vec<Uuid7> = store.list().into_iter().map(|e| e.id).collect();
        assert_eq!(listed, vec![b.id], "{kind:?}");
        // Nothing of "first" is left on disk.
        assert_eq!(blob_files(&store).len(), 2, "{kind:?}");
    }
}

#[test]
fn opening_is_recorded_and_forgotten_on_delete() {
    let dir = tempfile::tempdir().unwrap();
    for kind in [StoreKind::Sealed, StoreKind::Plain] {
        let store = ArtifactStore::open(dir.path().join(format!("{kind:?}")), kind);
        assert!(store.opened().is_empty(), "{kind:?}: none before any open");
        let a = create(&store, "One", "first");
        let b = create(&store, "Two", "second");
        store.mark_opened(&a.id).unwrap();
        store.mark_opened(&b.id).unwrap();
        let times = store.opened();
        assert_eq!(times.len(), 2, "{kind:?}");
        assert!(times[&a.id.to_string()].at() <= Timestamp::now().at());
        // Opening is not a change: no version, no new modified time.
        assert_eq!(store.load(&a.id).unwrap().versions.len(), 1);
        assert!(matches!(
            store.mark_opened(&Uuid7::new()),
            Err(StoreError::NotFound { .. })
        ));
        store.delete(&a.id).unwrap();
        let times = store.opened();
        assert!(!times.contains_key(&a.id.to_string()), "{kind:?}");
        assert!(times.contains_key(&b.id.to_string()), "{kind:?}");
        // A damaged file reads as no times, and the next open writes it again.
        std::fs::write(store.root().join("opened.json"), "not json").unwrap();
        assert!(store.opened().is_empty(), "{kind:?}");
        store.mark_opened(&b.id).unwrap();
        assert_eq!(store.opened().len(), 1, "{kind:?}");
    }
}

fn import(store: &ArtifactStore, title: &str, text: &str, original: &[u8]) -> Envelope {
    store
        .create_with_original(
            Create {
                artifact_type: ArtifactType::Document,
                title: title.into(),
                source: markdown_source(),
                files: doc(text),
                author: Actor::local_user(),
                ai_generated: AiGenerated::None,
                origin: None,
                classification: cortex_artifacts::Classification::default(),
            },
            Original {
                name: "report.docx".into(),
                bytes: original.to_vec(),
            },
        )
        .unwrap()
}

#[test]
fn an_imported_file_is_kept_and_named_in_provenance() {
    let dir = tempfile::tempdir().unwrap();
    let store = ArtifactStore::open(dir.path(), StoreKind::Sealed);
    let original = b"PK\x03\x04 the original bytes".to_vec();
    let made = import(&store, "Report", "# Report", &original);
    let sources = made.provenance.sources.clone().unwrap();
    assert_eq!(sources.len(), 1);
    assert_eq!(sources[0].kind, SourceKind::File);
    assert_eq!(sources[0].reference, "upload:report.docx");
    assert_eq!(sources[0].hash, Some(ContentHash::of(&original)));
    assert_eq!(store.original(&made).unwrap(), Some(original.clone()));
    // An edit keeps the record and the bytes.
    let (edited, _) = save(&store, &made.id, "# Report\n\nMore.");
    assert_eq!(edited.provenance.sources, Some(sources));
    assert_eq!(store.original(&edited).unwrap(), Some(original));
    // A plain artifact has none.
    let plain = create(&store, "Plain", "text");
    assert_eq!(store.original(&plain).unwrap(), None);
}

#[test]
fn deleting_an_import_removes_its_original_unless_shared() {
    let dir = tempfile::tempdir().unwrap();
    let store = ArtifactStore::open(dir.path(), StoreKind::Sealed);
    let a = import(&store, "A", "first", b"same file");
    let b = import(&store, "B", "second", b"same file");
    // Two files, two trees and one original.
    assert_eq!(blob_files(&store).len(), 5);
    store.delete(&a.id).unwrap();
    assert_eq!(
        blob_files(&store).len(),
        3,
        "B's file, tree and the shared original"
    );
    let b = store.load(&b.id).unwrap();
    assert_eq!(store.original(&b).unwrap(), Some(b"same file".to_vec()));
    store.delete(&b.id).unwrap();
    assert!(blob_files(&store).is_empty(), "nothing of either is left");
}

#[test]
fn an_exports_kept_copy_is_read_back_and_checked() {
    let dir = tempfile::tempdir().unwrap();
    let store = ArtifactStore::open(dir.path(), StoreKind::Sealed);
    let first = create(&store, "Plan", "draft 0");
    let envelope = store
        .record_export(&first.id, docx_export(first.head, b"PK fake docx"))
        .unwrap();
    let export = &envelope.exports.clone().unwrap()[0];
    assert_eq!(
        store.export_bytes(&envelope, export).unwrap().as_deref(),
        Some(&b"PK fake docx"[..])
    );
    // A copy changed on disk is not handed out.
    let copy = store
        .folder(&first.id)
        .unwrap()
        .join("exports/document.docx");
    std::fs::write(&copy, b"tampered").unwrap();
    assert!(store.export_bytes(&envelope, export).is_err());
    // A copy no longer on disk is none.
    std::fs::remove_file(&copy).unwrap();
    assert_eq!(store.export_bytes(&envelope, export).unwrap(), None);
}

#[test]
fn sources_without_a_kept_copy_are_named_and_survive_a_save() {
    let dir = tempfile::tempdir().unwrap();
    let store = ArtifactStore::open(dir.path(), StoreKind::Sealed);
    let link = SourceRef {
        kind: SourceKind::Web,
        reference: "https://example.com/skills/report/SKILL.md".into(),
        hash: None,
        retrieved_at: Some(Timestamp::now()),
        source_id: None,
    };
    let made = store
        .create_with_sources(
            Create {
                artifact_type: ArtifactType::Document,
                title: "Linked".into(),
                source: markdown_source(),
                files: doc("one"),
                author: Actor::local_user(),
                ai_generated: AiGenerated::None,
                origin: None,
                classification: cortex_artifacts::Classification::default(),
            },
            vec![link.clone()],
        )
        .unwrap();
    assert_eq!(made.provenance.sources, Some(vec![link.clone()]));
    // Nothing is kept for it: no original to read back.
    assert_eq!(store.original(&made).unwrap(), None);
    let (saved, _) = save(&store, &made.id, "two");
    assert_eq!(saved.provenance.sources, Some(vec![link]));
    assert_eq!(saved.versions.len(), 2);
}

#[test]
fn an_apps_data_goes_with_it_and_an_older_copy_does_not_replace_it() {
    let dir = tempfile::tempdir().unwrap();
    let store = ArtifactStore::open(dir.path(), StoreKind::Sealed);
    let id = create(&store, "App", "x").id;
    let other = create(&store, "Other", "y").id;
    let mut sent = 0;
    let mut put = |copy: &str, revision: u64, value: &str| {
        sent += 1;
        let values = [("a".to_string(), value.to_string())].into();
        store
            .change_app_data(&id, |d| d.replace(copy, revision, sent, values))
            .unwrap()
            .is_some()
    };
    assert_eq!(store.app_data(&id).unwrap(), AppData::default());
    assert!(put("one", 0, "1"));
    assert!(put("one", 0, "2"));
    assert!(!put("two", 0, "old"));
    assert_eq!(store.app_data(&id).unwrap().values["a"], "2");
    // An earlier save of the same copy that arrives late changes nothing.
    let late = [("a".to_string(), "late".to_string())].into();
    let kept = store.change_app_data(&id, |d| d.replace("one", 0, 1, late));
    assert_eq!(kept.unwrap().unwrap().values["a"], "2");
    assert!(store.app_data_bytes(&other) > 0);
    assert_eq!(store.app_data_bytes(&id), 0);
    store.delete(&id).unwrap();
    assert!(store.app_data(&id).is_err());
    assert_eq!(store.app_data_bytes(&other), 0);
}
