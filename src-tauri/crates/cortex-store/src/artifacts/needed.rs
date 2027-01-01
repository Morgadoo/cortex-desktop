//! Which blobs the artifacts here need, for who removes one that came from another device.

use std::collections::BTreeSet;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use cortex_artifacts::ContentHash;

use super::{kept_sources, read_manifest, ArtifactStore, MANIFEST};
use crate::error::StoreError;

/// Blobs that artifacts here need. A blob does not say whose it is, so while one artifact cannot
/// be read, any blob that is not among these may be its own.
#[derive(Debug, Default)]
pub struct Needed {
    pub blobs: BTreeSet<ContentHash>,
    /// The folders of the artifacts that could not be read whole, or the one that holds them.
    pub unread: Vec<PathBuf>,
}

impl Needed {
    fn leave(&mut self, folder: &Path, why: &StoreError) {
        log::warn!("an artifact cannot be read whole: {why}");
        if self.unread.last().is_none_or(|last| last != folder) {
            self.unread.push(folder.to_path_buf());
        }
    }
}

/// What is in `folder`, by name: nothing where there is no such folder.
fn inside(folder: &Path) -> io::Result<Vec<PathBuf>> {
    let entries = match std::fs::read_dir(folder) {
        Err(e) if is_absent(&e) => return Ok(Vec::new()),
        entries => entries?.map(|entry| Ok(entry?.path())),
    };
    let mut found = entries.collect::<io::Result<Vec<_>>>()?;
    found.sort();
    Ok(found)
}

fn is_absent(why: &io::Error) -> bool {
    matches!(why.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory)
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
        self.look(false)
    }

    /// Every blob that an artifact here needs, as far as the manifests and trees can be read.
    pub fn needed(&self) -> Needed {
        self.look(true)
    }

    /// Reads each manifest once: one that failed only the second time would be left out unnoticed.
    fn look(&self, into_trees: bool) -> Needed {
        let mut needed = Needed::default();
        let list = |folder: &Path, needed: &mut Needed| {
            inside(folder).unwrap_or_else(|e| {
                needed.leave(folder, &StoreError::read(folder, e));
                Vec::new()
            })
        };
        let years = list(&self.artifacts_dir(), &mut needed);
        let folders: Vec<_> = (years.iter())
            .flat_map(|year| list(year, &mut needed))
            .collect();
        for folder in folders {
            let manifest = folder.join(MANIFEST);
            // One that cannot be looked at is read, to say why.
            let absent = match std::fs::metadata(&manifest) {
                Ok(found) => !found.is_file(),
                Err(e) => is_absent(&e),
            };
            if absent {
                continue;
            }
            let envelope = match read_manifest(&manifest) {
                Ok(envelope) => envelope,
                Err(e) => {
                    needed.leave(&folder, &e);
                    continue;
                }
            };
            let trees = envelope.versions.iter().map(|v| v.content_hash.clone());
            needed.blobs.extend(trees);
            needed.blobs.extend(kept_sources(&envelope).cloned());
            for version in envelope.versions.iter().filter(|_| into_trees) {
                match self.tree(version) {
                    Ok(tree) => needed
                        .blobs
                        .extend(tree.files().iter().map(|f| f.hash.clone())),
                    Err(e) => needed.leave(&folder, &e),
                }
            }
        }
        needed
    }
}
