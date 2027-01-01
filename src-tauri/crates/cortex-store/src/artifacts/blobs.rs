//! Blobs: each file and version tree stored once at `blobs/sha256/<2 hex>/<64 hex>`,
//! gzip-compressed (whole, never as diffs), sealed by encryption at rest when it is on, and
//! checked against its name when read.
//!
//! The name is the plain SHA-256 of the content, not a keyed hash: each device has its own
//! at-rest key and sync copies paths as they are, so a keyed name would differ per device
//! (design D3 of the `artifact-store` change).

use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};

use cortex_artifacts::{BlobKey, ContentHash, ContentPath, Tree, TreeFile};
use serde::Deserialize;

use crate::error::StoreError;
use crate::settings_file::{self, Storage};

fn path(root: &Path, hash: &ContentHash) -> PathBuf {
    super::under(root, BlobKey::of(hash).as_str())
}

/// Writes `bytes` to `path` through a temporary file beside it, so a reader never sees half a
/// file; through encryption at rest when `sealed` (a sealed store), as it is otherwise.
pub(super) fn write_atomically(path: &Path, bytes: &[u8], sealed: bool) -> Result<(), StoreError> {
    // A random suffix: two saves of the same blob at once must not share a temporary file.
    let tmp = path.with_extension(format!("{:016x}.tmp", rand::random::<u64>()));
    let storage = if sealed {
        Storage::Sealed
    } else {
        Storage::Plain
    };
    settings_file::write_atomically(path, &tmp, storage, bytes)
}

/// Stores `bytes` under `hash` unless a blob of that name is there already.
pub(super) fn put(
    root: &Path,
    hash: &ContentHash,
    bytes: &[u8],
    sealed: bool,
) -> Result<(), StoreError> {
    let path = path(root, hash);
    if path.is_file() {
        return Ok(());
    }
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    gz.write_all(bytes)
        .and_then(|()| gz.finish())
        .map_err(|e| StoreError::write(&path, e))
        .and_then(|compressed| write_atomically(&path, &compressed, sealed))
}

/// Removes blob `hash`, if it is there; a blob that cannot be removed is logged and left.
pub(super) fn remove(root: &Path, hash: &ContentHash) {
    let path = path(root, hash);
    match crate::at_rest::remove_file(&path) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => log::warn!("{}: not removed: {e}", path.display()),
    }
}

/// The content of blob `hash`, refused when it does not hash to its name.
pub(super) fn read(root: &Path, hash: &ContentHash) -> Result<Vec<u8>, StoreError> {
    let path = path(root, hash);
    let stored = crate::at_rest::read(&path).map_err(|e| StoreError::read(&path, e))?;
    let mut bytes = Vec::new();
    flate2::read::GzDecoder::new(stored.as_slice())
        .read_to_end(&mut bytes)
        .map_err(|e| StoreError::read(&path, e))?;
    if ContentHash::of(&bytes) != *hash {
        return Err(StoreError::Invalid(format!(
            "{}: the content does not match its hash; the blob is damaged",
            path.display()
        )));
    }
    Ok(bytes)
}

/// Whether `stored`, opened, is all of the blob named `hex`.
pub fn is_whole_blob(hex: &str, stored: &[u8]) -> bool {
    let mut bytes = Vec::new();
    let read = flate2::read::GzDecoder::new(stored).read_to_end(&mut bytes);
    read.is_ok() && ContentHash::of(&bytes).hex() == hex
}

/// A tree blob's JSON (`content::Tree` is written, never read, by `cortex-artifacts`).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TreeJson {
    files: Vec<FileJson>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileJson {
    hash: ContentHash,
    path: ContentPath,
    size: u64,
}

/// The tree stored under `hash`.
pub(super) fn read_tree(root: &Path, hash: &ContentHash) -> Result<Tree, StoreError> {
    let bytes = read(root, hash)?;
    let json: TreeJson = serde_json::from_slice(&bytes).map_err(|source| StoreError::Parse {
        path: path(root, hash),
        source,
    })?;
    Tree::from_entries(
        json.files
            .into_iter()
            .map(|f| TreeFile {
                hash: f.hash,
                path: f.path,
                size: f.size,
            })
            .collect(),
    )
    .map_err(super::invalid)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explicit_plain_export_and_locked_local_blob_are_distinct() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        crate::at_rest::unlock(root.to_owned(), None);
        let local = root.join("chat/artifact-store/blob");
        assert!(write_atomically(&local, b"local", true)
            .unwrap_err()
            .is_locked());
        assert!(!local.exists());
        assert!(!local.parent().unwrap().exists());
        let store = local.parent().unwrap();
        let hash = ContentHash::of(b"keep");
        let blob = path(store, &hash);
        std::fs::create_dir_all(blob.parent().unwrap()).unwrap();
        std::fs::write(&blob, crate::at_rest::MAGIC).unwrap();
        remove(store, &hash);
        assert_eq!(std::fs::read(blob).unwrap(), crate::at_rest::MAGIC);
        let export = root.join("project/export");
        write_atomically(&export, b"visible", false).unwrap();
        assert_eq!(std::fs::read(export).unwrap(), b"visible");
    }
}
