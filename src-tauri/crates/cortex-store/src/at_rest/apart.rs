//! The copies that restore points keep: sealed like everything else, but there may be gigabytes of
//! them, so opening each one at every start, or converting them all under the lock that every save
//! waits for, would hold up the app.
//!
//! So the start opens one of them, and the switch converts them after the rest, one at a time. A
//! mark on disk says that some may still be as the switch was before; without it all are as it is
//! now. Reading tells a sealed file by how it starts, so a mixed folder works.

use std::io;
use std::path::{Path, PathBuf};

use super::{
    held_key_for, mode_lock, open, read_marker, replace, seal, sealed_header, status_mode, MAGIC,
};

/// `<this>/<folder>/objects/` holds the copies of one folder.
const ROOT: &str = "chat/restore-points";
const COPIES: &str = "objects";
/// There while copies are left to convert.
const CONVERTING: &str = "chat/restore-points/.converting";

/// Whether `path` is one of the copies, or the folder of them.
pub(super) fn is_apart(root: &Path, path: &Path) -> bool {
    let Ok(rel) = path.strip_prefix(root) else {
        return false;
    };
    rel.strip_prefix(ROOT).is_ok_and(|rel| {
        rel.components()
            .nth(1)
            .is_some_and(|c| c.as_os_str() == COPIES)
    })
}

/// The copies there are now. One that goes meanwhile is no error.
fn copies(root: &Path) -> impl Iterator<Item = io::Result<PathBuf>> {
    let folders = std::fs::read_dir(root.join(ROOT));
    folders
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter(|folder| folder.path().join(COPIES).is_dir())
        .flat_map(|folder| walkdir::WalkDir::new(folder.path().join(COPIES)))
        .filter_map(|entry| match entry {
            Ok(entry) if entry.file_type().is_file() => Some(Ok(entry.into_path())),
            Ok(_) => None,
            Err(e) if is_gone(&e) => None,
            Err(e) => Some(Err(e.into())),
        })
}

pub(super) fn is_gone(error: &walkdir::Error) -> bool {
    error
        .io_error()
        .is_some_and(|e| e.kind() == io::ErrorKind::NotFound)
}

/// Notes that the copies are to be converted, before the switch says otherwise than they are. The
/// caller holds the mode lock.
pub(super) fn begin(root: &Path) -> io::Result<()> {
    if !root.join(ROOT).try_exists()? {
        return Ok(());
    }
    replace(&root.join(CONVERTING), b"")
}

fn is_converting(root: &Path) -> bool {
    root.join(CONVERTING).try_exists().unwrap_or(true)
}

/// The first `count` copies that are sealed, which stand for all of them: each was written with
/// the one key of this folder. None without looking where the switch says that none is.
pub(super) fn some_sealed(root: &Path, count: usize) -> io::Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    let all_plain = !is_converting(root) && read_marker(root)?.is_some_and(|m| !m.enabled);
    if all_plain {
        return Ok(found);
    }
    for copy in copies(root) {
        if found.len() == count {
            break;
        }
        let copy = copy?;
        if unless_gone(sealed_header(&copy))? == Some(true) {
            found.push(copy);
        }
    }
    Ok(found)
}

/// Copies that are not yet as the switch says.
pub fn left_to_convert(root: &Path) -> usize {
    if !is_converting(root) {
        return 0;
    }
    let to_seal = status_mode(root);
    copies(root)
        .filter_map(Result::ok)
        .filter(|copy| sealed_header(copy).is_ok_and(|sealed| sealed != to_seal))
        .count()
}

/// Converts the copies until all are as the switch says, whichever way it is turned meanwhile, or
/// until `stopped`. Each takes the lock of the switch for itself, so that saving goes on. How many
/// were converted.
pub fn convert_apart(root: &Path, stopped: &dyn Fn() -> bool) -> io::Result<usize> {
    let mut converted = 0;
    while is_converting(root) {
        let mut now = 0;
        let begun = read_marker(root)?;
        for copy in copies(root) {
            if stopped() {
                return Ok(converted + now);
            }
            let copy = copy?;
            let _mode = mode_lock(root)?;
            let to_seal = read_marker(root)?.is_some_and(|m| m.enabled);
            let key = held_key_for(root).ok_or(io::ErrorKind::PermissionDenied)?;
            now += usize::from(convert(&copy, &key, to_seal)?);
        }
        converted += now;
        if stopped() {
            break;
        }
        if now == 0 {
            let _mode = mode_lock(root)?;
            // Turned since: the ones looked at first are as it was.
            if read_marker(root)? == begun {
                done(root)?;
            }
        }
    }
    Ok(converted)
}

/// Opens every copy, for who holds the mode lock and is about to let the key go.
pub(super) fn convert_now(root: &Path, key: &[u8; 32]) -> io::Result<()> {
    if !is_converting(root) {
        return Ok(());
    }
    for copy in copies(root) {
        convert(&copy?, key, false)?;
    }
    done(root)
}

fn done(root: &Path) -> io::Result<()> {
    unless_gone(std::fs::remove_file(root.join(CONVERTING))).map(|_| ())
}

/// `None` where the file went meanwhile.
fn unless_gone<T>(result: io::Result<T>) -> io::Result<Option<T>> {
    match result {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        other => other.map(Some),
    }
}

/// Whether `copy` had to be converted. One that does not open stays as it is: it is damaged, and
/// going back says so.
fn convert(copy: &Path, key: &[u8; 32], to_seal: bool) -> io::Result<bool> {
    let Some(bytes) = unless_gone(std::fs::read(copy))? else {
        return Ok(false);
    };
    let converted = match (bytes.starts_with(MAGIC), to_seal) {
        (true, false) => match open(key, &bytes) {
            Ok(plain) => plain,
            Err(e) => {
                log::warn!("a copy in a restore point stays sealed: {e}");
                return Ok(false);
            }
        },
        (false, true) => seal(key, &bytes)?,
        _ => return Ok(false),
    };
    Ok(unless_gone(replace(copy, &converted))?.is_some())
}

#[cfg(test)]
mod tests;
