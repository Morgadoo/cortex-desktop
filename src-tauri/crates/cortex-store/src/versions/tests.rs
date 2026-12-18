use super::*;
use serde_json::json;

#[test]
fn one_version_can_be_production() {
    let dir = tempfile::tempdir().unwrap();
    assert!(production(dir.path(), "workflows", "w1").is_none());
    keep(
        dir.path(),
        "workflows",
        "w1",
        &json!({"steps": ["a"]}),
        &json!({"steps": ["b"]}),
    )
    .unwrap();
    set_production(dir.path(), "workflows", "w1", Some(json!({"steps": ["a"]}))).unwrap();
    assert_eq!(
        production(dir.path(), "workflows", "w1").unwrap().value,
        json!({"steps": ["a"]}),
        "an earlier version can be the one that runs"
    );
    for i in 0..40 {
        keep(dir.path(), "workflows", "w1", &json!(i), &json!(i + 1)).unwrap();
    }
    assert_eq!(
        list(dir.path(), "workflows", "w1").unwrap().len(),
        42,
        "no cap (a, b, 0 to 40, less the head); the marker is not a version"
    );
    assert_eq!(
        production(dir.path(), "workflows", "w1").unwrap().value,
        json!({"steps": ["a"]}),
        "new versions keep the mark where it was"
    );
    // Marking the head moves the mark: one version has it at a time.
    set_production(dir.path(), "workflows", "w1", Some(json!(40))).unwrap();
    assert_eq!(
        production(dir.path(), "workflows", "w1").unwrap().value,
        json!(40)
    );
    let store = ArtifactStore::local(dir.path());
    let envelope = store.item("workflows/w1").unwrap().unwrap();
    assert_eq!(
        envelope
            .versions
            .iter()
            .filter(|v| v.channel.is_some())
            .count(),
        1
    );
    set_production(dir.path(), "workflows", "w1", None).unwrap();
    set_production(dir.path(), "workflows", "w1", None).unwrap();
    assert!(production(dir.path(), "workflows", "w1").is_none());
    assert!(set_production(dir.path(), "workflows", "../x", Some(json!(1))).is_err());
}

#[test]
fn a_value_never_saved_is_kept_when_marked() {
    let dir = tempfile::tempdir().unwrap();
    let marked = set_production(
        dir.path(),
        "workflows",
        "new",
        Some(json!({"steps": ["a"]})),
    )
    .unwrap()
    .unwrap();
    assert_eq!(marked.value, json!({"steps": ["a"]}));
    assert_eq!(production(dir.path(), "workflows", "new").unwrap(), marked);
    assert!(
        list(dir.path(), "workflows", "new").unwrap().is_empty(),
        "it is the head, not an earlier version"
    );
}

#[test]
fn changed_items_keep_what_they_replace() {
    let dir = tempfile::tempdir().unwrap();
    let v1 = json!({ "name": "Researcher", "instructions": "Cite sources." });
    let v2 = json!({ "name": "Researcher", "instructions": "Cite sources. Be brief." });
    keep(dir.path(), "agents", "a1", &v1, &v1).unwrap();
    assert!(
        list(dir.path(), "agents", "a1").unwrap().is_empty(),
        "an unchanged save keeps nothing"
    );
    keep(dir.path(), "agents", "a1", &v1, &v2).unwrap();
    keep(dir.path(), "agents", "a1", &v2, &v1).unwrap();
    let versions = list(dir.path(), "agents", "a1").unwrap();
    assert_eq!(
        versions.iter().map(|v| v.value.clone()).collect::<Vec<_>>(),
        [v2, v1],
        "newest first"
    );
    assert!(versions[0].at >= versions[1].at);
    assert!(keep(dir.path(), "secrets", "a1", &json!(1), &json!(2)).is_err());
    assert!(list(dir.path(), "agents", "../x").is_err());
    for i in 0..40 {
        keep(dir.path(), "tools", "t", &json!(i), &json!(i + 1)).unwrap();
    }
    let tools = list(dir.path(), "tools", "t").unwrap();
    assert_eq!(tools.len(), 40, "every version is kept (decision C3)");
    assert_eq!(
        tools.last().unwrap().value,
        json!(0),
        "the first is still readable"
    );
    assert!(
        !crate::store::chat_dir(dir.path()).join("versions").exists(),
        "the old folder is not written"
    );
}

#[test]
fn a_change_made_outside_is_kept_too() {
    let dir = tempfile::tempdir().unwrap();
    keep(
        dir.path(),
        "memories",
        "all",
        &json!(["a"]),
        &json!(["a", "b"]),
    )
    .unwrap();
    // The file was changed outside Cortex to ["x"]; saving over it keeps that state as well.
    keep(
        dir.path(),
        "memories",
        "all",
        &json!(["x"]),
        &json!(["x", "y"]),
    )
    .unwrap();
    let values: Vec<Value> = list(dir.path(), "memories", "all")
        .unwrap()
        .into_iter()
        .map(|v| v.value)
        .collect();
    assert_eq!(values, [json!(["x"]), json!(["a", "b"]), json!(["a"])]);
}

#[test]
fn every_kind_is_an_internal_artifact_of_its_type() {
    let dir = tempfile::tempdir().unwrap();
    for (kind, artifact_type, subtype) in TYPES {
        keep(dir.path(), kind, "one", &json!("before"), &json!("after")).unwrap();
        let envelope = ArtifactStore::local(dir.path())
            .item(&format!("{kind}/one"))
            .unwrap()
            .unwrap();
        assert_eq!(envelope.artifact_type, *artifact_type, "{kind}");
        assert_eq!(
            envelope.subtype.as_ref().map(|s| s.as_str()),
            *subtype,
            "{kind}"
        );
        assert_eq!(
            envelope.artifact_type.group(),
            cortex_artifacts::TypeGroup::Internal,
            "{kind}: the gallery does not list it"
        );
        let earlier = list(dir.path(), kind, "one").unwrap();
        assert_eq!(earlier.len(), 1, "{kind}");
        assert_eq!(earlier[0].value, json!("before"), "{kind}");
    }
    assert_eq!(ArtifactStore::local(dir.path()).list().len(), TYPES.len());
}

#[test]
fn diff_compares_with_the_next_version_or_now() {
    let dir = tempfile::tempdir().unwrap();
    keep(
        dir.path(),
        "instructions",
        "user",
        &json!({"tone": "a"}),
        &json!({"tone": "b"}),
    )
    .unwrap();
    keep(
        dir.path(),
        "instructions",
        "user",
        &json!({"tone": "b"}),
        &json!({"tone": "c"}),
    )
    .unwrap();
    let all = list(dir.path(), "instructions", "user").unwrap();
    let older = diff(dir.path(), "instructions", "user", &all[1].id, || None).unwrap();
    assert!(
        older.contains("\"tone\": \"a\"") && older.contains("\"tone\": \"b\""),
        "{older}"
    );
    let newest = diff(dir.path(), "instructions", "user", &all[0].id, || {
        Some(json!({"tone": "c"}))
    })
    .unwrap();
    assert!(newest.contains("\"tone\": \"c\""), "{newest}");
    assert!(diff(dir.path(), "instructions", "user", "nope", || None).is_err());
}
