//! One failing case per rule, and the examples passing every rule.

use super::*;
use crate::envelope::{Asset, Capabilities, Export};
use crate::examples;
use crate::values::{Capability, ContentPath, MediaType, Timestamp};

/// The field and problem of the first broken rule.
fn failure(envelope: &Envelope) -> (String, Problem) {
    match envelope.validate() {
        Err(EnvelopeError::Invalid { field, problem }) => (field, problem),
        other => panic!("expected a broken rule, got {other:?}"),
    }
}

#[test]
fn both_examples_pass() {
    examples::document().validate().expect("document");
    examples::hub_source().validate().expect("source");
}

#[test]
fn head_must_name_a_version() {
    let mut e = examples::document();
    e.head = Uuid7::new();
    assert_eq!(failure(&e), ("head".into(), Problem::UnknownVersion));
}

#[test]
fn version_ids_are_unique() {
    let mut e = examples::document();
    let mut copy = e.versions[1].clone();
    copy.parents = vec![e.versions[1].id];
    e.versions.push(copy);
    assert_eq!(
        failure(&e),
        ("versions[2].id".into(), Problem::DuplicateVersionId)
    );
}

#[test]
fn parents_come_earlier_in_the_list() {
    let mut e = examples::document();
    e.versions.swap(0, 1);
    assert_eq!(
        failure(&e),
        ("versions[0].parents[0]".into(), Problem::ParentNotEarlier)
    );
}

#[test]
fn an_export_names_a_version() {
    let mut e = examples::document();
    if let Some(exports) = e.exports.as_mut() {
        exports[0].from_version = Uuid7::new();
    }
    assert_eq!(
        failure(&e),
        ("exports[0].fromVersion".into(), Problem::UnknownVersion)
    );
}

#[test]
fn a_capability_grant_names_a_version() {
    let mut e = examples::document();
    e.artifact_type = ArtifactType::App;
    e.capabilities = Some(Capabilities {
        requested: vec![Capability::Storage],
        granted: vec![Capability::Storage],
        granted_for_version: Some(Uuid7::new()),
    });
    assert_eq!(
        failure(&e),
        (
            "capabilities.grantedForVersion".into(),
            Problem::UnknownVersion
        )
    );
    let head = e.head;
    if let Some(c) = e.capabilities.as_mut() {
        c.granted_for_version = Some(head);
    }
    e.validate().expect("a grant for the head is fine");
}

#[test]
fn paths_may_not_differ_only_in_case() {
    let mut e = examples::document();
    e.assets.get_or_insert_with(Vec::new).push(Asset {
        path: ContentPath::try_from("source/Document.md").expect("path"),
        media_type: MediaType::try_from("text/markdown").expect("media type"),
    });
    assert_eq!(
        failure(&e),
        (
            "assets[1].path".into(),
            Problem::CaseCollision {
                other: "source/document.md".into()
            }
        )
    );
}

#[test]
fn modified_is_not_before_created() {
    let mut e = examples::document();
    e.modified_at = Timestamp::try_from("2026-12-16T10:02:10Z".to_string()).expect("time");
    assert_eq!(failure(&e), ("modifiedAt".into(), Problem::BeforeCreated));
}

#[test]
fn project_visibility_needs_a_project() {
    let mut e = examples::document();
    e.project_id = None;
    assert_eq!(
        failure(&e),
        ("projectId".into(), Problem::RequiredForProject)
    );
}

#[test]
fn only_apps_have_capabilities() {
    let mut e = examples::document();
    e.capabilities = Some(Capabilities {
        requested: vec![],
        granted: vec![],
        granted_for_version: None,
    });
    assert_eq!(failure(&e), ("capabilities".into(), Problem::OnlyForApps));
}

#[test]
fn limits_of_the_schema_hold() {
    let mut e = examples::document();
    e.title = String::new();
    assert_eq!(
        failure(&e),
        ("title".into(), Problem::Length { min: 1, max: 300 })
    );

    let mut e = examples::document();
    e.versions.clear();
    assert_eq!(failure(&e), ("versions".into(), Problem::TooFew { min: 1 }));

    let mut e = examples::document();
    let first = e.versions[0].id;
    e.versions[1].parents = vec![first, first];
    assert_eq!(
        failure(&e),
        ("versions[1].parents".into(), Problem::Repeated)
    );

    let mut e = examples::document();
    let second = e.versions[1].id;
    let mut third = e.versions[1].clone();
    third.id = Uuid7::new();
    third.parents = vec![first, second, Uuid7::new()];
    e.versions.push(third);
    assert_eq!(
        failure(&e),
        ("versions[2].parents".into(), Problem::TooMany { max: 2 })
    );

    let mut e = examples::document();
    let tag = e.tags.as_ref().map(|t| t[0].clone()).expect("tags");
    if let Some(t) = e.tags.as_mut() {
        t.push(tag);
    }
    assert_eq!(failure(&e), ("tags".into(), Problem::Repeated));
}

#[test]
fn errors_name_the_field() {
    let mut e = examples::document();
    if let Some(exports) = e.exports.as_mut() {
        exports.push(Export {
            from_version: Uuid7::new(),
            ..exports[0].clone()
        });
    }
    let message = e.validate().expect_err("broken").to_string();
    assert!(message.starts_with("exports[1].fromVersion:"), "{message}");
}

#[test]
fn null_is_not_a_way_to_omit_a_field() {
    let mut value: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../../docs/schemas/examples/hub-source.artifact.json"
    ))
    .expect("json");
    value["description"] = serde_json::Value::Null;
    assert!(matches!(
        Envelope::from_value(value),
        Err(EnvelopeError::Malformed(_))
    ));
}

#[test]
fn types_outside_the_vocabulary_are_refused() {
    let mut value: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../../docs/schemas/examples/hub-source.artifact.json"
    ))
    .expect("json");
    for bad in ["spreadsheet", "mindmap"] {
        value["type"] = bad.into();
        let err = Envelope::from_value(value.clone()).expect_err("refused");
        assert!(err.to_string().contains(bad), "{err}");
    }
    value["type"] = "whiteboard".into();
    assert!(Envelope::from_value(value).is_ok());
}
