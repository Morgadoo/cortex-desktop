//! Which blobs the artifacts here need, for who removes one that came from another device.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use cortex_artifacts::ContentHash;

use super::{kept_sources, read_manifest, ArtifactStore};
use crate::error::StoreError;

/// Blobs that artifacts here need. A blob does not say whose it is, so while one artifact cannot
/// be read, any blob that is not among these may be its own.
#[derive(Debug, Default)]
pub struct Needed {
    pub blobs: BTreeSet<ContentHash>,
    /// The folders of the artifacts that could not be read whole.
    pub unread: Vec<PathBuf>,
}

impl Needed {
    fn leave(&mut self, manifest: &Path, why: &StoreError) {
        log::warn!("an artifact cannot be read whole: {why}");
        let folder = manifest.parent().unwrap_or(manifest);
        if self.unread.last().is_none_or(|last| last != folder) {
            self.unread.push(folder.to_path_buf());
        }
    }
}

impl ArtifactStore {
    /// Runs `change` while nobody else writes or removes blobs, so that what it learns from
    /// [`Self::first_needed`] and [`Self::needed`] still holds when it removes one.
    pub fn with_blobs<T>(&self, change: impl FnOnce() -> T) -> T {
        let _held = self.blob_lock();
        change()
    }

    /// The blobs that the manifests here name themselves: each version's tree and the files kept
    /// from an import.
    pub fn first_needed(&self) -> Needed {
        let mut needed = Needed::default();
        for manifest in self.manifests() {
            match read_manifest(&manifest) {
                Ok(envelope) => {
                    let trees = envelope.versions.iter().map(|v| v.content_hash.clone());
                    needed.blobs.extend(trees);
                    needed.blobs.extend(kept_sources(&envelope).cloned());
                }
                Err(e) => needed.leave(&manifest, &e),
            }
        }
        needed
    }

    /// Every blob that an artifact here needs, as far as the manifests and trees can be read.
    pub fn needed(&self) -> Needed {
        let mut needed = self.first_needed();
        for manifest in self.manifests() {
            // One that cannot be read is noted already.
            let Ok(envelope) = read_manifest(&manifest) else {
                continue;
            };
            for version in &envelope.versions {
                match self.tree(version) {
                    Ok(tree) => needed
                        .blobs
                        .extend(tree.files().iter().map(|f| f.hash.clone())),
                    Err(e) => needed.leave(&manifest, &e),
                }
            }
        }
        needed
    }
}
