//! Migration steps: in order, after a backup of what they touch, put back when one fails.
//!
//! A step is added here, in [`steps`], with the
//! format change that needs it.

use std::path::{Path, PathBuf};

use serde::Serialize;

use super::{write_manifest, Format, Manifest, Versions, MANIFEST};

/// The folder of backups, at the data folder's root: one dated folder per migration.
pub const BACKUPS: &str = "data-backups";
/// Backups kept: the newest ones.
const KEEP: usize = 2;

/// One step of one format, from `from` to `from + 1`.
#[derive(Clone, Copy)]
pub struct Migration {
    pub format: Format,
    pub from: u32,
    /// What the step may change, relative to the data folder: files or folders.
    pub touches: &'static [&'static str],
    pub run: fn(&Path) -> Result<(), String>,
}

const MEMORIES: &str = "chat/memories.json";

pub fn steps() -> Vec<Migration> {
    vec![Migration {
        format: Format::Library,
        from: 1,
        touches: &[MEMORIES],
        run: migrate_memories,
    }]
}

fn migrate_memories(dir: &Path) -> Result<(), String> {
    use crate::settings_file::{read_json, write_json, Storage};
    use serde_json::Value;
    let path = dir.join(MEMORIES);
    let Some(mut data) = read_json::<Value>(&path, Storage::Sealed).map_err(String::from)? else {
        return Ok(());
    };
    let object = data.as_object_mut().ok_or("Invalid memory file")?;
    if let Some(items) = object.get_mut("items") {
        for item in items.as_array_mut().ok_or("Invalid memory list")? {
            let fact = item.as_object_mut().ok_or("Invalid memory entry")?;
            fact.entry("previous")
                .or_insert_with(|| Value::Array(Vec::new()));
            fact.entry("source")
                .or_insert_with(|| Value::from("unknown"));
        }
    }
    write_json(&path, Storage::Sealed, &data).map_err(String::from)
}

/// What a successful [`migrate`] did.
#[derive(Debug, PartialEq)]
pub struct Migrated {
    /// Steps run; 0 when every format was current (then nothing was copied).
    pub steps: usize,
    pub backup: Option<PathBuf>,
}

/// Why [`migrate`] failed, and whether the folder is as it was.
#[derive(Debug, PartialEq)]
pub struct Failure {
    pub reason: String,
    /// The touched files were put back from the backup (or nothing had been touched).
    pub restored: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BackupInfo<'a> {
    /// The manifest's versions before the migration.
    before: &'a Manifest,
    touches: &'a [&'a str],
}

/// `current`, without the formats whose steps need a file that waits for the person: those stay as
/// they were `found`, for a later start.
pub fn possible(dir: &Path, found: &Versions, current: &Versions, steps: &[Migration]) -> Versions {
    let waits = |rel: &str| {
        walkdir::WalkDir::new(dir.join(rel))
            .into_iter()
            .flatten()
            .any(|entry| crate::at_rest::waits(entry.path()).unwrap_or(true))
    };
    let mut target = current.clone();
    for (format, to) in &mut target {
        let from = found.get(format).copied().unwrap_or(*to);
        let mut run = steps
            .iter()
            .filter(|s| s.format == *format && (from..*to).contains(&s.from));
        if run.any(|step| step.touches.iter().any(|rel| waits(rel))) {
            *to = from;
        }
    }
    target
}

/// Brings every format in `found` up to `current` with `steps`, then writes the manifest.
/// `stamp` names the backup folder (`YYYY-MM-DD-HHMMSS`).
pub fn migrate(
    dir: &Path,
    found: &Versions,
    current: &Versions,
    steps: &[Migration],
    stamp: &str,
    app_version: &str,
) -> Result<Migrated, Failure> {
    let plan = plan(found, current, steps).map_err(|reason| Failure {
        reason,
        restored: true,
    })?;
    let before = Manifest::new(found, app_version);
    let after = Manifest::new(current, app_version);
    if plan.is_empty() {
        // Formats the folder lacked, now recorded; no step and no backup.
        let on_disk = super::read_manifest(dir).ok().flatten().map(|m| m.formats);
        if on_disk.as_ref() != Some(&after.formats) {
            write_manifest(dir, &after).map_err(|reason| Failure {
                reason,
                restored: true,
            })?;
        }
        return Ok(Migrated {
            steps: 0,
            backup: None,
        });
    }
    let mut touches: Vec<&'static str> = plan.iter().flat_map(|s| s.touches).copied().collect();
    touches.sort_unstable();
    touches.dedup();
    let backup = dir.join(BACKUPS).join(stamp);
    back_up(dir, &backup, &touches, &before).map_err(|e| Failure {
        reason: format!("the backup could not be made: {e}"),
        restored: true,
    })?;
    // The manifest follows each step, so a crash between two steps never runs the first again.
    let mut now = found.clone();
    for step in &plan {
        let result = (step.run)(dir).and_then(|()| {
            now.insert(step.format, step.from + 1);
            write_manifest(dir, &Manifest::new(&now, app_version))
        });
        if let Err(e) = result {
            let reason = format!(
                "{} {} → {}: {e}",
                step.format.key(),
                step.from,
                step.from + 1
            );
            let restored = restore(dir, &backup, &touches)
                .map_err(|r| {
                    log::error!("the backup in {} was not put back: {r}", backup.display())
                })
                .is_ok();
            return Err(Failure { reason, restored });
        }
    }
    if now != *current {
        // Formats the folder lacked; a failure here loses nothing, they are added next start.
        if let Err(e) = write_manifest(dir, &after) {
            log::warn!("{e}");
        }
    }
    prune(&dir.join(BACKUPS));
    Ok(Migrated {
        steps: plan.len(),
        backup: Some(backup),
    })
}

/// The steps to run, in order: by format, then by version. A missing step is an error before
/// anything is touched.
fn plan(
    found: &Versions,
    current: &Versions,
    steps: &[Migration],
) -> Result<Vec<Migration>, String> {
    let mut plan = Vec::new();
    for (format, target) in current {
        let from = found.get(format).copied().unwrap_or(*target);
        for version in from..*target {
            let step = steps
                .iter()
                .find(|s| s.format == *format && s.from == version)
                .ok_or_else(|| format!("no step for {} from version {version}", format.key()))?;
            plan.push(*step);
        }
    }
    Ok(plan)
}

/// Copies each touched path and the manifest under `backup`, with `backup.json`.
fn back_up(dir: &Path, backup: &Path, touches: &[&str], before: &Manifest) -> std::io::Result<()> {
    std::fs::create_dir_all(backup)?;
    for rel in touches.iter().copied().chain([MANIFEST]) {
        let from = dir.join(rel);
        if std::fs::symlink_metadata(&from).is_ok() {
            copy_tree(&from, &backup.join(rel))?;
        }
    }
    let info = serde_json::to_vec_pretty(&BackupInfo { before, touches })?;
    std::fs::write(backup.join("backup.json"), info)
}

/// Puts back each touched path and the manifest as the backup has them; a path the backup does
/// not have did not exist before, so it is removed.
fn restore(dir: &Path, backup: &Path, touches: &[&str]) -> std::io::Result<()> {
    for rel in touches.iter().copied().chain([MANIFEST]) {
        let path = dir.join(rel);
        remove(&path)?;
        let saved = backup.join(rel);
        if std::fs::symlink_metadata(&saved).is_ok() {
            copy_tree(&saved, &path)?;
        }
    }
    Ok(())
}

fn remove(path: &Path) -> std::io::Result<()> {
    match std::fs::symlink_metadata(path) {
        Ok(m) if m.is_dir() => std::fs::remove_dir_all(path),
        Ok(_) => std::fs::remove_file(path),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

/// Copies a file or a folder with everything in it, byte for byte (sealed files stay sealed). In
/// an encrypted profile the copy of a file that is still plain is sealed.
fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    for entry in walkdir::WalkDir::new(from) {
        let entry = entry.map_err(std::io::Error::other)?;
        let rel = entry
            .path()
            .strip_prefix(from)
            .map_err(std::io::Error::other)?;
        let target = if rel.as_os_str().is_empty() {
            to.to_path_buf()
        } else {
            to.join(rel)
        };
        if entry.file_type().is_dir() {
            std::fs::create_dir_all(&target)?;
        } else {
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent)?;
            }
            crate::at_rest::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

/// Keeps the newest [`KEEP`] backups; their names sort by date.
fn prune(backups: &Path) {
    let Ok(entries) = std::fs::read_dir(backups) else {
        return;
    };
    let mut names: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| e.path())
        .collect();
    names.sort();
    let old = names.len().saturating_sub(KEEP);
    for path in &names[..old] {
        if let Err(e) = std::fs::remove_dir_all(path) {
            log::warn!(
                "an old data backup was not removed ({}): {e}",
                path.display()
            );
        }
    }
}
