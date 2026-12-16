//! Content addressing (design D5): the hash of a file, the tree that lists a version's files,
//! the tree's hash (a version's `contentHash`) and the blob keys under `blobs/sha256/`.
//!
//! Hashing a tree rather than one file lets a version span a document and its images, or the
//! files of an app, and still be named by one hash; storing the tree as a blob lets a version
//! be rebuilt from that hash alone.

use std::collections::{BTreeSet, HashSet};

use serde::Serialize;

use crate::validate::{EnvelopeError, Problem};
use crate::values::{ContentHash, ContentPath};

/// One file of a version.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct TreeFile {
    // Field order is the canonical key order (sorted): the tree's JSON is hashed as written.
    pub hash: ContentHash,
    pub path: ContentPath,
    pub size: u64,
}

/// Every content file of a version, sorted by path.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Tree {
    files: Vec<TreeFile>,
}

impl Tree {
    /// The tree of `files`, given as path and bytes. Paths are normalized to NFC (macOS may
    /// return NFD), so the same name gives the same tree on every platform.
    pub fn from_files<'a, P, I>(files: I) -> Result<Self, EnvelopeError>
    where
        P: AsRef<str>,
        I: IntoIterator<Item = (P, &'a [u8])>,
    {
        let entries = files.into_iter().map(|(path, bytes)| {
            let path =
                ContentPath::try_from(path.as_ref()).map_err(|e| EnvelopeError::Invalid {
                    field: "tree.files".into(),
                    problem: e.into(),
                })?;
            Ok(TreeFile {
                hash: ContentHash::of(bytes),
                path,
                size: bytes.len() as u64,
            })
        });
        Self::from_entries(entries.collect::<Result<Vec<_>, EnvelopeError>>()?)
    }

    /// A tree from files already hashed (when the storage engine has the hashes on record).
    pub fn from_entries(mut files: Vec<TreeFile>) -> Result<Self, EnvelopeError> {
        // `String`'s order is UTF-8 byte order, as the design fixes.
        files.sort_by(|a, b| a.path.cmp(&b.path));
        if files.windows(2).any(|w| w[0].path == w[1].path) {
            return Err(EnvelopeError::Invalid {
                field: "tree.files".into(),
                problem: Problem::Repeated,
            });
        }
        Ok(Self { files })
    }

    pub fn files(&self) -> &[TreeFile] {
        &self.files
    }

    /// The canonical JSON of the tree: sorted keys, no white space (RFC 8785, which for
    /// strings and non-negative integers is what serde_json writes).
    pub fn canonical_json(&self) -> Vec<u8> {
        // Serializing strings and integers cannot fail.
        serde_json::to_vec(self).unwrap_or_default()
    }

    /// The version's `contentHash`.
    pub fn hash(&self) -> ContentHash {
        ContentHash::of(&self.canonical_json())
    }

    /// Keys of every blob this version needs: each file and the tree itself, once each.
    pub fn blob_keys(&self) -> BTreeSet<BlobKey> {
        self.files
            .iter()
            .map(|f| BlobKey::of(&f.hash))
            .chain([BlobKey::of(&self.hash())])
            .collect()
    }

    /// The blobs a save must write: the ones in `blob_keys` not already in `present`. A file
    /// already stored for any artifact of the same store root is not written again.
    pub fn blobs_to_write(&self, present: &HashSet<BlobKey>) -> Vec<BlobKey> {
        self.blob_keys()
            .into_iter()
            .filter(|k| !present.contains(k))
            .collect()
    }
}

/// Where a blob lives in a plain store root: `blobs/sha256/<first two hex>/<64 hex>` (the
/// OCI image layout). The first two characters keep directories small.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BlobKey(String);

impl BlobKey {
    pub fn of(hash: &ContentHash) -> Self {
        let hex = hash.hex();
        Self(format!("blobs/sha256/{}/{hex}", &hex[..2]))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for BlobKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests;
