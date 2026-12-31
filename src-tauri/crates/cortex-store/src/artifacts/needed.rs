//! Which blobs the artifacts here need, for who removes one that came from another device.

use std::collections::BTreeSet;

use cortex_artifacts::ContentHash;

use super::{kept_sources, read_manifest, ArtifactStore};
use crate::error::StoreError;

impl ArtifactStore {
    /// Runs `change` while nobody else writes or removes blobs, so that what it learns from
    /// [`Self::first_needed`] and [`Self::needed`] still holds when it removes one.
    pub fn with_blobs<T>(&self, change: impl FnOnce() -> T) -> T {
        let _held = self.blob_lock();
        change()
    }

    /// The blobs that the manifests here name themselves: each version's tree and the files kept
    /// from an import. Fails when a manifest cannot be read, since it may name more.
    pub fn first_needed(&self) -> Result<BTreeSet<ContentHash>, StoreError> {
        let mut needed = BTreeSet::new();
        for manifest in self.manifests() {
            let envelope = read_manifest(&manifest)?;
            needed.extend(envelope.versions.iter().map(|v| v.content_hash.clone()));
            needed.extend(kept_sources(&envelope).cloned());
        }
        Ok(needed)
    }

    /// Every blob that an artifact here needs. Fails when a manifest or a tree cannot be read.
    pub fn needed(&self) -> Result<BTreeSet<ContentHash>, StoreError> {
        let mut needed = self.first_needed()?;
        for manifest in self.manifests() {
            for version in &read_manifest(&manifest)?.versions {
                needed.extend(self.tree(version)?.files().iter().map(|f| f.hash.clone()));
            }
        }
        Ok(needed)
    }
}
