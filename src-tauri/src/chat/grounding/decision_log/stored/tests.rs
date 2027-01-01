//! The log in the artifact store: created with the project as its origin, a version per change
//! by the person or by Cortex, kept in the sealed layout and out of the gallery, deleted with
//! its project.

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

#[test]
fn each_change_is_a_version_of_the_project_s_log() {
    let dir = tempfile::tempdir().unwrap();
    let store = ArtifactStore::local(dir.path());
    let trip = project("trip");
    assert!(load(&store, "trip").unwrap().decisions.is_empty());
    let now = chrono::Utc::now();
    let (id, _) = update(&store, &trip, Author::Person, "Added", |log| {
        log.add("Ficamos em Alfama", None, now)
    })
    .unwrap();
    let cortex = Author::Cortex {
        model: Some("anthropic/claude-haiku-5-5".into()),
    };
    update(&store, &trip, cortex, "Proposed", |log| {
        Ok(log.propose("Vamos de comboio", None, None, now))
    })
    .unwrap();
    let envelope = find(&store, "trip").unwrap().expect("a log");
    assert_eq!(envelope.artifact_type, ArtifactType::Decision);
    assert!(is_log_of(&envelope, "trip") && !is_log_of(&envelope, "work"));
    assert_eq!(envelope.versions.len(), 2);
    assert_eq!(envelope.versions[1].message.as_deref(), Some("Proposed"));
    assert_eq!(envelope.versions[1].author.id.as_str(), CORTEX);
    let log = load(&store, "trip").unwrap();
    assert_eq!(log.decisions.len(), 2);
    assert_eq!(log.get(&id).unwrap().text, "Ficamos em Alfama");
    // An internal type in the sealed layout: the gallery leaves it out and no folder or file
    // name shows the project.
    assert_ne!(
        envelope.artifact_type.group(),
        cortex_artifacts::TypeGroup::User
    );
    let names: Vec<String> = walkdir::WalkDir::new(store.root())
        .into_iter()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().to_lowercase())
        .collect();
    assert!(!names.iter().any(|n| n.contains("lisboa")), "{names:?}");
    // A refused change saves nothing.
    assert!(update(&store, &trip, Author::Person, "Withdrawn", |log| log
        .withdraw("nope", now))
    .is_err());
    assert_eq!(find(&store, "trip").unwrap().unwrap().versions.len(), 2);
}

#[test]
fn deleting_removes_the_log() {
    let dir = tempfile::tempdir().unwrap();
    let store = ArtifactStore::local(dir.path());
    let now = chrono::Utc::now();
    for p in ["trip", "work"] {
        update(&store, &project(p), Author::Person, "Added", |log| {
            log.add("Something", None, now)
        })
        .unwrap();
    }
    delete(&store, "trip").unwrap();
    assert!(find(&store, "trip").unwrap().is_none());
    assert!(find(&store, "work").unwrap().is_some());
}
