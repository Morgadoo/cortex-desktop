//! What the window marks of a project's notebook, decisions and tasks (R5.10): who may read each, and
//! which entries stay on this computer because of the chats that they came from.

use std::path::Path;

use cortex_artifacts::{ArtifactType, Classification};
use serde::Serialize;

use super::kept_here::Chats;
use super::project_notebook::{stored as notebook, Notebook};
use super::{decision_log::stored as log, project_tasks::stored as tasks};
use crate::chat::{artifacts::ArtifactStore, error::ChatError};

#[derive(Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct ProjectMarks {
    /// The artifact; `null` before the first save.
    pub id: Option<String>,
    pub classification: Classification,
    /// The headings or the ids of the entries that stay here because of their chats.
    pub by_chat: Vec<String>,
}

/// The marks of the `kind` of `project`, or of the person's own task list for an empty id.
pub(crate) fn marks(
    dir: &Path,
    project: &str,
    kind: ArtifactType,
) -> Result<ProjectMarks, ChatError> {
    let (store, chats) = (ArtifactStore::local(dir), Chats::now(dir));
    let mut by_chat = Vec::new();
    let found = match kind {
        ArtifactType::ProjectNotebook => notebook::load(&store, project)?.map(|head| {
            let book = Notebook::parse(&head.markdown);
            let stay = |(h, text): &(&str, &str)| !text.is_empty() && head.record.stays(h, &chats);
            by_chat.extend(book.parts().filter(stay).map(|(h, _)| h.to_string()));
            head.envelope
        }),
        ArtifactType::Decision => {
            let found = log::find(&store, project)?;
            let log = found.as_ref().map(|e| log::head(&store, e)).transpose()?;
            let all = log.into_iter().flat_map(|log| log.decisions);
            by_chat.extend(all.filter(|d| chats.stay(d.chat())).map(|d| d.id));
            found
        }
        ArtifactType::TaskList => {
            let found = tasks::find_whole(&store, project)?;
            let list = found.as_ref().map(|e| tasks::head(&store, e)).transpose()?;
            let all = list.into_iter().flat_map(|list| list.tasks);
            by_chat.extend(all.filter(|t| chats.stay(t.from())).map(|t| t.id));
            found
        }
        _ => None,
    };
    Ok(found.map_or_else(ProjectMarks::default, |e| ProjectMarks {
        id: Some(e.id.to_string()),
        classification: e.classification,
        by_chat,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::decision_log::{Log, Source};
    use crate::chat::gallery::set_classification;
    use crate::chat::project_notebook::{merge, Proposal, Record};
    use crate::chat::project_tasks::{AddedBy, Details, TaskSource};
    use crate::chat::store::{self, Conversation, Project};
    use ArtifactType::{Decision, ProjectNotebook, TaskList};

    /// An entry is marked while its chat is confidential, and the person marks the whole of each.
    #[test]
    fn the_window_is_told_what_stays_here_and_the_person_classifies_the_whole() {
        let folder = tempfile::tempdir().unwrap();
        let (dir, now) = (folder.path(), chrono::Utc::now());
        let project: Project =
            serde_json::from_value(serde_json::json!({ "id": "p", "name": "House" })).unwrap();
        store::save_projects(dir, std::slice::from_ref(&project)).unwrap();
        let class = |id: &str, confidential| {
            let mut chat = Conversation::new(id.into(), Some("p".into()), None);
            chat.confidential = confidential;
            store::save_conversation(dir, &chat).unwrap();
        };
        class("secret", false);
        class("open", false);
        let kinds = [ProjectNotebook, Decision, TaskList];
        for kind in kinds {
            assert_eq!(marks(dir, "p", kind).unwrap(), ProjectMarks::default());
        }
        let artifacts = ArtifactStore::local(dir);
        let of = |heading: &str, chat: &str| Proposal {
            heading: heading.into(),
            body: format!("What the chat {chat} said"),
            sources: vec![chat.into()],
            ..Proposal::default()
        };
        let all = [of("Pay", "secret"), of("Garden", "open")];
        let (text, record) = merge("", &Record::default(), &all, now).unwrap();
        let by = notebook::Author::Cortex { model: None };
        notebook::save(&artifacts, &project, &text, &record, by, "Updated").unwrap();
        let (mut decisions, mut ids) = (Log::default(), Vec::new());
        for chat in ["secret", "open"] {
            let (chat, title) = (chat.to_string(), String::new());
            let from = Source {
                chat: chat.clone(),
                title,
                message: None,
            };
            ids.push(
                decisions
                    .add(&format!("Of {chat}"), Some(from), now)
                    .unwrap(),
            );
        }
        log::save(&artifacts, &project, &decisions, log::Author::Person, "x").unwrap();
        let list = |owner: tasks::Owner| {
            let add = |l: &mut crate::chat::project_tasks::List| {
                let source = Some(TaskSource {
                    chat: "secret".into(),
                    ..Default::default()
                });
                let details = Details {
                    source,
                    ..Details::default()
                };
                l.add("Plain", Details::default(), AddedBy::Person, now)?;
                l.add("Ask", details, AddedBy::Person, now)
            };
            let person = tasks::Author::Person;
            tasks::update(&artifacts, owner, person, "Added", add)
                .unwrap()
                .0
        };
        let (task, own) = (
            list(tasks::Owner::Project(&project)),
            list(tasks::Owner::Person),
        );
        let kept = [
            ("p", ProjectNotebook, "Pay".to_string()),
            ("p", Decision, ids[0].clone()),
        ];
        let kept = kept
            .into_iter()
            .chain([("p", TaskList, task), ("", TaskList, own)]);
        for (project, kind, entry) in kept {
            let now = || marks(dir, project, kind).unwrap();
            class("secret", false);
            assert!(now().by_chat.is_empty(), "{kind:?}");
            class("secret", true);
            assert_eq!(now().by_chat, [entry], "{kind:?}");
            let (id, was) = (now().id.unwrap(), now().classification);
            set_classification(dir, &id, Classification::Confidential).unwrap();
            let is = now().classification;
            assert_eq!(
                (was, is),
                (Classification::Internal, Classification::Confidential)
            );
        }
    }
}
