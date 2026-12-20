//! The notebook in the artifact store: created with the project as its origin, a history by
//! Cortex and by the person, restore, deletion, and kept out of the Artefactos gallery.

use super::super::{merge, Proposal, Record};
use super::*;
use crate::chat::store::ShareMode;

fn project(id: &str) -> Project {
    Project {
        id: id.into(),
        name: "Viagem a Lisboa".into(),
        instructions: String::new(),
        tone: String::new(),
        icon: String::new(),
        library_id: None,
        repo_ids: vec![],
        agent_ids: vec![],
        share_mode: ShareMode::Cards,
        sources: Vec::new(),
    }
}

fn cortex() -> Author {
    Author::Cortex {
        model: Some("anthropic/claude-haiku-5-5".into()),
    }
}

/// Cortex's first notebook for `trip`.
fn first(store: &ArtifactStore, trip: &Project) -> (String, Record) {
    let (md, record) = merge(
        "",
        &Record::default(),
        &[Proposal {
            heading: "Stay".into(),
            body: "We stay in Alfama.".into(),
            ..Proposal::default()
        }],
        chrono::Utc::now(),
    )
    .unwrap();
    save(store, trip, &md, &record, cortex(), "Updated from 1 chat")
        .unwrap()
        .expect("created");
    (md, record)
}

#[test]
fn the_first_save_creates_the_project_s_notebook() {
    let dir = tempfile::tempdir().unwrap();
    let store = ArtifactStore::local(dir.path());
    let trip = project("trip");
    assert!(load(&store, "trip").unwrap().is_none());
    let (md, record) = first(&store, &trip);
    let envelope = find(&store, "trip").expect("a notebook");
    assert_eq!(envelope.artifact_type, ArtifactType::ProjectNotebook);
    assert_eq!(envelope.title, "Viagem a Lisboa");
    assert!(is_notebook_of(&envelope, "trip") && !is_notebook_of(&envelope, "other"));
    let version = &envelope.versions[0];
    assert_eq!(version.author.id.as_str(), CORTEX);
    assert_eq!(
        version.author.model.as_ref().map(|m| m.as_str()),
        Some("model:anthropic/claude-haiku-5-5")
    );
    let head = load(&store, "trip").unwrap().unwrap();
    assert_eq!((head.markdown, head.record), (md, record));
    // Another project has none. An internal type: the gallery, which lists the types a person
    // makes, leaves it out.
    assert!(find(&store, "other").is_none());
    assert_ne!(
        envelope.artifact_type.group(),
        cortex_artifacts::TypeGroup::User
    );
}

#[test]
fn the_history_has_cortex_and_the_person_and_restore_adds_a_version() {
    let dir = tempfile::tempdir().unwrap();
    let store = ArtifactStore::local(dir.path());
    let trip = project("trip");
    let (md, record) = first(&store, &trip);
    let edited = md.replace("Alfama", "Graça");
    save_by_person(&store, &trip, &edited)
        .unwrap()
        .expect("a version");
    // Saving the same text again adds nothing.
    assert!(save_by_person(&store, &trip, &edited).unwrap().is_none());
    let (merged, next) = merge(
        &edited,
        &record,
        &[Proposal {
            heading: "Budget".into(),
            body: "900 €".into(),
            ..Proposal::default()
        }],
        chrono::Utc::now(),
    )
    .unwrap();
    save(
        &store,
        &trip,
        &merged,
        &next,
        cortex(),
        "Updated from 1 chat",
    )
    .unwrap()
    .unwrap();
    let head = load(&store, "trip").unwrap().unwrap();
    let history = versions(&head.envelope);
    let by: Vec<bool> = history.iter().map(|v| v.by_cortex).collect();
    assert_eq!(by, [true, false, true]);
    assert_eq!(history[1].message.as_deref(), Some("Edited"));
    // The person's edit kept its record, so the edited section reads as theirs.
    assert_eq!(view(&head).yours, ["Stay"]);
    assert_eq!(version_text(&store, &head.envelope, 1).unwrap(), md);

    restore(&store, &trip, 1).unwrap().expect("a version");
    let head = load(&store, "trip").unwrap().unwrap();
    assert_eq!(head.envelope.versions.len(), 4);
    assert_eq!(head.markdown, md);
    // Version 1's record came back with it: the section is Cortex's again.
    assert!(view(&head).yours.is_empty());
    assert_eq!(
        versions(&head.envelope)[3].message.as_deref(),
        Some("Restored version 1")
    );
    assert!(version_text(&store, &head.envelope, 9).is_err());
}

#[test]
fn deleting_removes_the_notebook() {
    let dir = tempfile::tempdir().unwrap();
    let store = ArtifactStore::local(dir.path());
    first(&store, &project("trip"));
    first(&store, &project("work"));
    delete(&store, "trip").unwrap();
    assert!(find(&store, "trip").is_none());
    assert!(find(&store, "work").is_some());
}

#[test]
fn a_notebook_with_only_blank_lines_has_no_content() {
    assert!(!has_content("\n  \n"));
    assert!(has_content("A line."));
    assert!(has_content("## Stay"));
}
