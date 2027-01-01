//! Task lists in the artifact store: one per project and one for the person, a version per
//! change, sealed and out of the gallery, deleted with the project; and reminders that fire
//! once, also after the app was closed.

use chrono::{Duration, TimeZone};

use super::*;
use crate::chat::project_tasks::{AddedBy, Details};
use crate::chat::store::{self, ShareMode};

fn project(dir: &Path, id: &str, name: &str) -> Project {
    let project = Project {
        id: id.into(),
        name: name.into(),
        instructions: String::new(),
        tone: String::new(),
        icon: String::new(),
        library_id: None,
        repo_ids: vec![],
        agent_ids: vec![],
        share_mode: ShareMode::Cards,
        sources: Vec::new(),
    };
    let mut projects = store::load_projects(dir);
    projects.push(project.clone());
    store::save_projects(dir, &projects).unwrap();
    project
}

fn add(
    store: &ArtifactStore,
    owner: Owner,
    title: &str,
    remind_at: Option<DateTime<Utc>>,
) -> String {
    let details = Details {
        remind_at,
        ..Details::default()
    };
    update(store, owner, Author::Person, "Added", |list| {
        list.add(title, details, AddedBy::Person, Utc::now())
    })
    .unwrap()
    .0
}

#[test]
fn each_change_is_a_version_of_its_owner_s_list() {
    let dir = tempfile::tempdir().unwrap();
    let store = ArtifactStore::local(dir.path());
    let trip = project(dir.path(), "trip", "Viagem a Lisboa");
    assert!(load(&store, "trip").unwrap().tasks.is_empty());
    let id = add(&store, Owner::Project(&trip), "Reservar o hotel", None);
    let cortex = Author::Cortex {
        model: Some("anthropic/claude-haiku-5-5".into()),
    };
    update(&store, Owner::Project(&trip), cortex, "Completed", |list| {
        list.set_done(&id, true, Utc::now())
    })
    .unwrap();
    add(&store, Owner::Person, "Tomar o comprimido", None);
    let envelope = find(&store, "trip").expect("a list");
    assert_eq!(envelope.artifact_type, ArtifactType::TaskList);
    assert!(is_list_of(&envelope, "trip") && !is_list_of(&envelope, ""));
    assert_eq!(envelope.versions.len(), 2);
    assert_eq!(envelope.versions[1].message.as_deref(), Some("Completed"));
    assert_eq!(envelope.versions[1].author.id.as_str(), CORTEX);
    // The person's own list is another artifact, with no project behind it.
    let own = find(&store, "").expect("the person's list");
    assert_ne!(own.id, envelope.id);
    assert_eq!(
        load(&store, "").unwrap().tasks[0].title,
        "Tomar o comprimido"
    );
    assert_eq!(load(&store, "trip").unwrap().tasks.len(), 1);
    let all: Vec<String> = load_all(&store).into_iter().map(|(id, _)| id).collect();
    assert_eq!(all, ["trip", ""]);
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
    assert!(update(
        &store,
        Owner::Project(&trip),
        Author::Person,
        "Completed",
        |list| { list.set_done("nope", true, Utc::now()) }
    )
    .is_err());
    assert_eq!(find(&store, "trip").unwrap().versions.len(), 2);
    // Deleted with its project; the person's list stays.
    delete(&store, "trip").unwrap();
    delete(&store, "").unwrap();
    assert!(find(&store, "trip").is_none());
    assert!(find(&store, "").is_some());
}

#[test]
fn a_reminder_fires_once_even_across_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let store = ArtifactStore::local(dir.path());
    let clients = project(dir.path(), "clients", "Clientes 2027");
    let nine = Utc.with_ymd_and_hms(2026, 12, 18, 9, 0, 0).unwrap();
    add(&store, Owner::Project(&clients), "Ligar ao Rui", Some(nine));
    add(
        &store,
        Owner::Person,
        "Tomar o comprimido",
        Some(nine + Duration::hours(1)),
    );
    assert!(fire_reminders(dir.path(), nine - Duration::minutes(1)).is_empty());
    let fired = fire_reminders(dir.path(), nine + Duration::seconds(10));
    assert_eq!(fired.len(), 1);
    assert_eq!(
        (fired[0].project_id.as_str(), fired[0].project.as_str()),
        ("clients", "Clientes 2027")
    );
    assert_eq!(fired[0].reminder.title, "Ligar ao Rui");
    assert!(!fired[0].reminder.late);
    // The next tick, and a new process reading the same folder, show nothing for it again.
    assert!(fire_reminders(dir.path(), nine + Duration::seconds(40)).is_empty());
    drop(store);
    assert!(fire_reminders(dir.path(), nine + Duration::minutes(30)).is_empty());
    // The other was missed while the app was closed for two days: once, marked late.
    let back = nine + Duration::days(2);
    let fired = fire_reminders(dir.path(), back);
    assert_eq!(fired.len(), 1);
    assert_eq!(
        (fired[0].project_id.as_str(), fired[0].project.as_str()),
        ("", "")
    );
    assert!(fired[0].reminder.late);
    assert_eq!(fired[0].reminder.at, nine + Duration::hours(1));
    assert!(fire_reminders(dir.path(), back + Duration::days(1)).is_empty());
    // Each firing is a version by Cortex with no model behind it.
    let envelope = find(&ArtifactStore::local(dir.path()), "clients").unwrap();
    let last = envelope.versions.last().unwrap();
    assert_eq!(last.message.as_deref(), Some("Reminded"));
    assert_eq!(
        (last.author.id.as_str(), last.author.model.is_none()),
        (CORTEX, true)
    );
}

#[test]
fn a_list_whose_project_is_gone_reminds_nobody() {
    let dir = tempfile::tempdir().unwrap();
    let store = ArtifactStore::local(dir.path());
    let gone = project(dir.path(), "gone", "Antigo");
    let nine = Utc.with_ymd_and_hms(2026, 12, 18, 9, 0, 0).unwrap();
    add(&store, Owner::Project(&gone), "Ligar", Some(nine));
    store::save_projects(dir.path(), &[]).unwrap();
    assert!(fire_reminders(dir.path(), nine + Duration::hours(1)).is_empty());
}

/// A list that is not encrypted where the others are waits for the person: it is neither an empty one
/// nor replaced meanwhile, and is used again once they accept it.
#[test]
fn a_list_that_waits_for_the_person_is_left_as_it_is() {
    use crate::chat::at_rest;
    if !crate::chat::audit::isolated("a_list_that_waits_for_the_person_is_left_as_it_is") {
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    at_rest::enable_with(dir, [5; 32]).unwrap();
    let store = ArtifactStore::local(dir);
    add(&store, Owner::Person, "Call Rui", None);
    let manifest = store.manifests().remove(0);
    let plain = at_rest::read(&manifest).unwrap();
    std::fs::write(&manifest, &plain).unwrap();

    let unread = |said: Result<List, ChatError>| said.unwrap_err().to_string();
    assert!(unread(load(&store, "")).contains("[task:unread]"));
    let added = update(&store, Owner::Person, Author::Person, "Added", |list| {
        list.add("Another", Details::default(), AddedBy::Person, Utc::now())
    });
    assert!(unread(added.map(|(_, list)| list)).contains("[task:unread]"));
    assert_eq!(store.manifests().len(), 1, "no second list");
    assert_eq!(std::fs::read(&manifest).unwrap(), plain);
    let waiting = at_rest::status(dir).waiting;
    assert_eq!(waiting.len(), 1, "{waiting:?}");
    assert!(manifest.ends_with(&waiting[0]));

    assert_eq!(at_rest::accept(dir, &waiting), Ok(1));
    assert_eq!(load(&store, "").unwrap().tasks[0].title, "Call Rui");
}
