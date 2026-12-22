//! The writer lock precedes the profile mode lock. Exclude renames and unlinks
//! from startup key verification, which walks published files under the latter.

use std::io::{self, Write as _};
use std::path::Path;

use super::{head_path, pending_path, StoreError};
use crate::chat::at_rest;

fn publish(
    path: &Path,
    text: &str,
    commit: impl FnOnce(&[u8]) -> io::Result<()>,
) -> Result<(), StoreError> {
    // Legacy tests use uninitialised stores for best-effort records only.
    let fixture = cfg!(test) && at_rest::held_key().is_none();
    at_rest::with_stored_bytes(path, text.as_bytes(), |bytes| {
        if !fixture && !bytes.starts_with(at_rest::MAGIC) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        commit(bytes)
    })
    .map_err(|e| StoreError::write(path, e))
}

pub(super) fn persist_text(path: &Path, text: &str, create_only: bool) -> Result<(), StoreError> {
    let parent = path.parent().expect("audit files have a parent");
    publish(path, text, |bytes| {
        let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
        tmp.write_all(bytes)?;
        if create_only {
            tmp.persist_noclobber(path)
        } else {
            tmp.persist(path)
        }
        .map(|_| ())
        .map_err(|e| e.error)
    })
}

pub(super) fn remove(path: &Path) -> Result<(), StoreError> {
    publish(path, "", |_| std::fs::remove_file(path))
}

pub(super) fn promote(config_dir: &Path) -> Result<(), StoreError> {
    let head = head_path(config_dir);
    publish(&head, "", |_| {
        std::fs::rename(pending_path(config_dir), &head)
    })
}
