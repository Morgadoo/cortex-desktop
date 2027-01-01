//! Items: artifacts Cortex finds by a name of its own (`agents/<id>`, `memories/all`) rather
//! than by their id, for what it keeps for itself and the person may want back: agents,
//! workflows, tools, memories, pages, instructions (design D1 of `single-version-mechanism`).
//!
//! An item's value is one JSON file, `source/items/<name>.json`, and each save that changes it
//! is a version like any artifact's: no cap, deduplicated by hash, sealed in a sealed store.
//! `items.json` at the store's root maps names to ids. It is derived: when it is missing or
//! cannot be read it is rebuilt from the manifests whose source is under `source/items/`.

use std::collections::BTreeMap;

use cortex_artifacts::{
    Actor, AiGenerated, ArtifactType, Classification, Encoding, Envelope, MediaType, Slug, Source,
    Tree, Uuid7,
};
use serde::{Deserialize, Serialize};

use super::{blobs, invalid, ArtifactStore, ContentFile, Create, Save};
use crate::error::StoreError;

/// The index's file name, at the store's root.
const INDEX: &str = "items.json";
/// Where an item's value lives in its artifact; also how a manifest is known to be an item's.
const ITEM_DIR: &str = "source/items/";
/// The format of `items.json`. V1.2 `data-migrations` reads it before anything else in the file.
pub const ITEMS_FORMAT_VERSION: u32 = 1;

/// What an item is: its name and the type its artifact has.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    /// `/`-separated, each part letters, digits, `-` and `_` (checked by the caller's kinds).
    pub name: String,
    pub artifact_type: ArtifactType,
    pub subtype: Option<Slug>,
}

impl Item {
    fn path(&self) -> String {
        format!("{ITEM_DIR}{}.json", self.name)
    }

    fn files(&self, bytes: &[u8]) -> Result<Vec<ContentFile>, StoreError> {
        Ok(vec![ContentFile {
            path: self.path().try_into().map_err(invalid)?,
            media_type: json_type()?,
            bytes: bytes.to_vec(),
        }])
    }

    fn source(&self) -> Result<Source, StoreError> {
        Ok(Source {
            path: self.path().try_into().map_err(invalid)?,
            format: Slug::try_from("json").map_err(invalid)?,
            media_type: json_type()?,
            encoding: Some(Encoding::Utf8),
        })
    }

    /// The hash a version holding `bytes` has, to find it among the versions.
    fn tree_hash(&self, bytes: &[u8]) -> Result<cortex_artifacts::ContentHash, StoreError> {
        let path = self.path();
        Ok(Tree::from_files([(path.as_str(), bytes)])
            .map_err(invalid)?
            .hash())
    }
}

fn json_type() -> Result<MediaType, StoreError> {
    MediaType::try_from("application/json").map_err(invalid)
}

/// `items.json`.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Index {
    format_version: u32,
    items: BTreeMap<String, Uuid7>,
}

/// The item name of a manifest, when its source is an item's value.
fn name_of(envelope: &Envelope) -> Option<&str> {
    envelope
        .source
        .path
        .as_str()
        .strip_prefix(ITEM_DIR)?
        .strip_suffix(".json")
}

/// Two versions of `items.json` as one, for sync: every name of either, and where both have one,
/// the artifact that `shared` gives it. `None` when one is of a format this version does not know.
pub fn joined_index(shared: &[u8], ours: &[u8]) -> Option<Vec<u8>> {
    let read = |bytes| {
        let index: Index = serde_json::from_slice(bytes).ok()?;
        (index.format_version <= ITEMS_FORMAT_VERSION).then_some(index)
    };
    let (mut all, ours) = (read(shared)?, read(ours)?);
    for (name, id) in ours.items {
        all.items.entry(name).or_insert(id);
    }
    serde_json::to_vec_pretty(&all).ok()
}

impl ArtifactStore {
    fn index_path(&self) -> std::path::PathBuf {
        self.root.join(INDEX)
    }

    /// The index, and whether it was rebuilt from the manifests because it was missing or could
    /// not be read. One of a newer format is an error: rebuilding over it would lose what a newer
    /// app wrote.
    fn index(&self) -> Result<(Index, bool), StoreError> {
        let path = self.index_path();
        let read = crate::at_rest::read_to_string(&path)
            .ok()
            .and_then(|text| serde_json::from_str::<Index>(&text).ok());
        match read {
            Some(index) if index.format_version > ITEMS_FORMAT_VERSION => Err(invalid(format!(
                "{}: format {} is newer than this app's {ITEMS_FORMAT_VERSION}",
                path.display(),
                index.format_version
            ))),
            Some(index) => Ok((index, false)),
            None => Ok((self.rebuild_index(), true)),
        }
    }

    /// The index as the manifests say it: the oldest artifact of each name wins, should two
    /// first saves ever have raced.
    fn rebuild_index(&self) -> Index {
        let mut found: BTreeMap<String, Envelope> = BTreeMap::new();
        for envelope in self.list() {
            let Some(name) = name_of(&envelope) else {
                continue;
            };
            let older = found
                .get(name)
                .is_none_or(|kept| envelope.created_at.at() < kept.created_at.at());
            if older {
                found.insert(name.to_string(), envelope);
            }
        }
        Index {
            format_version: ITEMS_FORMAT_VERSION,
            items: found.into_iter().map(|(name, e)| (name, e.id)).collect(),
        }
    }

    /// Adds to the index the items that the store has and it does not name, as when another device
    /// brought them or an index without them. The names it has stay with their artifacts.
    pub fn complete_index(&self) -> Result<(), StoreError> {
        let _one_writer = crate::file_lock::hold(&self.index_path());
        let (mut index, rebuilt) = self.index()?;
        if rebuilt {
            return Ok(());
        }
        let before = index.items.len();
        for (name, id) in self.rebuild_index().items {
            index.items.entry(name).or_insert(id);
        }
        match index.items.len() == before {
            true => Ok(()),
            false => self.write_index(&index),
        }
    }

    fn write_index(&self, index: &Index) -> Result<(), StoreError> {
        let json = serde_json::to_vec_pretty(index).map_err(invalid)?;
        blobs::write_atomically(&self.index_path(), &json, self.sealed())
    }

    /// The envelope of item `name`, when it has been saved.
    pub fn item(&self, name: &str) -> Result<Option<Envelope>, StoreError> {
        let Some(id) = self.index()?.0.items.get(name).copied() else {
            return Ok(None);
        };
        match self.load(&id) {
            Ok(envelope) => Ok(Some(envelope)),
            Err(StoreError::NotFound { .. }) => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// The value `version` of an item holds.
    pub fn item_value(
        &self,
        envelope: &Envelope,
        version: &cortex_artifacts::Version,
    ) -> Result<Option<Vec<u8>>, StoreError> {
        self.file(version, envelope.source.path.as_str())
    }

    /// Saves each of `values` in turn as the item's value: a version for each that differs from
    /// the head, none for one equal to it. The first save creates the artifact. Under the
    /// index's lock, so two first saves of one item make one artifact.
    pub fn keep_item(&self, item: &Item, values: &[Vec<u8>]) -> Result<Envelope, StoreError> {
        let index_path = self.index_path();
        let _one_writer = crate::file_lock::hold(&index_path);
        let (mut index, rebuilt) = self.index()?;
        let existing = index
            .items
            .get(&item.name)
            .copied()
            .filter(|id| self.folder(id).is_some());
        let (mut envelope, rest) = match existing {
            Some(id) => {
                if rebuilt {
                    // Written now, so the next read need not scan every manifest.
                    self.write_index(&index)?;
                }
                (self.load(&id)?, values)
            }
            None => {
                let Some((first, rest)) = values.split_first() else {
                    return Err(invalid("an item needs a value"));
                };
                let created = self.create(Create {
                    artifact_type: item.artifact_type,
                    title: item.name.clone(),
                    source: item.source()?,
                    files: item.files(first)?,
                    author: Actor::local_user(),
                    ai_generated: AiGenerated::None,
                    origin: None,
                    classification: Classification::default(),
                })?;
                let created = match &item.subtype {
                    Some(subtype) => self.set_subtype(&created.id, Some(subtype.clone()))?,
                    None => created,
                };
                index.items.insert(item.name.clone(), created.id);
                self.write_index(&index)?;
                (created, rest)
            }
        };
        for value in rest {
            envelope = self
                .save(
                    &envelope.id,
                    Save {
                        source: item.source()?,
                        files: item.files(value)?,
                        author: Actor::local_user(),
                        message: None,
                        title: None,
                    },
                )?
                .0;
        }
        Ok(envelope)
    }

    /// Puts `channel` on the version of the item that holds `value`, the newest such, and takes it
    /// off every other version. A value no version holds is saved first, as the head.
    pub fn mark_item(
        &self,
        item: &Item,
        value: &[u8],
        channel: &Slug,
    ) -> Result<(Envelope, Uuid7), StoreError> {
        let hash = item.tree_hash(value)?;
        let found = self.item(&item.name)?.and_then(|e| {
            let version = e.versions.iter().rev().find(|v| v.content_hash == hash)?.id;
            Some((e.id, version))
        });
        let (id, version) = match found {
            Some(found) => found,
            None => {
                let envelope = self.keep_item(item, &[value.to_vec()])?;
                (envelope.id, envelope.head)
            }
        };
        Ok((self.set_channel(&id, channel, Some(&version))?, version))
    }

    /// Sets `channel` on `version` alone, or with `None` on no version of the artifact. The
    /// manifest changes; no version is added.
    pub fn set_channel(
        &self,
        id: &Uuid7,
        channel: &Slug,
        version: Option<&Uuid7>,
    ) -> Result<Envelope, StoreError> {
        self.rewrite_manifest(id, |e| {
            for v in &mut e.versions {
                if Some(&v.id) == version {
                    v.channel = Some(channel.clone());
                } else if v.channel.as_ref() == Some(channel) {
                    v.channel = None;
                }
            }
        })
    }
}

#[cfg(test)]
mod tests;
