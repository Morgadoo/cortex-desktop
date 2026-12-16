//! The defaults of a new envelope.

use super::*;

fn new_document() -> Envelope {
    Envelope::new(NewArtifact {
        artifact_type: ArtifactType::Document,
        title: "Notas".into(),
        source: Source {
            path: "source/document.md".try_into().expect("path"),
            format: "markdown".try_into().expect("slug"),
            media_type: "text/markdown".try_into().expect("media type"),
            encoding: None,
        },
        content_hash: ContentHash::of(b"one"),
        created_by: Actor::local_user(),
        ai_generated: AiGenerated::None,
        owner: OwnerId::local_user(),
    })
}

#[test]
fn a_new_artifact_is_private_and_internal() {
    let e = new_document();
    let json: serde_json::Value = serde_json::from_str(&e.to_json()).expect("json");
    assert_eq!(json["visibility"], "private");
    assert_eq!(json["classification"], "internal");
    assert_eq!(json["schemaVersion"], 1);
    assert_eq!(json["$schema"], "urn:cortex:schema:artifact-envelope:1");
    assert_eq!(e.created_at, e.modified_at);
    assert_eq!(e.visibility, Visibility::Private);
    assert_eq!(e.versions.len(), 1);
    assert_eq!(e.head, e.versions[0].id);
    assert!(e.versions[0].parents.is_empty());
    assert_ne!(
        e.id, e.head,
        "the artifact and its first version have their own ids"
    );
    // A new envelope is itself valid, and reads back as written.
    e.validate().expect("valid");
    assert_eq!(Envelope::from_json(&e.to_json()).expect("reads"), e);
}
