//! Changing an artifact's history: adding a version unless nothing changed, restoring, taking
//! a version from another device, finding the heads, and recording derivations and exports.
//!
//! `versions` only grows and has no cap (decision C3): a restore is a new version, and space
//! is bounded by deduplication and retention, never by dropping history.

use crate::envelope::{Actor, Derivation, Envelope, Export, Relation, Version};
use crate::validate::{EnvelopeError, Problem};
use crate::values::{ContentHash, Timestamp, Uuid7};

/// What a save did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Saved {
    /// The content equals the head's: no version was added.
    Unchanged,
    /// A version with this id was added and is the new head.
    Added(Uuid7),
}

/// A new version's content and who made it.
#[derive(Clone, Debug)]
pub struct Change {
    /// Hash of the new tree (`content::Tree::hash`).
    pub content_hash: ContentHash,
    pub author: Actor,
    pub message: Option<String>,
}

fn unknown(field: &str) -> EnvelopeError {
    EnvelopeError::Invalid {
        field: field.into(),
        problem: Problem::UnknownVersion,
    }
}

impl Envelope {
    /// Adds a version after the head, unless its content equals the head's.
    pub fn add_version(&mut self, change: Change) -> Saved {
        if self
            .head_version()
            .is_some_and(|h| h.content_hash == change.content_hash)
        {
            return Saved::Unchanged;
        }
        let parents = vec![self.head];
        Saved::Added(self.push(change, parents))
    }

    /// Makes the content of `version` current again, as a new version after the head.
    pub fn restore(
        &mut self,
        version: &Uuid7,
        author: Actor,
        message: Option<String>,
    ) -> Result<Saved, EnvelopeError> {
        let content_hash = self
            .version(version)
            .ok_or_else(|| unknown("version"))?
            .content_hash
            .clone();
        Ok(self.add_version(Change {
            content_hash,
            author,
            message,
        }))
    }

    /// Joins two heads: a version whose parents are the current head and `other`.
    pub fn merge(&mut self, other: &Uuid7, change: Change) -> Result<Uuid7, EnvelopeError> {
        if self.version(other).is_none() {
            return Err(unknown("other"));
        }
        let parents = vec![self.head, *other];
        Ok(self.push(change, parents))
    }

    /// Takes a version made elsewhere (another device, a shared folder). `head` stays where the
    /// person left it; if the version branches off, the artifact now has two heads.
    pub fn receive_version(&mut self, version: Version) -> Result<(), EnvelopeError> {
        if self.version(&version.id).is_some() {
            return Err(EnvelopeError::Invalid {
                field: "version.id".into(),
                problem: Problem::DuplicateVersionId,
            });
        }
        if version.parents.iter().any(|p| self.version(p).is_none()) {
            return Err(EnvelopeError::Invalid {
                field: "version.parents".into(),
                problem: Problem::ParentNotEarlier,
            });
        }
        self.modified_at = Timestamp::now();
        self.versions.push(version);
        Ok(())
    }

    /// The versions no other version names as a parent, oldest first. More than one is a
    /// conflict, shown to the person until a merge names them all.
    pub fn heads(&self) -> Vec<&Uuid7> {
        self.versions
            .iter()
            .map(|v| &v.id)
            .filter(|id| !self.versions.iter().any(|v| v.parents.contains(id)))
            .collect()
    }

    /// A `derivedFrom` entry for an artifact made from this one at `version` (the head when
    /// `None`), so the new artifact records exactly which content it came from.
    pub fn derivation(
        &self,
        version: Option<&Uuid7>,
        relation: Relation,
        tool: Option<String>,
    ) -> Result<Derivation, EnvelopeError> {
        let v = self
            .version(version.unwrap_or(&self.head))
            .ok_or_else(|| unknown("version"))?;
        Ok(Derivation {
            artifact_id: self.id,
            version_id: v.id,
            content_hash: v.content_hash.clone(),
            relation,
            tool,
        })
    }

    /// Whether `export` was made from a version other than the head.
    pub fn is_out_of_date(&self, export: &Export) -> bool {
        export.from_version != self.head
    }

    fn push(&mut self, change: Change, parents: Vec<Uuid7>) -> Uuid7 {
        let now = Timestamp::now();
        let id = Uuid7::new();
        self.versions.push(Version {
            id,
            created: now.clone(),
            content_hash: change.content_hash,
            parents,
            author: change.author,
            message: change.message,
            channel: None,
        });
        self.head = id;
        self.modified_at = now;
        id
    }
}

#[cfg(test)]
mod tests;
