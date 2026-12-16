//! Saving, restoring, conflicts and merges, derivations and exports, as the spec's scenarios
//! describe them.

use super::*;
use crate::artifact_type::ArtifactType;
use crate::envelope::{AiGenerated, NewArtifact, Source};
use crate::examples;
use crate::values::{AuthorId, ModelId, OwnerId, UserId};

fn hash(text: &str) -> ContentHash {
    ContentHash::of(text.as_bytes())
}

fn edit(text: &str) -> Change {
    Change {
        content_hash: hash(text),
        author: Actor::local_user(),
        message: None,
    }
}

fn new_document(text: &str) -> Envelope {
    Envelope::new(NewArtifact {
        artifact_type: ArtifactType::Document,
        title: "Notas".into(),
        source: Source {
            path: "source/document.md".try_into().expect("path"),
            format: "markdown".try_into().expect("slug"),
            media_type: "text/markdown".try_into().expect("media type"),
            encoding: None,
        },
        content_hash: hash(text),
        created_by: Actor::local_user(),
        ai_generated: AiGenerated::None,
        owner: OwnerId::local_user(),
    })
}

#[test]
fn saving_unchanged_content_adds_no_version() {
    let mut e = new_document("one");
    let head = e.head;
    assert_eq!(e.add_version(edit("one")), Saved::Unchanged);
    assert_eq!(e.versions.len(), 1);
    assert_eq!(e.head, head);
}

#[test]
fn saving_new_content_appends_after_the_head() {
    let mut e = new_document("one");
    let first = e.head;
    let Saved::Added(second) = e.add_version(edit("two")) else {
        panic!("a version was expected");
    };
    assert_eq!(e.head, second);
    assert_eq!(e.versions.len(), 2);
    assert_eq!(e.versions[1].parents, vec![first]);
    e.validate().expect("valid");
}

#[test]
fn restoring_adds_a_version_equal_to_the_old_one() {
    let mut e = new_document("one");
    let first = e.head;
    let Saved::Added(second) = e.add_version(edit("two")) else {
        panic!("a version was expected");
    };
    let restored = e
        .restore(&first, Actor::local_user(), Some("Repor".into()))
        .expect("restore");
    assert!(matches!(restored, Saved::Added(_)));
    assert_eq!(e.versions.len(), 3);
    assert_eq!(e.versions[2].content_hash, e.versions[0].content_hash);
    assert_eq!(e.versions[2].parents, vec![second]);
    assert!(e.restore(&Uuid7::new(), Actor::local_user(), None).is_err());
    e.validate().expect("valid");
}

#[test]
fn two_children_of_one_parent_are_two_heads_until_merged() {
    let mut e = new_document("one");
    let base = e.head;
    let Saved::Added(here) = e.add_version(edit("edited here")) else {
        panic!("a version was expected");
    };
    let there = Version {
        id: Uuid7::new(),
        created: Timestamp::now(),
        content_hash: hash("edited on the laptop"),
        parents: vec![base],
        author: Actor::local_user(),
        message: None,
        channel: None,
    };
    let there_id = there.id;
    e.receive_version(there).expect("received");
    assert_eq!(e.versions.len(), 3, "both versions are kept");
    assert_eq!(e.heads(), vec![&here, &there_id]);
    assert_eq!(e.head, here, "head stays the version the person chose");

    let merged = e.merge(&there_id, edit("both edits")).expect("merge");
    assert_eq!(e.heads(), vec![&merged]);
    assert_eq!(e.versions[3].parents, vec![here, there_id]);
    e.validate().expect("valid");
}

#[test]
fn a_received_version_must_fit_the_history() {
    let mut e = new_document("one");
    let orphan = Version {
        id: Uuid7::new(),
        created: Timestamp::now(),
        content_hash: hash("x"),
        parents: vec![Uuid7::new()],
        author: Actor::local_user(),
        message: None,
        channel: None,
    };
    assert!(e.receive_version(orphan).is_err());
    let again = e.versions[0].clone();
    assert!(e.receive_version(again).is_err());
    assert!(e.merge(&Uuid7::new(), edit("x")).is_err());
}

#[test]
fn a_transformation_records_its_origin_version() {
    let mut doc = new_document("v1");
    for n in 2..=7 {
        doc.add_version(edit(&format!("v{n}")));
    }
    let seventh = doc.versions[6].clone();
    let derivation = doc
        .derivation(None, Relation::Summarized, Some("model:sonnet-5.5".into()))
        .expect("derivation");
    assert_eq!(derivation.artifact_id, doc.id);
    assert_eq!(derivation.version_id, seventh.id);
    assert_eq!(derivation.content_hash, seventh.content_hash);
    assert_eq!(derivation.relation, Relation::Summarized);

    let mut slides = new_document("slides");
    slides.artifact_type = ArtifactType::Slides;
    slides.provenance.derived_from = Some(vec![derivation]);
    let json: serde_json::Value = serde_json::from_str(&slides.to_json()).expect("json");
    assert_eq!(
        json["provenance"]["derivedFrom"][0]["relation"],
        "summarized"
    );
    assert_eq!(
        json["provenance"]["derivedFrom"][0]["versionId"],
        seventh.id.to_string()
    );

    let first = doc.versions[0].id;
    let older = doc
        .derivation(Some(&first), Relation::Excerpted, None)
        .expect("older");
    assert_eq!(older.version_id, first);
    assert!(doc
        .derivation(Some(&Uuid7::new()), Relation::Copied, None)
        .is_err());
}

#[test]
fn an_agents_work_records_the_model_and_the_person() {
    let actor = Actor {
        id: AuthorId::try_from("agent:conformidade").expect("agent"),
        model: Some(ModelId::try_from("model:sonnet-5.5").expect("model")),
        on_behalf_of: Some(UserId::try_from("user:local").expect("user")),
    };
    let mut e = new_document("x");
    e.provenance.created_by = actor;
    let json: serde_json::Value = serde_json::from_str(&e.to_json()).expect("json");
    assert_eq!(
        json["provenance"]["createdBy"],
        serde_json::json!({"id": "agent:conformidade", "model": "model:sonnet-5.5", "onBehalfOf": "user:local"})
    );
}

#[test]
fn a_new_version_makes_an_export_out_of_date() {
    let mut e = examples::document();
    let export = e.exports.as_ref().map(|x| x[0].clone()).expect("export");
    assert!(!e.is_out_of_date(&export));
    let from = export.from_version;
    e.add_version(edit("version 3"));
    let export = e.exports.as_ref().map(|x| x[0].clone()).expect("export");
    assert_eq!(
        export.from_version, from,
        "the export still names version 2"
    );
    assert!(e.is_out_of_date(&export));
}
