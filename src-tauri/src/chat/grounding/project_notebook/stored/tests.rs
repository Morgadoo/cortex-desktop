//! The notebook in the artifact store: created with the project as its origin, a history by
//! Cortex and by the person, restore, deletion, and kept out of the Artefactos gallery.

use super::super::{merge, Proposal, Record};
use super::*;
use crate::chat::grounding::notes;
use crate::chat::store::ShareMode;
use std::fs;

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

#[test]
fn vault_pages_keep_history_and_follow_external_edits_without_overwriting_names() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("notes");
    let folder = root.join("Caderno");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("Stay.md"), "unrelated").unwrap();
    let store = ArtifactStore::local(dir.path());
    let trip = project("trip");
    let (original, _) = first(&store, &trip);
    let source =
        "Intro [room](#stay)\n\n## Stay\n\nHotel\n\n## A/B\n\n[Stay](Stay.md) ` [Stay](#stay)`\n";
    save_by_person(&store, &trip, source).unwrap();
    notes::attach(dir.path(), "trip", Some(root.canonicalize().unwrap())).unwrap();
    let read = || load(&store, "trip").unwrap().unwrap().markdown;
    assert!(read().contains("[[Caderno/Stay (2)|room]]"));
    assert!(read().contains("[[Caderno/Stay (2)|Stay]] ` [Stay](#stay)`"));
    assert!(folder.join("A_B.md").is_file());
    assert_eq!(
        fs::read_to_string(folder.join("Stay.md")).unwrap(),
        "unrelated"
    );
    let history = folder.join("History");
    assert_eq!(fs::read_dir(&history).unwrap().count(), 2);
    assert!(fs::read_dir(&history)
        .unwrap()
        .any(|entry| fs::read_to_string(entry.unwrap().path()).unwrap() == original));
    let page = folder.join("Stay (2).md");
    let stale = read();
    fs::write(&page, "Outside").unwrap();
    assert!(check_expected(&store, "trip", Some(&stale)).is_err());
    assert!(read().contains("Outside"));
    assert!(!folder.join("Stay (3).md").exists());
    save_by_person(&store, &trip, &read().replace("Outside", "Inside")).unwrap();
    assert_eq!(fs::read_to_string(&page).unwrap(), "Inside");
    restore(&store, &trip, 1).unwrap();
    assert_eq!(read(), original);
    notes::attach(dir.path(), "trip", None).unwrap();
    assert_eq!(read(), original);
    assert!(page.is_file());
    assert_eq!(
        version_text(&store, &find(&store, "trip").unwrap(), 2).unwrap(),
        source
    );
}

#[test]
fn vault_first_save_and_interrupted_publication_are_retryable() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("notes");
    fs::create_dir(&root).unwrap();
    fs::write(root.join("Caderno"), "occupied").unwrap();
    notes::attach(dir.path(), "trip", Some(root.canonicalize().unwrap())).unwrap();
    let store = ArtifactStore::local(dir.path());
    assert!(save_by_person(&store, &project("trip"), "## One\n\nText").is_err());
    assert_eq!(
        fs::read_to_string(root.join("Caderno")).unwrap(),
        "occupied"
    );
    fs::remove_file(root.join("Caderno")).unwrap();
    for _ in 0..2 {
        assert!(load(&store, "trip")
            .unwrap()
            .unwrap()
            .markdown
            .contains("Text"));
    }
    assert_eq!(
        fs::read_to_string(root.join("Caderno/One.md")).unwrap(),
        "Text"
    );
}

#[test]
fn detach_imports_only_managed_edits_once_and_keeps_originals() {
    let data = tempfile::tempdir().unwrap();
    let dir = data.path();
    let root = tempfile::tempdir().unwrap();
    let folder = root.path().join("Caderno");
    let store = ArtifactStore::local(dir);
    let original = "[Rooms](#stay)\n\n## Stay\n\nOld";
    save_by_person(&store, &project("trip"), original).unwrap();
    let attach = || {
        notes::attach(dir, "trip", Some(root.path().canonicalize().unwrap())).unwrap();
        load(&store, "trip").unwrap().unwrap()
    };
    assert!(attach().markdown.contains("[[Caderno/Stay|Rooms]]"));
    notes::attach(dir, "trip", None).unwrap();
    assert_eq!(load(&store, "trip").unwrap().unwrap().markdown, original);
    assert_eq!(attach().envelope.versions.len(), 1);
    fs::write(folder.join("Other.md"), "unrelated").unwrap();
    fs::write(folder.join("Caderno.md"), "New intro").unwrap();
    fs::write(folder.join("Stay.md"), "New room").unwrap();
    for _ in 0..2 {
        notes::attach(dir, "trip", None).unwrap();
        assert!(notes::grant(dir, "trip").is_none());
        let head = load(&store, "trip").unwrap().unwrap();
        assert_eq!(head.markdown, "New intro\n\n## Stay\n\nNew room\n");
        assert_eq!(head.envelope.versions.len(), 2);
        assert!(!versions(&head.envelope)[1].by_cortex);
        assert_eq!(version_text(&store, &head.envelope, 1).unwrap(), original);
    }
    assert_eq!(
        fs::read_to_string(folder.join("Stay.md")).unwrap(),
        "New room"
    );
    assert_eq!(fs::read_dir(folder.join("History")).unwrap().count(), 1);
    assert_eq!(attach().envelope.versions.len(), 2);
    notes::attach(dir, "trip", None).unwrap();
    assert_eq!(find(&store, "trip").unwrap().versions.len(), 2);
}

#[test]
fn detach_keeps_grant_on_read_failure_or_divergence_and_retries_after_save() {
    let data = tempfile::tempdir().unwrap();
    let dir = data.path();
    let root = tempfile::tempdir().unwrap();
    let root = root.path().canonicalize().unwrap();
    let store = ArtifactStore::local(dir);
    let (original, _) = first(&store, &project("trip"));
    notes::attach(dir, "trip", Some(root.clone())).unwrap();
    load(&store, "trip").unwrap();
    let page = root.join("Caderno/Stay.md");
    fs::remove_file(&page).unwrap();
    assert!(notes::attach(dir, "trip", None).is_err());
    assert!(notes::grant(dir, "trip").is_some());
    assert_eq!(find(&store, "trip").unwrap().versions.len(), 1);
    fs::write(&page, "Changed").unwrap();
    // Simulate interruption between the artifact commit and grant removal.
    import_edits(dir, "trip", &root).unwrap();
    fs::write(&page, "Concurrent").unwrap();
    assert!(notes::attach(dir, "trip", None).is_err());
    assert!(notes::grant(dir, "trip").is_some());
    assert_eq!(fs::read_to_string(&page).unwrap(), "Concurrent");
    fs::write(&page, "Changed").unwrap();
    notes::attach(dir, "trip", None).unwrap();
    let head = load(&store, "trip").unwrap().unwrap();
    assert_eq!(head.envelope.versions.len(), 2);
    assert_eq!(view(&head).yours, ["Stay"]);
    assert_eq!(version_text(&store, &head.envelope, 1).unwrap(), original);
}

/// What the person does to a page in their folder keeps where its text came from, while it is read
/// there and once the folder is taken away; the same when they do it in the app.
#[test]
fn a_page_changed_in_the_folder_keeps_its_chats() {
    const LINE: &str = "The salary of Rui goes up in March";
    let data = tempfile::tempdir().unwrap();
    let dir = data.path();
    let root = tempfile::tempdir().unwrap();
    let store = ArtifactStore::local(dir);
    let trip = project("trip");
    let of = |heading: &str, body: &str, chat: &str| Proposal {
        heading: heading.into(),
        body: body.into(),
        sources: vec![chat.into()],
        ..Proposal::default()
    };
    let all = [of("Pay", LINE, "secret"), of("Garden", "A pond", "open")];
    let (text, record) = merge("", &Record::default(), &all, chrono::Utc::now()).unwrap();
    save(&store, &trip, &text, &record, cortex(), "Updated").unwrap();
    let chats = |heading: &str| {
        let chats = load(&store, "trip").unwrap().unwrap().record.chats(heading);
        chats.into_iter().collect::<Vec<_>>().join(" ")
    };
    notes::attach(dir, "trip", Some(root.path().canonicalize().unwrap())).unwrap();
    assert_eq!([chats("Pay"), chats("Garden")], ["secret", "open"]);
    let folder = root.path().join("Caderno");
    fs::write(folder.join("Pay.md"), "See the garden").unwrap();
    fs::write(folder.join("Garden.md"), format!("A pond\n\n{LINE}")).unwrap();
    assert_eq!([chats("Pay"), chats("Garden")], ["secret", "open secret"]);
    notes::attach(dir, "trip", None).unwrap();
    assert_eq!([chats("Pay"), chats("Garden")], ["secret", "open secret"]);
    let text = load(&store, "trip").unwrap().unwrap().markdown;
    save_by_person(&store, &trip, &text.replace("## Pay", "## Wages")).unwrap();
    assert_eq!(chats("Wages"), "secret");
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
