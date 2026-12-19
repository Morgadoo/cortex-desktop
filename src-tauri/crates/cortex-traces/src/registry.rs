//! The artifact registry: what the assistant made for itself, its versions, status and whether it is critical,
//! and a row of measurements for each artifact in the artifact store.
//!
//! For a stored artifact the store's manifest is the record of versions and content hashes; this
//! database is not sealed at rest, so they are not copied here. Its row only counts use.

use super::*;

use cortex_artifacts::Envelope;

/// Records lifecycle state and who made the artifact.
pub fn register(config_dir: &Path, kind: &str, id: &str, provenance: Option<&str>, status: &str) {
    with(config_dir, |c| {
        ensure(c, kind, id)?;
        c.execute(
            // Made active (approved, promoted again) is a fresh start for the lifecycle's idle
            // clock, so a tool approved after a long wait is not retired the next day.
            "UPDATE artifacts SET provenance = COALESCE(?3, provenance), status = ?4, last_used = CASE WHEN ?4 = 'active' THEN MAX(COALESCE(last_used, 0), ?5) ELSE last_used END WHERE kind = ?1 AND id = ?2",
            params![kind, id, provenance, status, now()],
        )
    });
}

/// Gives an artifact of the artifact store its row (`kind` is its envelope type, `id` its id), so
/// its use can be measured. Version and hash stay in its manifest.
pub fn track(config_dir: &Path, kind: &str, id: &str) {
    with(config_dir, |c| ensure(c, kind, id));
}

/// Drops the row of an artifact deleted from the artifact store, so nothing gone is listed.
pub fn untrack(config_dir: &Path, kind: &str, id: &str) {
    with(config_dir, |c| {
        c.execute(
            "DELETE FROM artifacts WHERE kind = ?1 AND id = ?2",
            params![kind, id],
        )
    });
}

pub fn set_status(config_dir: &Path, kind: &str, id: &str, status: &str) {
    with(config_dir, |c| {
        ensure(c, kind, id)?;
        c.execute(
            "UPDATE artifacts SET status = ?3 WHERE kind = ?1 AND id = ?2",
            params![kind, id, status],
        )
    });
}

pub fn set_critical(config_dir: &Path, kind: &str, id: &str, critical: bool) {
    with(config_dir, |c| {
        ensure(c, kind, id)?;
        c.execute(
            "UPDATE artifacts SET critical = ?3 WHERE kind = ?1 AND id = ?2",
            params![kind, id, critical],
        )
    });
}

pub(super) fn time(ms: i64) -> DateTime<Utc> {
    DateTime::from_timestamp_millis(ms).unwrap_or_default()
}

fn resolve(
    mut row: Artifact,
    mut manifest: impl FnMut(&str, &str) -> Option<Envelope>,
) -> Artifact {
    if matches!(row.kind.as_str(), "script_tool" | "skill") {
        row.version = 0;
        if let Some(envelope) = manifest(&row.kind, &row.id) {
            if let Some(head) = envelope.head_version() {
                row.version = envelope.versions.len() as i64;
                row.version_id = Some(head.id.to_string());
                row.hash = Some(head.content_hash.as_str().to_owned());
            }
        }
    }
    row
}

pub fn artifact(
    config_dir: &Path,
    kind: &str,
    id: &str,
    manifest: impl FnMut(&str, &str) -> Option<Envelope>,
) -> Option<Artifact> {
    with(config_dir, |c| {
        c.query_row(
            "SELECT kind, id, status, provenance, critical, loaded, used, created_at, last_used FROM artifacts WHERE kind = ?1 AND id = ?2",
            params![kind, id],
            row_artifact,
        )
        .optional()
    })
    .flatten()
    .map(|row| resolve(row, manifest))
}

pub(super) fn row_artifact(r: &rusqlite::Row<'_>) -> rusqlite::Result<Artifact> {
    Ok(Artifact {
        kind: r.get(0)?,
        id: r.get(1)?,
        status: r.get(2)?,
        version: 1,
        version_id: None,
        hash: None,
        provenance: r.get(3)?,
        critical: r.get(4)?,
        loaded: r.get(5)?,
        used: r.get(6)?,
        created_at: time(r.get(7)?),
        last_used: r.get::<_, Option<i64>>(8)?.map(time),
    })
}

pub fn artifacts(
    config_dir: &Path,
    kind: Option<&str>,
    mut manifest: impl FnMut(&str, &str) -> Option<Envelope>,
) -> Vec<Artifact> {
    let rows: Vec<_> = with(config_dir, |c| {
        let mut stmt = c.prepare(
            "SELECT kind, id, status, provenance, critical, loaded, used, created_at, last_used FROM artifacts WHERE ?1 IS NULL OR kind = ?1 ORDER BY kind, id",
        )?;
        let rows = stmt.query_map(params![kind], row_artifact)?;
        rows.collect()
    })
    .unwrap_or_default();
    rows.into_iter()
        .map(|row| resolve(row, &mut manifest))
        .collect()
}
