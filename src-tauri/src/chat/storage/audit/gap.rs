//! What the log could not record. `record` never stops an action, so every failure is counted
//! here until the log can say it itself, in one [`Kind::Gap`] entry.
//!
//! The count is kept in a small plain file beside the data folder, outside `chat/` because the
//! reason may be that there is no key to seal with: two times, a number and a reason, nothing of
//! what was done. When the number cannot be written, the file is emptied, which needs no room, and
//! the gap is said as "some".

use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::support::error::StoreError;

/// Why the log cannot record.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Reason {
    DiskFull,
    Damaged,
    /// No key to seal it with: it is never written in the clear.
    NoKey,
    CannotWrite,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) struct Gap {
    /// The first action not recorded; unknown when it could not be written down.
    pub since: Option<DateTime<Utc>>,
    pub until: DateTime<Utc>,
    pub missed: Option<u64>,
    pub reason: Reason,
}

fn path(config_dir: &Path) -> PathBuf {
    config_dir.join(".activity-gap.json")
}

/// What has not been recorded and is not yet said in the log.
pub(crate) fn pending(config_dir: &Path) -> Option<Gap> {
    let path = path(config_dir);
    let text = std::fs::read(&path).ok()?;
    serde_json::from_slice(&text).ok().or_else(|| {
        let until = std::fs::metadata(&path).and_then(|m| m.modified()).ok()?;
        Some(Gap {
            since: None,
            until: until.into(),
            missed: None,
            reason: Reason::CannotWrite,
        })
    })
}

fn save(path: &Path, gap: &Gap) -> std::io::Result<()> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let mut file = tempfile::NamedTempFile::new_in(parent)?;
    serde_json::to_writer(&mut file, gap)?;
    file.persist(path).map(|_| ()).map_err(|e| e.error)
}

pub(crate) fn reason(config_dir: &Path, error: &StoreError) -> Reason {
    use std::io::ErrorKind;
    match error {
        StoreError::Invalid(_) | StoreError::Parse { .. } => Reason::Damaged,
        StoreError::Read { source, .. } if source.kind() == ErrorKind::InvalidData => {
            Reason::Damaged
        }
        StoreError::Write { source, .. } | StoreError::Read { source, .. }
            if matches!(
                source.kind(),
                ErrorKind::StorageFull | ErrorKind::QuotaExceeded
            ) =>
        {
            Reason::DiskFull
        }
        StoreError::Locked { .. } => Reason::NoKey,
        _ if crate::chat::at_rest::held_key_for(config_dir).is_none() => Reason::NoKey,
        _ => Reason::CannotWrite,
    }
}

/// One more action that the log could not take. The caller holds the writer's lock when it can.
pub(super) fn missed(config_dir: &Path, error: &StoreError) {
    let reason = reason(config_dir, error);
    let now = Utc::now();
    let mut gap = pending(config_dir).unwrap_or(Gap {
        since: Some(now),
        until: now,
        missed: Some(0),
        reason,
    });
    gap.until = now;
    gap.reason = reason;
    gap.missed = gap.missed.map(|n| n.saturating_add(1));
    let path = path(config_dir);
    // A number left behind would be too small after a restart: better none.
    if save(&path, &gap).is_err() && std::fs::File::create(&path).is_err() {
        log::warn!("could not keep count of what the activity log missed");
    }
}

/// Says the pending gap through `write` and forgets it once written.
pub(super) fn settle(
    config_dir: &Path,
    write: impl FnOnce(Gap) -> Result<(), StoreError>,
) -> Result<(), StoreError> {
    let Some(gap) = pending(config_dir) else {
        return Ok(());
    };
    write(gap)?;
    if let Err(e) = std::fs::remove_file(path(config_dir)) {
        if e.kind() != std::io::ErrorKind::NotFound {
            log::warn!("could not forget a gap of the activity log: {e}");
        }
    }
    Ok(())
}
