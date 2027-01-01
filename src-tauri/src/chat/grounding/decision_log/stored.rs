//! A project's decision log as an artifact (design D1 of `decision-log`): one `decision` artifact
//! in the app's sealed store, whose origin is the project, with `source/decisions.json`. Every
//! change is a version, by the person or by Cortex, so the log's history needs nothing of its own.

use cortex_artifacts::{
    Actor, AiGenerated, ArtifactType, AuthorId, ContentPath, Encoding, Envelope, LocalId,
    MediaType, ModelId, Origin, Saved, Slug, Source,
};

use super::Log;
use crate::chat::artifacts::{ArtifactStore, ContentFile, Create, Save};
use crate::chat::error::ChatError;
use crate::chat::store::Project;

const SOURCE: &str = "source/decisions.json";
/// Who Cortex's versions are by.
const CORTEX: &str = "agent:cortex-decisions";

/// Who saves a version.
#[derive(Debug, Clone, PartialEq)]
pub enum Author {
    /// A proposal by Cortex: the model that made it, when known.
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

/// Whether `envelope` is the decision log of `project`.
pub(crate) fn is_log_of(envelope: &Envelope, project: &str) -> bool {
    envelope.artifact_type == ArtifactType::Decision
        && envelope
            .provenance
            .origin
            .as_ref()
            .and_then(|o| o.project_id.as_ref())
            .is_some_and(|p| p.as_str() == project)
}

/// The log of `project` among `envelopes`: the oldest, should two first saves have raced.
pub(crate) fn pick(
    envelopes: impl IntoIterator<Item = Envelope>,
    project: &str,
) -> Option<Envelope> {
    envelopes
        .into_iter()
        .filter(|e| is_log_of(e, project))
        .min_by(|a, b| a.created_at.at().cmp(&b.created_at.at()))
}

/// The log of `project`, when it has one.
pub(crate) fn find(store: &ArtifactStore, project: &str) -> Result<Option<Envelope>, ChatError> {
    let found = pick(store.list(), project);
    crate::chat::project_notebook::stored::whole(store, ArtifactType::Decision, project, found)
}

/// The log at `envelope`'s head.
pub(crate) fn head(store: &ArtifactStore, envelope: &Envelope) -> Result<Log, ChatError> {
    let version = envelope
        .head_version()
        .ok_or_else(|| ChatError::Invalid("The decision log has no version.".into()))?;
    let log = store.file(version, SOURCE)?;
    log.and_then(|b| serde_json::from_slice(&b).ok())
        .ok_or_else(|| ChatError::Invalid("The decision log cannot be read.".into()))
}

/// The log of `project`; an empty one when it has none yet.
pub(crate) fn load(store: &ArtifactStore, project: &str) -> Result<Log, ChatError> {
    find(store, project)?.map_or_else(|| Ok(Log::default()), |e| head(store, &e))
}

/// Saves `log` as `project`'s decision log by `author`, the first save creating the artifact.
/// Returns whether a version was added.
pub(crate) fn save(
    store: &ArtifactStore,
    project: &Project,
    log: &Log,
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
        bytes: serde_json::to_vec_pretty(log).map_err(ChatError::internal)?,
    }];
    let title = if project.name.trim().is_empty() {
        "Decisions".to_string()
    } else {
        project.name.clone()
    };
    match find(store, &project.id)? {
        Some(existing) => {
            let (_, saved) = store.save(
                &existing.id,
                Save {
                    source,
                    files,
                    author: author.actor(),
                    message: Some(message.to_string()),
                    title: Some(title),
                },
            )?;
            Ok(matches!(saved, Saved::Added(_)))
        }
        None => {
            let origin = Origin {
                project_id: Some(
                    LocalId::try_from(project.id.as_str()).map_err(ChatError::internal)?,
                ),
                ..Origin::default()
            };
            let ai_generated = match author {
                Author::Person => AiGenerated::None,
                Author::Cortex { .. } => AiGenerated::Generated,
            };
            store.create(Create {
                artifact_type: ArtifactType::Decision,
                title,
                source,
                files,
                author: author.actor(),
                ai_generated,
                origin: Some(origin),
                // Kept by Cortex for the project, not made by the person: the envelope's default.
                classification: cortex_artifacts::Classification::default(),
            })?;
            Ok(true)
        }
    }
}

/// Reads `project`'s log, applies `change` and saves it as one version by `author`. Returns
/// what `change` returned and the log after it.
pub(crate) fn update<T>(
    store: &ArtifactStore,
    project: &Project,
    author: Author,
    message: &str,
    change: impl FnOnce(&mut Log) -> Result<T, ChatError>,
) -> Result<(T, Log), ChatError> {
    let mut log = load(store, &project.id)?;
    let out = change(&mut log)?;
    save(store, project, &log, author, message)?;
    Ok((out, log))
}

/// Deletes `project`'s decision log and every version of it, when it has one.
pub(crate) fn delete(store: &ArtifactStore, project: &str) -> Result<(), ChatError> {
    for envelope in store.list().into_iter().filter(|e| is_log_of(e, project)) {
        store.delete(&envelope.id)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
