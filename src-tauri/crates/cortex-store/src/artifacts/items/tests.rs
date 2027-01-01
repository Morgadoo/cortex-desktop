use super::*;
use cortex_artifacts::StoreKind;

fn agent(id: &str) -> Item {
    Item {
        name: format!("agents/{id}"),
        artifact_type: ArtifactType::Agent,
        subtype: None,
    }
}

fn values(store: &ArtifactStore, envelope: &Envelope) -> Vec<String> {
    envelope
        .versions
        .iter()
        .map(|v| String::from_utf8(store.item_value(envelope, v).unwrap().unwrap()).unwrap())
        .collect()
}

#[test]
fn an_item_is_created_once_and_found_by_name() {
    let dir = tempfile::tempdir().unwrap();
    let store = ArtifactStore::open(dir.path(), StoreKind::Sealed);
    assert!(store.item("agents/a").unwrap().is_none());
    let first = store
        .keep_item(&agent("a"), &[b"1".to_vec(), b"2".to_vec()])
        .unwrap();
    let again = store
        .keep_item(&agent("a"), &[b"2".to_vec(), b"3".to_vec()])
        .unwrap();
    assert_eq!(first.id, again.id, "one artifact per item");
    assert_eq!(
        values(&store, &again),
        ["1", "2", "3"],
        "an unchanged value adds nothing"
    );
    assert_eq!(store.item("agents/a").unwrap().unwrap().head, again.head);
    assert_eq!(again.source.path.as_str(), "source/items/agents/a.json");
    let index: serde_json::Value =
        serde_json::from_str(&crate::at_rest::read_to_string(dir.path().join(INDEX)).unwrap())
            .unwrap();
    assert_eq!(index["formatVersion"], ITEMS_FORMAT_VERSION);
    assert_eq!(index["items"]["agents/a"], again.id.to_string());
    assert!(
        store.keep_item(&agent("b"), &[]).is_err(),
        "a first save needs a value"
    );
}

#[test]
fn a_lost_index_is_rebuilt_from_the_manifests() {
    let dir = tempfile::tempdir().unwrap();
    let store = ArtifactStore::open(dir.path(), StoreKind::Sealed);
    let a = store.keep_item(&agent("a"), &[b"1".to_vec()]).unwrap();
    store.keep_item(&agent("b"), &[b"x".to_vec()]).unwrap();
    std::fs::remove_file(dir.path().join(INDEX)).unwrap();
    assert_eq!(store.item("agents/a").unwrap().unwrap().id, a.id);
    let saved = store.keep_item(&agent("a"), &[b"2".to_vec()]).unwrap();
    assert_eq!(saved.id, a.id, "no second artifact");
    assert_eq!(values(&store, &saved), ["1", "2"]);
    assert!(dir.path().join(INDEX).is_file(), "written again");
    // Unreadable is rebuilt the same way.
    std::fs::write(dir.path().join(INDEX), "not json").unwrap();
    assert_eq!(store.item("agents/b").unwrap().unwrap().versions.len(), 1);
    assert_eq!(store.list().len(), 2);
}

#[test]
fn an_index_of_a_newer_format_is_not_overwritten() {
    let dir = tempfile::tempdir().unwrap();
    let store = ArtifactStore::open(dir.path(), StoreKind::Sealed);
    let newer = r#"{"formatVersion": 2, "items": {}}"#;
    std::fs::write(dir.path().join(INDEX), newer).unwrap();
    assert!(store.keep_item(&agent("a"), &[b"1".to_vec()]).is_err());
    assert!(store.item("agents/a").is_err());
    assert_eq!(
        std::fs::read_to_string(dir.path().join(INDEX)).unwrap(),
        newer
    );
}

#[test]
fn a_channel_is_on_one_version_at_a_time() {
    let dir = tempfile::tempdir().unwrap();
    let store = ArtifactStore::open(dir.path(), StoreKind::Sealed);
    let item = agent("w");
    store
        .keep_item(&item, &[b"1".to_vec(), b"2".to_vec()])
        .unwrap();
    let production = Slug::try_from("production").unwrap();
    let (envelope, first) = store.mark_item(&item, b"1", &production).unwrap();
    assert_eq!(envelope.versions[0].id, first);
    assert_eq!(envelope.versions.len(), 2, "marking adds no version");
    let (envelope, second) = store.mark_item(&item, b"2", &production).unwrap();
    assert_eq!(envelope.head, second);
    let marked: Vec<_> = envelope
        .versions
        .iter()
        .filter(|v| v.channel.is_some())
        .collect();
    assert_eq!(marked.len(), 1);
    assert_eq!(marked[0].id, second);
    // A value no version holds becomes the head, marked.
    let (envelope, third) = store.mark_item(&item, b"3", &production).unwrap();
    assert_eq!((envelope.head, envelope.versions.len()), (third, 3));
    let cleared = store.set_channel(&envelope.id, &production, None).unwrap();
    assert!(cleared.versions.iter().all(|v| v.channel.is_none()));
}

#[test]
fn a_subtype_is_set_on_creation() {
    let dir = tempfile::tempdir().unwrap();
    let store = ArtifactStore::open(dir.path(), StoreKind::Sealed);
    let item = Item {
        name: "tasks/t".into(),
        artifact_type: ArtifactType::Workflow,
        subtype: Some(Slug::try_from("scheduled-task").unwrap()),
    };
    let envelope = store.keep_item(&item, &[b"{}".to_vec()]).unwrap();
    assert_eq!(envelope.subtype.unwrap().as_str(), "scheduled-task");
}

#[test]
fn an_index_is_completed_from_the_manifests_and_keeps_its_names() {
    let dir = tempfile::tempdir().unwrap();
    let store = ArtifactStore::open(dir.path(), StoreKind::Sealed);
    store.complete_index().unwrap();
    assert!(!dir.path().join(INDEX).exists(), "nothing to say");
    let older = store.keep_item(&agent("a"), &[b"1".to_vec()]).unwrap();
    let b = store.keep_item(&agent("b"), &[b"x".to_vec()]).unwrap();
    std::fs::write(
        dir.path().join(INDEX),
        r#"{"formatVersion": 1, "items": {}}"#,
    )
    .unwrap();
    let newer = store.keep_item(&agent("a"), &[b"2".to_vec()]).unwrap();
    assert_ne!(newer.id, older.id);
    store.complete_index().unwrap();
    assert_eq!(store.item("agents/a").unwrap().unwrap().id, newer.id);
    assert_eq!(store.item("agents/b").unwrap().unwrap().id, b.id);
}

#[test]
fn two_indexes_are_joined_and_the_shared_names_stay() {
    let [one, two, three] = [Uuid7::new(), Uuid7::new(), Uuid7::new()];
    let index = |items: &[(&str, &Uuid7)]| {
        let items = items.iter().map(|(name, id)| (name.to_string(), **id));
        serde_json::to_vec(&Index {
            format_version: ITEMS_FORMAT_VERSION,
            items: items.collect(),
        })
        .unwrap()
    };
    let shared = index(&[("memories/all", &one), ("agents/a", &two)]);
    let ours = index(&[("memories/all", &three), ("agents/b", &three)]);
    let all: Index = serde_json::from_slice(&joined_index(&shared, &ours).unwrap()).unwrap();
    let expected = [
        ("agents/a".to_string(), two),
        ("agents/b".to_string(), three),
        ("memories/all".to_string(), one),
    ];
    assert_eq!(all.items, expected.into());
    let newer = br#"{"formatVersion": 2, "items": {}}"#;
    assert!(joined_index(&shared, newer).is_none() && joined_index(newer, &ours).is_none());
}
