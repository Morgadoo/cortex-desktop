//! A task list as an artifact (design D2 of `project-tasks`): one `task-list` artifact in the
//! app's sealed store per project, whose origin is the project, and one with no origin for the
//! person's own list, each with `source/tasks.json`. Every change is a version, by the person or
//! by Cortex, so the list's history needs nothing of its own. Due reminders are taken here too
//! ([`fire_reminders`]), since firing one is a change to its list.

use std::path::Path;

use chrono::{DateTime, Utc};
use cortex_artifacts::{
    Actor, AiGenerated, ArtifactType, AuthorId, ContentPath, Encoding, Envelope, LocalId,
    MediaType, ModelId, Origin, Saved, Slug, Source,
};

use super::{List, Refusal, Reminder};
use crate::chat::artifacts::{ArtifactStore, ContentFile, Create, Save};
use crate::chat::error::ChatError;
use crate::chat::project_notebook::stored::{unread, Unread};
use crate::chat::store::Project;

const SOURCE: &str = "source/tasks.json";
/// Who Cortex's versions are by.
const CORTEX: &str = "agent:cortex-tasks";
/// The title of the person's own list, which no project names.
const OWN_TITLE: &str = "My tasks";

/// Who saves a version.
#[derive(Debug, Clone, PartialEq)]
pub enum Author {
    /// Cortex, in a chat or firing a reminder: the model that made the change, when one did.
    Cortex { model: Option<String> },
    /// The person.
    Person,
}

impl Author {
    fn actor(&self) -> Actor {
        match self {
            Author::Person => Actor::local_user(),
            Author::Cortex { model } => Actor {
                id: AuthorId::try_from(CORTEX).expect("a valid agent id"),
                model: model
                    .as_deref()
                    .and_then(|m| ModelId::try_from(format!("model:{m}").as_str()).ok()),
                on_behalf_of: None,
            },
        }
    }
}

/// Whose list it is: a project's, or the person's own.
#[derive(Debug, Clone, Copy)]
pub enum Owner<'a> {
    Project(&'a Project),
    Person,
}

impl<'a> Owner<'a> {
    /// The owner the id names among `projects`: the person for an empty id.
    pub(crate) fn named(projects: &'a [Project], id: &str) -> Result<Self, ChatError> {
        if id.is_empty() {
            return Ok(Owner::Person);
        }
        projects
            .iter()
            .find(|p| p.id == id)
            .map(Owner::Project)
            .ok_or_else(|| super::Refusal::NoSuchProject.into())
    }

    /// The project's id; empty for the person's own list.
    pub(crate) fn id(&self) -> &'a str {
        match self {
            Owner::Project(p) => &p.id,
            Owner::Person => "",
        }
    }

    /// The project's name; empty for the person's own list.
    pub(crate) fn name(&self) -> &'a str {
        match self {
            Owner::Project(p) => &p.name,
            Owner::Person => "",
        }
    }

    fn title(&self) -> String {
        match self {
            Owner::Project(p) if !p.name.trim().is_empty() => p.name.clone(),
            Owner::Project(_) => "Tasks".into(),
            Owner::Person => OWN_TITLE.into(),
        }
    }
}

/// The project a task list belongs to; `None` for the person's own.
fn project_of(envelope: &Envelope) -> Option<&str> {
    envelope
        .provenance
        .origin
        .as_ref()
        .and_then(|o| o.project_id.as_ref())
        .map(|p| p.as_str())
}

/// Whether `envelope` is the task list of `owner` (a project's id, or empty for the person).
pub(crate) fn is_list_of(envelope: &Envelope, owner: &str) -> bool {
    envelope.artifact_type == ArtifactType::TaskList
        && project_of(envelope).unwrap_or_default() == owner
}

/// The list of `owner` in the store: the oldest, should two first saves have raced.
pub(crate) fn find(store: &ArtifactStore, owner: &str) -> Option<Envelope> {
    store
        .list()
        .into_iter()
        .filter(|e| is_list_of(e, owner))
        .min_by(|a, b| a.created_at.at().cmp(&b.created_at.at()))
}

/// [`find`]; an error when there is none because the owner's is there and cannot be read, so that
/// nobody takes it for an empty list or writes a second one.
pub(crate) fn find_whole(
    store: &ArtifactStore,
    owner: &str,
) -> Result<Option<Envelope>, ChatError> {
    let found = find(store, owner);
    // The person's own names no project.
    let whose = |u: &Unread| match owner {
        "" => !u.names("projectId"),
        project => u.names(project),
    };
    let is = |u: &Unread| u.says.is_none() || (u.names("task-list") && whose(u));
    if found.is_none() && unread(store, |_| false).iter().any(is) {
        return Err(Refusal::Unread.into());
    }
    Ok(found)
}

pub(crate) fn head(store: &ArtifactStore, envelope: &Envelope) -> Result<List, ChatError> {
    let version = envelope
        .head_version()
        .ok_or_else(|| ChatError::Internal("The task list has no version.".into()))?;
    let list = store.file(version, SOURCE)?;
    list.and_then(|b| serde_json::from_slice(&b).ok())
        .ok_or_else(|| Refusal::Unread.into())
}

/// The list of `owner`; an empty one when it has none yet.
pub(crate) fn load(store: &ArtifactStore, owner: &str) -> Result<List, ChatError> {
    find_whole(store, owner)?.map_or_else(|| Ok(List::default()), |e| head(store, &e))
}

/// Every list in the store with its project's id (empty for the person's own).
pub(crate) fn load_all(store: &ArtifactStore) -> Vec<(String, List)> {
    let mut envelopes: Vec<Envelope> = store
        .list()
        .into_iter()
        .filter(|e| e.artifact_type == ArtifactType::TaskList)
        .collect();
    envelopes.sort_by_key(|e| e.created_at.at());
    let mut out: Vec<(String, List)> = Vec::new();
    for envelope in envelopes {
        let owner = project_of(&envelope).unwrap_or_default().to_string();
        // A raced second artifact of the same owner is never read: `find` takes the oldest.
        if out.iter().any(|(id, _)| *id == owner) {
            continue;
        }
        if let Ok(list) = head(store, &envelope) {
            out.push((owner, list));
        }
    }
    out
}

/// Saves `list` as `owner`'s by `author`, the first save creating the artifact. Returns whether
/// a version was added.
pub(crate) fn save(
    store: &ArtifactStore,
    owner: Owner,
    list: &List,
    author: Author,
    message: &str,
) -> Result<bool, ChatError> {
    let media = MediaType::try_from("application/json").map_err(ChatError::internal)?;
    let source = Source {
        path: SOURCE.try_into().map_err(ChatError::internal)?,
        format: Slug::try_from("json").map_err(ChatError::internal)?,
        media_type: media.clone(),
        encoding: Some(Encoding::Utf8),
    };
    let files = vec![ContentFile {
        path: ContentPath::try_from(SOURCE).map_err(ChatError::internal)?,
        media_type: media,
        bytes: serde_json::to_vec_pretty(list).map_err(ChatError::internal)?,
    }];
    match find_whole(store, owner.id())? {
        Some(existing) => {
            let (_, saved) = store.save(
                &existing.id,
                Save {
                    source,
                    files,
                    author: author.actor(),
                    message: Some(message.to_string()),
                    title: Some(owner.title()),
                },
            )?;
            Ok(matches!(saved, Saved::Added(_)))
        }
        None => {
            let origin = match owner {
                Owner::Project(p) => Some(Origin {
                    project_id: Some(
                        LocalId::try_from(p.id.as_str()).map_err(ChatError::internal)?,
                    ),
                    ..Origin::default()
                }),
                Owner::Person => None,
            };
            let ai_generated = match author {
                Author::Person => AiGenerated::None,
                Author::Cortex { .. } => AiGenerated::Generated,
            };
            store.create(Create {
                artifact_type: ArtifactType::TaskList,
                title: owner.title(),
                source,
                files,
                author: author.actor(),
                ai_generated,
                origin,
                // Kept by Cortex for the project, not a document the person made: the default.
                classification: cortex_artifacts::Classification::default(),
            })?;
            Ok(true)
        }
    }
}

/// Reads `owner`'s list, applies `change` and saves it as one version by `author`. Returns what
/// `change` returned and the list after it. A refused change saves nothing.
pub(crate) fn update<T>(
    store: &ArtifactStore,
    owner: Owner,
    author: Author,
    message: &str,
    change: impl FnOnce(&mut List) -> Result<T, ChatError>,
) -> Result<(T, List), ChatError> {
    let before = load(store, owner.id())?;
    let mut list = before.clone();
    let out = change(&mut list)?;
    if save(store, owner, &list, author, message)?
        && !owner.id().is_empty()
        && message != "Restored"
    {
        if let Some(dir) = store.root().parent().and_then(Path::parent) {
            if let Some(envelope) =
                find(store, owner.id()).filter(|e| !e.classification.stays_here())
            {
                record_changes(dir, owner.id(), &envelope.id.to_string(), &before, &list);
            }
        }
    }
    Ok((out, list))
}

fn record_changes(dir: &Path, project: &str, list: &str, before: &List, after: &List) {
    use super::Status::{Done, Open, Proposed};
    use cortex_store::activity_days::{change, Event, Source};
    let source = Source::Task { list: list.into() };
    let additions: Vec<_> = after
        .tasks
        .iter()
        .filter_map(|task| {
            match (before.get(&task.id).map(|t| t.status), task.status) {
                (None | Some(Proposed), Open) | (Some(Open), Done) => (),
                _ => return None,
            }
            if task.source.as_ref().is_some_and(|s| {
                !crate::chat::store::load_conversation(dir, &s.chat)
                    .is_ok_and(|c| !c.temporary && !c.confidential)
            }) {
                return None;
            }
            Some(Event {
                id: format!(
                    "task:{list}:{}:{}:{:?}",
                    task.id, task.changed_at, task.status
                ),
                source: source.clone(),
                target: task.id.clone(),
                project: Some(project.into()),
                at: task.changed_at,
            })
        })
        .collect();
    if additions.is_empty() && before.tasks.len() <= after.tasks.len() {
        return;
    }
    let _ = change(dir, |h| {
        h.events
            .retain(|e| e.source != source || after.get(&e.target).is_some());
        for event in additions {
            h.add(event);
        }
        ((), true)
    });
}

/// Deletes `project`'s task list and every version of it, when it has one.
pub(crate) fn delete(store: &ArtifactStore, project: &str) -> Result<(), ChatError> {
    if project.is_empty() {
        return Ok(());
    }
    for envelope in store.list().into_iter().filter(|e| is_list_of(e, project)) {
        store.delete(&envelope.id)?;
        if let Some(dir) = store.root().parent().and_then(Path::parent) {
            let id = envelope.id.to_string();
            cortex_store::activity_days::forget(
                dir,
                |e| matches!(&e.source, cortex_store::activity_days::Source::Task {list} if list == &id),
            );
        }
    }
    Ok(())
}

/// A reminder to show, with the list it came from.
#[derive(Debug, Clone, PartialEq)]
pub struct Fired {
    /// The project's id; empty for the person's own list.
    pub project_id: String,
    /// The project's name; empty for the person's own list.
    pub project: String,
    pub reminder: Reminder,
}

/// Takes every reminder due at `now` across the lists and records each as shown, so it fires
/// once even if the app closes right after. No model and no network: the caller only notifies.
/// One missed while the app was closed is taken at the next call, marked late.
pub(crate) fn fire_reminders(config_dir: &Path, now: DateTime<Utc>) -> Vec<Fired> {
    let store = ArtifactStore::local(config_dir);
    let projects = crate::chat::store::load_projects(config_dir);
    let mut out = Vec::new();
    for (id, mut list) in load_all(&store) {
        let due = list.take_due_reminders(now);
        if due.is_empty() {
            continue;
        }
        // A list whose project is gone has no one to remind for; it goes with the project.
        let Ok(owner) = Owner::named(&projects, &id) else {
            continue;
        };
        let cortex = Author::Cortex { model: None };
        if let Err(e) = save(&store, owner, &list, cortex, "Reminded") {
            // Not recorded as shown: showing it now would show it again at the next tick.
            log::warn!("could not record a reminder as shown: {e}");
            continue;
        }
        out.extend(due.into_iter().map(|reminder| Fired {
            project_id: id.clone(),
            project: owner.name().to_string(),
            reminder,
        }));
    }
    out
}

#[cfg(test)]
mod tests;
