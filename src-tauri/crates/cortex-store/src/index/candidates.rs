//! Disposable per-profile FTS5 index. Only the protected transcript cache lives on disk.

use super::{text_path, Entry};
use rusqlite::{params, Connection, Result};
use std::collections::{BTreeMap, HashSet};
use std::path::Path;
use std::thread::JoinHandle;

#[derive(Debug, Default)]
pub(super) enum Candidates {
    #[default]
    Missing,
    Building(JoinHandle<Option<Connection>>),
    Stale(JoinHandle<Option<Connection>>),
    Ready(Connection),
}

fn database() -> Result<Connection> {
    let db = Connection::open_in_memory()?;
    db.execute_batch(
        "PRAGMA temp_store=MEMORY;
         CREATE TABLE ids(id TEXT UNIQUE);
         CREATE VIRTUAL TABLE chats USING fts5(title, body, tokenize='trigram case_sensitive 1');",
    )?;
    Ok(db)
}

fn insert(db: &Connection, id: &str, title: &str, text: &str) -> Result<()> {
    let body = text.split_once('\n').map_or("", |(_, body)| body);
    db.execute("INSERT INTO ids VALUES (?)", [id])?;
    db.execute(
        "INSERT INTO chats(rowid,title,body) VALUES (?,?,?)",
        params![
            db.last_insert_rowid(),
            title.to_lowercase(),
            body.to_lowercase()
        ],
    )?;
    Ok(())
}

impl Candidates {
    pub(super) fn start(&mut self, root: &Path, entries: &BTreeMap<String, Entry>) {
        if matches!(self, Self::Stale(worker) if worker.is_finished()) {
            *self = Self::Missing;
        }
        if !matches!(self, Self::Missing) {
            return;
        }
        let rows: Vec<_> = entries
            .values()
            .filter_map(|e| {
                let s = e.summary.as_ref()?;
                Some((s.id.clone(), s.title.clone(), text_path(root, &s.id)))
            })
            .collect();
        if rows.is_empty() {
            if let Ok(db) = database() {
                *self = Self::Ready(db);
            }
            return;
        }
        if let Ok(worker) = std::thread::Builder::new()
            .name("chat-search".into())
            .spawn(move || {
                let mut db = database().ok()?;
                let tx = db.transaction().ok()?;
                for (id, title, path) in rows {
                    let text = crate::at_rest::read_to_string(path).ok()?;
                    insert(&tx, &id, &title, &text).ok()?;
                }
                tx.commit().ok()?;
                Some(db)
            })
        {
            *self = Self::Building(worker);
        }
    }

    pub(super) fn update(&mut self, id: &str, row: Option<(&str, &str)>) {
        // Never publish a snapshot taken before this write.
        let Self::Ready(db) = self else {
            // Keep at most one builder per profile during a burst of saves.
            if matches!(self, Self::Building(_)) {
                if let Self::Building(worker) = std::mem::take(self) {
                    *self = Self::Stale(worker);
                }
            }
            return;
        };
        let replace = || -> Result<()> {
            db.execute(
                "DELETE FROM chats WHERE rowid=(SELECT rowid FROM ids WHERE id=?)",
                [id],
            )?;
            db.execute("DELETE FROM ids WHERE id=?", [id])?;
            if let Some((title, text)) = row {
                insert(db, id, title, text)?;
            }
            Ok(())
        };
        if replace().is_err() {
            *self = Self::Missing;
        }
    }

    pub(super) fn matching(&mut self, terms: &[String]) -> Option<HashSet<String>> {
        if matches!(self, Self::Building(worker) if worker.is_finished()) {
            if let Self::Building(worker) = std::mem::take(self) {
                *self = Self::Ready(worker.join().ok()??);
            }
        }
        let Self::Ready(db) = self else { return None };
        // One literal trigram phrase is sufficient to narrow the scan. Verify every
        // term afterwards, including those too short for the tokenizer.
        let term = terms
            .iter()
            .filter(|t| !t.contains('\0') && t.chars().count() >= 3)
            .max_by_key(|t| t.len())?;
        let phrase = format!("\"{}\"", term.replace('"', "\"\""));
        let mut stmt = db
            .prepare("SELECT id FROM chats JOIN ids ON ids.rowid=chats.rowid WHERE chats MATCH ?")
            .ok()?;
        let rows = stmt.query_map([phrase], |row| row.get(0)).ok()?;
        rows.collect::<Result<_>>().ok()
    }
}
