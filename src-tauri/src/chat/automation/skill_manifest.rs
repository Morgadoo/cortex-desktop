//! Skills in the artifact store (R8.25; report 09 §6.7, §14): every save of a skill also records
//! it as a `skill` artifact, whose envelope is the skill's manifest and whose source is its
//! `SKILL.md`, byte for byte (the format does not change). The skills folder stays what the
//! runtime reads; the store adds where the skill came from (the envelope's provenance, set by the
//! first save) and its classification, which the R5.10 gate reads before a model sees the skill.
//!
//! A skill's artifact is the `skill` artifact titled with its name (names are unique). A store
//! that cannot be written is logged and never fails the save: the skill itself is saved.

use std::collections::HashMap;
use std::path::Path;

use cortex_artifacts::{
    Actor, AiGenerated, ArtifactType, AuthorId, Classification, ContentPath, Encoding, Envelope,
    LocalId, MediaType, Origin, Slug, Source, SourceKind, SourceRef, Timestamp,
};
use serde::Serialize;

use crate::chat::artifacts::{ArtifactStore, ContentFile, Create, Save};
use crate::chat::error::ChatError;

const SOURCE: &str = "source/SKILL.md";
/// Who the assistant's skills are by.
const CORTEX: &str = "agent:cortex";

/// Where a skill being saved came from. Only the first save of a skill records it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum SkillSource {
    /// Written or changed by the person (the Competências editor, a restore).
    Person,
    /// Imported by the person from a file or folder, by its name.
    File(String),
    /// Imported by the person from a link (a URL, the catalog, a plugin's link).
    Link(String),
    /// Saved by the assistant, in a chat when there is one.
    Assistant { chat: Option<String> },
    /// Learned from an agent's work.
    #[cfg(feature = "self-improvement")]
    Learned,
}

impl SkillSource {
    fn actor(&self) -> Actor {
        if matches!(self.ai_generated(), AiGenerated::Generated) {
            Actor {
                id: AuthorId::try_from(CORTEX).expect("a valid agent id"),
                model: None,
                on_behalf_of: None,
            }
        } else {
            Actor::local_user()
        }
    }

    fn ai_generated(&self) -> AiGenerated {
        match self {
            SkillSource::Assistant { .. } => AiGenerated::Generated,
            #[cfg(feature = "self-improvement")]
            SkillSource::Learned => AiGenerated::Generated,
            _ => AiGenerated::None,
        }
    }

    fn origin(&self) -> Option<Origin> {
        let SkillSource::Assistant { chat: Some(chat) } = self else {
            return None;
        };
        Some(Origin {
            chat_id: Some(LocalId::try_from(chat.as_str()).ok()?),
            ..Origin::default()
        })
    }

    fn sources(&self) -> Vec<SourceRef> {
        let (kind, reference) = match self {
            SkillSource::File(name) => (SourceKind::File, format!("upload:{name}")),
            SkillSource::Link(url) => (SourceKind::Web, url.clone()),
            _ => return Vec::new(),
        };
        vec![SourceRef {
            kind,
            reference,
            hash: None,
            retrieved_at: Some(Timestamp::now()),
            source_id: None,
        }]
    }
}

/// The artifact of skill `name` among `envelopes`: the oldest, should two first saves have raced.
fn pick(envelopes: impl IntoIterator<Item = Envelope>, name: &str) -> Option<Envelope> {
    envelopes
        .into_iter()
        .filter(|e| e.artifact_type == ArtifactType::Skill && e.title == name)
        .min_by(|a, b| a.created_at.at().cmp(&b.created_at.at()))
}

fn files(text: &str) -> Result<(Source, Vec<ContentFile>), ChatError> {
    let media = MediaType::try_from("text/markdown").map_err(ChatError::internal)?;
    let source = Source {
        path: SOURCE.try_into().map_err(ChatError::internal)?,
        format: Slug::try_from("markdown").map_err(ChatError::internal)?,
        media_type: media.clone(),
        encoding: Some(Encoding::Utf8),
    };
    let files = vec![ContentFile {
        path: ContentPath::try_from(SOURCE).map_err(ChatError::internal)?,
        media_type: media,
        bytes: text.as_bytes().to_vec(),
    }];
    Ok((source, files))
}

fn write(config_dir: &Path, name: &str, text: &str, from: &SkillSource) -> Result<(), ChatError> {
    let store = ArtifactStore::local(config_dir);
    let (source, files) = files(text)?;
    match pick(store.list(), name) {
        Some(existing) => {
            store.save(
                &existing.id,
                Save {
                    source,
                    files,
                    author: from.actor(),
                    message: None,
                    title: None,
                },
            )?;
        }
        None => {
            store.create_with_sources(
                Create {
                    artifact_type: ArtifactType::Skill,
                    title: name.to_string(),
                    source,
                    files,
                    author: from.actor(),
                    ai_generated: from.ai_generated(),
                    origin: from.origin(),
                    classification: crate::chat::privacy::new_artifacts(config_dir),
                },
                from.sources(),
            )?;
        }
    }
    Ok(())
}

/// Records skill `name`, whose `SKILL.md` is now `text`, in the store: its first save creates the
/// artifact with where it came from, a later one adds a version.
pub(crate) fn record(config_dir: &Path, name: &str, text: &str, from: &SkillSource) {
    if let Err(e) = write(config_dir, name, text, from) {
        log::warn!("skill {name} not recorded in the artifact store: {e}");
    }
}

/// Gives skill `name`'s artifact the name `to` and its `SKILL.md` as it is with that name, so its
/// versions, origin and classification go with it.
pub(crate) fn rename(config_dir: &Path, name: &str, to: &str, text: &str) -> Result<(), ChatError> {
    let store = ArtifactStore::local(config_dir);
    let Some(existing) = pick(store.list(), name) else {
        return Ok(());
    };
    let (source, files) = files(text)?;
    store.save(
        &existing.id,
        Save {
            source,
            files,
            author: Actor::local_user(),
            message: None,
            title: Some(to.to_string()),
        },
    )?;
    Ok(())
}

/// Deletes skill `name`'s artifact, with every version.
pub(crate) fn forget(config_dir: &Path, name: &str) {
    let store = ArtifactStore::local(config_dir);
    for envelope in store
        .list()
        .into_iter()
        .filter(|e| e.artifact_type == ArtifactType::Skill && e.title == name)
    {
        if let Err(e) = store.delete(&envelope.id) {
            log::warn!("skill {name}'s artifact not deleted: {e}");
        }
    }
}

/// Each skill's classification, by name. A skill missing here (built in, or saved before skills
/// had artifacts) counts as `internal`, which any model may read.
pub(crate) type Classes = HashMap<String, Classification>;

/// [`Classes`] from the store's envelopes; the oldest artifact of a name wins, as in [`pick`].
pub(crate) fn classes_of(envelopes: impl IntoIterator<Item = Envelope>) -> Classes {
    let mut skills: Vec<Envelope> = envelopes
        .into_iter()
        .filter(|e| e.artifact_type == ArtifactType::Skill)
        .collect();
    skills.sort_by_key(|e| e.created_at.at());
    let mut out = HashMap::new();
    for envelope in skills {
        out.entry(envelope.title).or_insert(envelope.classification);
    }
    out
}

/// [`Classes`] read from the store.
pub(crate) fn classifications(config_dir: &Path) -> Classes {
    classes_of(ArtifactStore::local(config_dir).list())
}

/// Whether the model behind `gate` may read a skill, by name: one it may not is not even listed
/// to it (R5.10).
pub(crate) fn readable_by<'g>(
    classes: Classes,
    gate: &'g crate::chat::artifact_gate::Gate,
) -> impl Fn(&str) -> bool + 'g {
    move |name| gate.admits(classes.get(name).copied().unwrap_or_default())
}

/// Who made a skill, as Competências says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum SkillMaker {
    You,
    Assistant,
    Imported,
}

/// Where a skill came from, for its editor.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct SkillOrigin {
    pub artifact_id: String,
    pub by: SkillMaker,
    /// The chat the assistant saved it in.
    pub chat_id: Option<String>,
    /// The file name or link it was imported from.
    pub imported: Option<String>,
    pub classification: Classification,
}

/// Where skill `name` came from; `None` when it has no artifact.
pub(crate) fn origin(config_dir: &Path, name: &str) -> Option<SkillOrigin> {
    let envelope = pick(ArtifactStore::local(config_dir).list(), name)?;
    let imported = envelope
        .provenance
        .sources
        .iter()
        .flatten()
        .find_map(|s| match s.kind {
            SourceKind::File => s.reference.strip_prefix("upload:").map(String::from),
            SourceKind::Web => Some(s.reference.clone()),
            _ => None,
        });
    let by = if imported.is_some() {
        SkillMaker::Imported
    } else if envelope.provenance.created_by.id.as_str() == CORTEX {
        SkillMaker::Assistant
    } else {
        SkillMaker::You
    };
    Some(SkillOrigin {
        artifact_id: envelope.id.to_string(),
        by,
        chat_id: envelope
            .provenance
            .origin
            .as_ref()
            .and_then(|o| o.chat_id.as_ref())
            .map(|c| c.to_string()),
        imported,
        classification: envelope.classification,
    })
}

#[cfg(test)]
mod tests;
