//! Earlier versions of what Cortex keeps for the person and for itself: agents, workflows and
//! their own tools, the memory list, knowledge pages, instructions, an agent's notebook and
//! scheduled tasks (LobeHub and Open WebUI keep versions of prompts and assistants).
//!
//! There is one mechanism of versions, the artifact store's (R8.9 `single-version-mechanism`):
//! each item is an internal artifact of the app's store, found by name ([`Item`]), every save
//! that changes it is a version, with no cap (decision C3), and all of it is sealed (B5). This
//! module only maps the kinds to items and keeps the functions its callers always used. Restoring
//! is saving an old version again, so the one it replaces is kept too.
//!
//! One version of an item can be marked production (LibreChat's prompt versions): that one is what
//! runs, and saved edits stay a draft until they are marked in turn. The mark is the version's
//! `channel` in the envelope (report 09 §6.7).

use crate::error::StoreError;
use std::path::Path;

use chrono::{DateTime, Utc};
use cortex_artifacts::{ArtifactType, Slug};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::artifacts::{ArtifactStore, Item};

/// The kinds of item kept, with the artifact type and subtype each is stored as.
const TYPES: &[(&str, ArtifactType, Option<&str>)] = &[
    ("agents", ArtifactType::Agent, None),
    ("workflows", ArtifactType::Workflow, None),
    ("tools", ArtifactType::Tool, None),
    // What the assistant writes about itself and the user, so every change can be undone.
    ("memories", ArtifactType::Memory, None),
    ("knowledge", ArtifactType::KnowledgePage, None),
    ("notebooks", ArtifactType::Memory, Some("agent-notebook")),
    ("instructions", ArtifactType::Instruction, None),
    // Scheduled tasks: what runs on its own, and when.
    ("tasks", ArtifactType::Workflow, Some("scheduled-task")),
];

/// The channel of the version that runs.
const PRODUCTION: &str = "production";

fn item(kind: &str, id: &str) -> Result<Item, StoreError> {
    let (_, artifact_type, subtype) = TYPES
        .iter()
        .find(|(k, ..)| *k == kind)
        .ok_or_else(|| StoreError::Invalid(format!("Unknown kind {kind}.")))?;
    if id.is_empty()
        || id.len() > 80
        || !id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err(StoreError::InvalidId {
            kind: "versioned item",
            id: id.to_string(),
        });
    }
    Ok(Item {
        name: format!("{kind}/{id}"),
        artifact_type: *artifact_type,
        subtype: subtype
            .map(Slug::try_from)
            .transpose()
            .map_err(|e| StoreError::Invalid(e.to_string()))?,
    })
}

/// A value as an item keeps it: pretty JSON of the `Value`, whose keys are sorted, so the same
/// value always hashes the same.
fn encode(value: &Value) -> Result<Vec<u8>, StoreError> {
    serde_json::to_vec_pretty(value).map_err(|e| StoreError::Invalid(e.to_string()))
}

fn to_value<T: Serialize>(value: &T) -> Result<Value, StoreError> {
    serde_json::to_value(value).map_err(|e| StoreError::Invalid(e.to_string()))
}

/// Records a first save, before there is a previous value to keep.
pub fn record<T: Serialize>(
    config_dir: &Path,
    kind: &str,
    id: &str,
    value: &T,
) -> Result<(), StoreError> {
    let item = item(kind, id)?;
    ArtifactStore::local(config_dir).keep_item(&item, &[encode(&to_value(value)?)?])?;
    Ok(())
}

/// Keeps `previous` as a version of the item, when it differs from what is about to be saved,
/// and `next` as the version after it: the head is always the item as last saved. When
/// `previous` is already the head it adds nothing; when the item changed outside Cortex since,
/// its state then is kept too.
pub fn keep<T: Serialize>(
    config_dir: &Path,
    kind: &str,
    id: &str,
    previous: &T,
    next: &T,
) -> Result<(), StoreError> {
    let item = item(kind, id)?;
    let (previous, next) = (to_value(previous)?, to_value(next)?);
    if previous == next {
        return Ok(());
    }
    ArtifactStore::local(config_dir).keep_item(&item, &[encode(&previous)?, encode(&next)?])?;
    Ok(())
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Version {
    /// The version's id in the store.
    pub id: String,
    /// When it was saved.
    pub at: DateTime<Utc>,
    pub value: Value,
}

/// An item's earlier versions, newest first: every version but the head, which is the item as
/// it is now. A version that cannot be read is left out.
pub fn list(config_dir: &Path, kind: &str, id: &str) -> Result<Vec<Version>, StoreError> {
    let item = item(kind, id)?;
    let store = ArtifactStore::local(config_dir);
    let Some(envelope) = store.item(&item.name)? else {
        return Ok(Vec::new());
    };
    Ok(envelope
        .versions
        .iter()
        .rev()
        .filter(|v| v.id != envelope.head)
        .filter_map(|v| {
            let bytes = store.item_value(&envelope, v).ok()??;
            Some(Version {
                id: v.id.to_string(),
                at: v.created.at(),
                value: serde_json::from_slice(&bytes).ok()?,
            })
        })
        .collect())
}

/// What changed from version `id` of an item to the version after it (or to `current()`, the
/// item as it is now, when `id` is the newest), as a line diff.
pub fn diff(
    config_dir: &Path,
    kind: &str,
    id: &str,
    version: &str,
    current: impl FnOnce() -> Option<Value>,
) -> Result<String, StoreError> {
    let all = list(config_dir, kind, id)?;
    let i = all
        .iter()
        .position(|v| v.id == version)
        .ok_or_else(|| StoreError::NotFound {
            kind: "version",
            id: version.to_string(),
        })?;
    let pretty = |v: &Value| serde_json::to_string_pretty(v).unwrap_or_default();
    let older = pretty(&all[i].value);
    // `all` is newest first: the version after this one is at i - 1.
    let newer = match i.checked_sub(1) {
        Some(n) => pretty(&all[n].value),
        None => current()
            .map(|v| pretty(&v))
            .ok_or_else(|| StoreError::Invalid("This is the newest version.".into()))?,
    };
    Ok(cortex_kernel::diff::unified(&older, &newer))
}

/// The version marked production, and when it was saved.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Production {
    pub at: DateTime<Utc>,
    pub value: Value,
}

fn production_channel() -> Slug {
    Slug::try_from(PRODUCTION).expect("a valid slug")
}

pub fn production(config_dir: &Path, kind: &str, id: &str) -> Option<Production> {
    let item = item(kind, id).ok()?;
    let store = ArtifactStore::local(config_dir);
    let envelope = store.item(&item.name).ok()??;
    let channel = production_channel();
    let version = envelope
        .versions
        .iter()
        .rev()
        .find(|v| v.channel.as_ref() == Some(&channel))?;
    let bytes = store.item_value(&envelope, version).ok()??;
    Some(Production {
        at: version.created.at(),
        value: serde_json::from_slice(&bytes).ok()?,
    })
}

/// Marks `value` as the item's production version, or, with `None`, goes back to running the
/// current one.
pub fn set_production(
    config_dir: &Path,
    kind: &str,
    id: &str,
    value: Option<Value>,
) -> Result<Option<Production>, StoreError> {
    let item = item(kind, id)?;
    let store = ArtifactStore::local(config_dir);
    let channel = production_channel();
    match value {
        Some(value) => {
            let (envelope, version) = store.mark_item(&item, &encode(&value)?, &channel)?;
            let at = envelope
                .version(&version)
                .map_or_else(Utc::now, |v| v.created.at());
            Ok(Some(Production { at, value }))
        }
        None => {
            if let Some(envelope) = store.item(&item.name)? {
                store.set_channel(&envelope.id, &channel, None)?;
            }
            Ok(None)
        }
    }
}

#[cfg(test)]
mod tests;
