//! What in a data folder is sealed, and with which key.

use super::apart::{is_apart, some_sealed};
use super::{not_converted, open, sealed_header, sealed_path, MAGIC};
use std::io;
use std::path::Path;

pub(super) enum Evidence<'a> {
    Mode,
    KeyNeeded,
    Verify(&'a [u8; 32]),
}

// Live logs can contain both plain and sealed lines across a switch change.
pub(super) fn live_file_needs_key(path: &Path) -> io::Result<bool> {
    match sealed_file(path, true, &Evidence::KeyNeeded) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        result => result,
    }
}

fn sealed_file(path: &Path, live: bool, evidence: &Evidence<'_>) -> io::Result<bool> {
    use base64::Engine as _;
    use std::io::BufRead as _;
    if sealed_header(path)? {
        if let Evidence::Verify(key) = evidence {
            let bytes = std::fs::read(path)?;
            if !bytes.starts_with(MAGIC) {
                return Err(io::ErrorKind::InvalidData.into());
            }
            open(key, &bytes)?;
        }
        return Ok(true);
    }
    if live && path.extension().is_some_and(|ext| ext == "jsonl") {
        let mut found = false;
        for line in io::BufReader::new(std::fs::File::open(path)?).lines() {
            let line = line?;
            if line.is_empty() || line.starts_with('{') {
                continue;
            }
            if let Evidence::Verify(key) = evidence {
                let bytes = base64::engine::general_purpose::STANDARD
                    .decode(line)
                    .map_err(|_| io::ErrorKind::InvalidData)?;
                if !bytes.starts_with(MAGIC) {
                    return Err(io::ErrorKind::InvalidData.into());
                }
                open(key, &bytes)?;
                found = true;
            } else {
                return Ok(true);
            }
        }
        return Ok(found);
    }
    Ok(false)
}

pub(super) fn has_sealed_data(config_dir: &Path, evidence: Evidence<'_>) -> io::Result<bool> {
    let chat = config_dir.join("chat");
    if !chat.try_exists()? {
        return Ok(false);
    }
    // Live runs and always-sealed files can identify a key, but neither tells
    // us whether conversion of ordinary files was enabled.
    let audit = chat.join("audit");
    let mut found = false;
    for entry in walkdir::WalkDir::new(chat)
        .follow_root_links(false)
        .into_iter()
        .filter_entry(|e| {
            sealed_path(config_dir, e.path(), true)
                && !is_apart(config_dir, e.path())
                && (!matches!(evidence, Evidence::Mode)
                    || (!sealed_path(config_dir, e.path(), false)
                        && !not_converted(config_dir, e.path())))
        })
    {
        let entry = entry?;
        if entry.file_type().is_symlink() {
            return if matches!(evidence, Evidence::Verify(_)) {
                Err(io::ErrorKind::InvalidInput.into())
            } else {
                Ok(true)
            };
        }
        // The audit writer stages in a private temporary file and may rename
        // it during this walk. Only published files can identify the key.
        if matches!(evidence, Evidence::Verify(_))
            && entry.path().starts_with(&audit)
            && entry.file_name().to_string_lossy().starts_with(".tmp")
        {
            continue;
        }
        if entry.file_type().is_file()
            && sealed_file(
                entry.path(),
                not_converted(config_dir, entry.path()),
                &evidence,
            )?
        {
            if !matches!(evidence, Evidence::Verify(_)) {
                return Ok(true);
            }
            found = true;
        }
    }
    Ok(found | copies_sealed(config_dir, &evidence, found)?)
}

/// The same for the copies of restore points, by a few of them: there may be too many to open
/// each. One that is damaged concerns only going back; that none opens with the key says that it is
/// not theirs, unless the rest of the folder was opened with it.
fn copies_sealed(config_dir: &Path, evidence: &Evidence<'_>, opened: bool) -> io::Result<bool> {
    let Evidence::Verify(_) = evidence else {
        return Ok(!some_sealed(config_dir, 1)?.is_empty());
    };
    let copies = some_sealed(config_dir, 8)?;
    let mut last = Ok(false);
    for copy in &copies {
        last = sealed_file(copy, false, evidence);
        if matches!(last, Ok(true)) {
            return last;
        }
    }
    match last {
        Err(_) if opened => Ok(true),
        other => other,
    }
}

/// A backup, or the folder set aside before v1, may be all that is left under the original key.
pub(super) fn earlier_copy_needs_key(config_dir: &Path) -> io::Result<bool> {
    for copy in crate::data_folder::earlier_copies(config_dir)? {
        if has_sealed_data(&copy, Evidence::KeyNeeded)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Whether something in the folder, or in an earlier copy of it, opens only with its key; also
/// when that cannot be told.
pub fn needs_key(config_dir: &Path) -> bool {
    has_sealed_data(config_dir, Evidence::KeyNeeded).unwrap_or(true)
        || earlier_copy_needs_key(config_dir).unwrap_or(true)
}

/// Whether `key` opens everything sealed in the folder.
pub fn opens(config_dir: &Path, key: &[u8; 32]) -> bool {
    has_sealed_data(config_dir, Evidence::Verify(key)).is_ok()
}
