//! What a run had and used (skills, tools, facts, pages), and the feedback it got.

use super::*;

/// The artifact registry's row for something the assistant can use or change.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Artifact {
    pub kind: String,
    pub id: String,
    /// `candidate`, `active`, `deprecated` or `archived`.
    pub status: String,
    pub version: i64,
    #[serde(default)]
    pub version_id: Option<String>,
    pub hash: Option<String>,
    /// Who made it: `user`, or the conversation the assistant made it in.
    pub provenance: Option<String>,
    /// Never pruned for disuse, however rarely it is used.
    pub critical: bool,
    pub loaded: i64,
    pub used: i64,
    pub created_at: DateTime<Utc>,
    pub last_used: Option<DateTime<Utc>>,
}

pub(super) fn ensure(c: &Connection, kind: &str, id: &str) -> rusqlite::Result<usize> {
    c.execute(
        "INSERT OR IGNORE INTO artifacts (kind, id, created_at) VALUES (?1, ?2, ?3)",
        params![kind, id, now()],
    )
}

/// Records that an artifact was put in front of the model (a skill listed, a page included).
pub fn loaded(config_dir: &Path, kind: &str, ids: &[String]) {
    with(config_dir, |c| {
        for id in ids {
            ensure(c, kind, id)?;
            c.execute(
                "UPDATE artifacts SET loaded = loaded + 1 WHERE kind = ?1 AND id = ?2",
                params![kind, id],
            )?;
        }
        Ok(())
    });
}

/// Records that an artifact was used (a tool called, a skill opened).
pub fn used(config_dir: &Path, kind: &str, id: &str) {
    with(config_dir, |c| count_use(c, kind, id, now()));
}

pub(super) fn count_use(c: &Connection, kind: &str, id: &str, at: i64) -> rusqlite::Result<usize> {
    ensure(c, kind, id)?;
    c.execute(
        "UPDATE artifacts SET used = used + 1, last_used = MAX(COALESCE(last_used, 0), ?3) WHERE kind = ?1 AND id = ?2",
        params![kind, id, at],
    )
}

/// The user's rating of an answer: 1 good, -1 bad, 0 withdrawn. Kept per answer, so changing a
/// rating replaces it.
pub fn feedback(
    config_dir: &Path,
    conversation: &str,
    message: usize,
    rating: i64,
    model: Option<&str>,
    agent: Option<&str>,
) {
    with(config_dir, |c| {
        if rating == 0 {
            c.execute(
                "DELETE FROM feedback WHERE conversation = ?1 AND message = ?2",
                params![conversation, message as i64],
            )
        } else {
            c.execute(
                "INSERT OR REPLACE INTO feedback (conversation, message, rating, model, agent, at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![conversation, message as i64, rating, model, agent, now()],
            )
        }
    });
}

/// Why the user rated an answer as they did: the strongest signal, an expert's judgement with its
/// reason. Kept beside the rating; an answer without a rating gets none.
pub fn feedback_reason(config_dir: &Path, conversation: &str, message: usize, reason: &str) {
    with(config_dir, |c| {
        c.execute(
            "UPDATE feedback SET reason = ?3 WHERE conversation = ?1 AND message = ?2",
            params![
                conversation,
                message as i64,
                Some(reason.trim()).filter(|r| !r.is_empty())
            ],
        )
    });
}

/// Clears the reasons given in one chat, or in all, from the database and its log. The ratings stay.
/// What fails is left for the next time.
pub fn clear_reasons(config_dir: &Path, conversation: Option<&str>) {
    let some = "feedback WHERE reason IS NOT NULL AND conversation = ifnull(?1, conversation)";
    let clear = |c: &Connection| {
        // Without the id, an earlier version may have left the words of a withdrawn rating.
        let find = format!("SELECT EXISTS (SELECT 1 FROM {some}) OR (SELECT application_id = 0 FROM pragma_application_id)");
        if c.query_row(&find, [conversation], |r| r.get(0))? {
            c.execute_batch("VACUUM; PRAGMA application_id = 1;")?;
            let update = some.replace("WHERE", "SET reason = NULL WHERE");
            c.execute(&format!("UPDATE {update}"), [conversation])?;
        }
        c.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))
    };
    with(config_dir, |c| {
        // The start waits for this.
        c.busy_timeout(std::time::Duration::from_millis(250))?;
        let cleared = clear(c);
        c.busy_timeout(std::time::Duration::from_secs(5))?;
        cleared
    });
}

/// The reasons given with ratings since `since`: (conversation, message, rating, reason).
pub fn rating_reasons(config_dir: &Path, since: DateTime<Utc>) -> Vec<(String, i64, i64, String)> {
    with(config_dir, |c| {
        let mut stmt = c.prepare(
            "SELECT conversation, message, rating, reason FROM feedback WHERE at >= ?1 AND reason IS NOT NULL ORDER BY at",
        )?;
        let rows = stmt
            .query_map(params![since.timestamp_millis()], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
            })?
            .collect::<rusqlite::Result<Vec<_>>>();
        rows
    })
    .unwrap_or_default()
}

/// What one run had in front of it, recorded together: each `(kind, id, counted)` is attributed
/// to `run` as present, and those `counted` are also [`loaded`] once more. One transaction, so
/// one write to disk instead of one per item: a turn offers dozens of tools, skills and facts,
/// and it waits for this before it asks the model.
pub fn in_front(config_dir: &Path, run: &str, items: &[(&str, &str, bool)]) {
    with(config_dir, |c| {
        let tx = c.unchecked_transaction()?;
        for (kind, id, counted) in items {
            if *counted {
                ensure(&tx, kind, id)?;
                tx.prepare_cached(
                    "UPDATE artifacts SET loaded = loaded + 1 WHERE kind = ?1 AND id = ?2",
                )?
                .execute(params![kind, id])?;
            }
            tx.prepare_cached(
                "INSERT INTO run_artifacts (run, kind, id, used) VALUES (?1, ?2, ?3, 0) ON CONFLICT (run, kind, id) DO NOTHING",
            )?
            .execute(params![run, kind, id])?;
        }
        tx.commit()
    });
}

/// Attribution: records that an artifact was put in front of the model in `run` (`used` false)
/// or used in it (`used` true). A use also counts as having been there.
pub fn attribute(config_dir: &Path, run: &str, kind: &str, id: &str, used: bool) {
    with(config_dir, |c| attributed(c, run, kind, id, used));
}

pub(super) fn attributed(
    c: &Connection,
    run: &str,
    kind: &str,
    id: &str,
    used: bool,
) -> rusqlite::Result<usize> {
    c.execute(
        "INSERT INTO run_artifacts (run, kind, id, used) VALUES (?1, ?2, ?3, ?4) ON CONFLICT (run, kind, id) DO UPDATE SET used = MAX(used, excluded.used)",
        params![run, kind, id, used],
    )
}
