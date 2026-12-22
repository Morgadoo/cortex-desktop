//! A routine publishes each binding together with the version, even across a restart.

use super::*;
use cortex_artifacts::Invocation;

fn invocation(id: &str) -> Invocation {
    serde_json::from_value(serde_json::json!({
        "agentRun": {"agentId":"agent", "agentName":"Writer", "taskId":"daily", "runId":id,
            "trigger":"manual", "startedAt":"2026-12-16T10:00:00Z", "endedAt":"2026-12-16T10:02:11Z"},
        "chatId":"chat-1", "model":"local/test", "effort":"think", "place":"machine"
    })).unwrap()
}

fn put(
    store: &ArtifactStore,
    target: Option<&Uuid7>,
    run: &Invocation,
    text: &str,
    classification: Classification,
) -> Result<Envelope, StoreError> {
    store.put_run_output(
        target,
        Create {
            artifact_type: ArtifactType::Document,
            title: "Daily".into(),
            source: markdown_source(),
            files: doc(text),
            author: Actor::local_user(),
            ai_generated: AiGenerated::Generated,
            origin: None,
            classification,
        },
        run,
        true,
        "Routine".into(),
    )
}

#[test]
fn unchanged_rerun_binds_without_another_blob_and_a_retry_never_moves_the_head() {
    use Classification::*;
    let dir = tempfile::tempdir().unwrap();
    let store = ArtifactStore::local(dir.path());
    let first = put(&store, None, &invocation("one"), "first", Internal).unwrap();
    assert_eq!(first.subtype.as_ref().unwrap().as_str(), REPORT);
    let blobs = blob_files(&store);
    let id = Some(&first.id);
    let same = put(&store, id, &invocation("two"), "first", Confidential).unwrap();
    assert_eq!(same.classification, Confidential);
    assert_eq!(same.versions, first.versions);
    assert_eq!(blob_files(&store), blobs);
    let next = put(&store, id, &invocation("three"), "next", Public).unwrap();
    assert_eq!(next.classification, Confidential);
    assert_eq!(next.provenance.origin, first.provenance.origin);
    let refs = next.provenance.run_outputs.as_ref().unwrap();
    assert_eq!(
        refs.iter().map(|r| r.version_id).collect::<Vec<_>>(),
        [first.head, first.head, next.head]
    );
    let (edited, _) = save(&store, &first.id, "edit");
    assert_eq!(edited.provenance, next.provenance);
    let retry = put(&store, id, &invocation("one"), "first", Internal).unwrap();
    assert_eq!(retry, edited);
    assert!(put(&store, id, &invocation("one"), "edit", Internal).is_err());
    let mut conflicting = invocation("three");
    conflicting.model = "other".into();
    assert!(put(&store, id, &conflicting, "next", Restricted).is_err());
    let mut other = invocation("four");
    other.agent_run.task_id = Some("other".try_into().unwrap());
    assert!(put(&store, id, &other, "wrong task", Public).is_err());
    let mut reopened = ArtifactStore::local(dir.path()).load(&first.id).unwrap();
    assert_eq!(reopened, edited);
    reopened
        .restore(&first.head, Actor::local_user(), None)
        .unwrap();
    assert_eq!(reopened.provenance, next.provenance);
    reopened.validate().unwrap();
}

#[test]
fn concurrent_reruns_keep_both_bindings_and_the_stricter_class() {
    let dir = tempfile::tempdir().unwrap();
    let store = ArtifactStore::local(dir.path());
    let id = put(
        &store,
        None,
        &invocation("one"),
        "one",
        Classification::Internal,
    )
    .unwrap()
    .id;
    let barrier = std::sync::Barrier::new(2);
    std::thread::scope(|s| {
        for (text, class) in [
            ("two", Classification::Restricted),
            ("three", Classification::Public),
        ] {
            let (store, barrier) = (&store, &barrier);
            s.spawn(move || {
                barrier.wait();
                put(store, Some(&id), &invocation(text), text, class).unwrap();
            });
        }
    });
    let e = store.load(&id).unwrap();
    assert_eq!(e.classification, Classification::Restricted);
    let outputs = e.provenance.run_outputs.as_ref().unwrap();
    assert_eq!(outputs.len(), 3);
    for output in outputs {
        assert_eq!(
            text_of(&store, e.version(&output.version_id).unwrap()),
            output.invocation.agent_run.run_id.as_str()
        );
    }
}

#[test]
fn failed_view_write_leaves_the_previous_manifest_intact() {
    let dir = tempfile::tempdir().unwrap();
    let store = ArtifactStore::local(dir.path());
    let first = put(
        &store,
        None,
        &invocation("one"),
        "one",
        Classification::Internal,
    )
    .unwrap();
    let source = store.folder(&first.id).unwrap().join("source/document.md");
    std::fs::remove_file(&source).unwrap();
    std::fs::create_dir(&source).unwrap();
    assert!(put(
        &store,
        Some(&first.id),
        &invocation("two"),
        "two",
        Classification::Confidential
    )
    .is_err());
    let reopened = ArtifactStore::local(dir.path());
    assert_eq!(reopened.load(&first.id).unwrap(), first);
    assert_eq!(text_of(&reopened, first.head_version().unwrap()), "one");
}
