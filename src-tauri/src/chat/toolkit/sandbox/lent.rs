//! What the app itself puts in a workspace for one run and takes away after it: the program, and
//! the files attached in the chat (change `goal-and-proof`).
//!
//! They are plain there, whatever the switch for encryption says, so they must not outlive the
//! run. Each run writes a record of them first and holds a lock on it: the system lets go of the
//! lock when Cortex ends, however it ends. A record that nobody holds is a run that was cut off,
//! and what it names is removed when Cortex starts and before the chat's next run.

use std::collections::{HashMap, HashSet};
use std::fs::{File, TryLockError};
use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::files::Workspace;
use crate::chat::audit::sha256;
use crate::chat::error::ChatError;
use crate::chat::store::{chat_dir, valid_id};

/// The folder of a workspace where the attached files are.
pub(in crate::chat) const ATTACHED: &str = "attachments";
/// The start of the names of a run's program; earlier versions left `.cell.py` and `.cell.env`.
const PROGRAM: &str = ".cell";

/// The files attached in a chat, for its programs: the name in [`ATTACHED`] and the text.
#[derive(Debug, Default)]
pub(in crate::chat) struct Attachments {
    pub files: Vec<(String, String)>,
    /// The names of those that are not given.
    pub left_out: Vec<String>,
}

/// What a run put in the workspace. The names of attached files are the person's, so the record,
/// which is not encrypted either, only has their hashes.
#[derive(Default, Serialize, Deserialize)]
struct Record {
    program: String,
    attached: Vec<String>,
}

/// The records of the runs of all chats, in `chat/sandbox-runs/`.
struct Records(PathBuf);

/// The other runs of a chat.
#[derive(Default)]
struct Others {
    /// What the runs that go on hold.
    programs: HashSet<String>,
    attached: HashSet<String>,
    /// The records that nobody holds, and what they name.
    ended: Vec<PathBuf>,
    left: HashSet<String>,
    /// Some record cannot be read or locked, so nothing says what is still in use.
    unknown: bool,
}

impl Records {
    fn of(config_dir: &Path) -> Self {
        Self(chat_dir(config_dir).join("sandbox-runs"))
    }

    /// Keeps other runs, in this process and in others, from changing the records or what they
    /// name, until it is dropped. Never held across a wait.
    fn turn(&self) -> std::io::Result<File> {
        std::fs::create_dir_all(&self.0)?;
        let lock = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(self.0.join("lock"))?;
        lock.lock()?;
        Ok(lock)
    }

    /// Each record: its chat and where it is.
    fn all(&self) -> Vec<(String, PathBuf)> {
        let entries = std::fs::read_dir(&self.0).into_iter().flatten().flatten();
        entries
            .filter_map(|entry| {
                let name = entry.file_name().into_string().ok()?;
                let chat = name.strip_suffix(".json")?.split_once('.')?.0;
                Some((chat.to_string(), entry.path()))
            })
            .collect()
    }

    fn others(&self, chat: &str) -> Others {
        let mut others = Others::default();
        for (_, path) in self.all().into_iter().filter(|(of, _)| of == chat) {
            let Ok(mut file) = File::open(&path) else {
                others.unknown = true;
                continue;
            };
            let ended = match file.try_lock_shared() {
                Ok(()) => true,
                Err(TryLockError::WouldBlock) => false,
                Err(TryLockError::Error(_)) => {
                    others.unknown = true;
                    continue;
                }
            };
            let mut text = String::new();
            let read = file.read_to_string(&mut text).is_ok();
            let record: Option<Record> = serde_json::from_str(&text).ok();
            match (ended, record.filter(|_| read)) {
                (true, record) => {
                    // Cut off while it was written: nothing was put there yet.
                    others.left.extend(record.unwrap_or_default().attached);
                    others.ended.push(path);
                }
                (false, Some(record)) => {
                    others.programs.insert(record.program);
                    others.attached.extend(record.attached);
                }
                (false, None) => others.unknown = true,
            }
        }
        others
    }

    /// Removes what runs that were cut off left in the workspace of `chat`; what the runs that go
    /// on hold there.
    fn clear(&self, files: &Workspace, chat: &str) -> Others {
        let others = self.others(chat);
        if others.unknown {
            return others;
        }
        for name in files.names("") {
            if name.starts_with(PROGRAM) && !others.programs.contains(&name) {
                let _ = files.remove(&name);
            }
        }
        remove_attached(files, &others.left, &others.attached);
        for record in &others.ended {
            let _ = std::fs::remove_file(record);
        }
        others
    }
}

/// Removes the attached files whose hash is in `these` and not in `except`, and their folder when
/// nothing is left in it.
fn remove_attached(files: &Workspace, these: &HashSet<String>, except: &HashSet<String>) {
    if these.is_empty() {
        return;
    }
    for name in files.names(ATTACHED) {
        let hash = sha256(&name);
        if these.contains(&hash) && !except.contains(&hash) {
            let _ = files.remove_and_tidy(&format!("{ATTACHED}/{name}"));
        }
    }
}

/// What a run has in the workspace for as long as it lives. All of it goes with this, however the
/// run ends.
pub(super) struct Lent {
    files: Workspace,
    records: Records,
    path: PathBuf,
    /// The lock on the record, held until the run ends.
    held: Option<File>,
    record: Record,
    /// The names of the attached files that are there.
    pub attached: Vec<String>,
    /// Those that are not: a file of the program's has the name, or there was no room.
    pub left_out: Vec<String>,
}

impl Lent {
    /// Puts `code` and the `attached` files in the workspace of `chat`.
    pub(super) fn put(
        config_dir: &Path,
        chat: &str,
        run_id: &str,
        ext: &str,
        code: &str,
        attached: &Attachments,
    ) -> Result<Self, ChatError> {
        let files = Workspace::open(config_dir, chat)?;
        let records = Records::of(config_dir);
        let turn = records.turn().map_err(ChatError::internal)?;
        let others = records.clear(&files, chat);
        // A file that a program made stays as it is.
        let made: HashSet<String> = files.names(ATTACHED).into_iter().collect();
        let mut lent = Self {
            path: records.0.join(format!("{chat}.{run_id}.json")),
            files,
            records,
            held: None,
            record: Record {
                program: format!("{PROGRAM}-{run_id}.{ext}"),
                attached: Vec::new(),
            },
            attached: Vec::new(),
            left_out: attached.left_out.clone(),
        };
        let mut waiting = Vec::new();
        for (name, text) in &attached.files {
            let hash = sha256(name);
            let there = made.contains(name);
            if there && !others.attached.contains(&hash) {
                lent.left_out.push(name.clone());
                continue;
            }
            lent.record.attached.push(hash);
            lent.attached.push(name.clone());
            if !there {
                waiting.push((name, text));
            }
        }
        let put = lent.write(code, &waiting);
        // Before `lent` can be dropped, which takes its turn too.
        drop(turn);
        put?;
        Ok(lent)
    }

    fn write(&mut self, code: &str, waiting: &[(&String, &String)]) -> Result<(), ChatError> {
        let mut record = File::options()
            .create_new(true)
            .write(true)
            .open(&self.path)
            .map_err(ChatError::internal)?;
        // Where the system has no such lock, what is left stays: nothing says who is using it.
        let _ = record.lock();
        let text = serde_json::to_vec(&self.record).map_err(ChatError::internal)?;
        record.write_all(&text).map_err(ChatError::internal)?;
        self.held = Some(record);
        self.files.save(&self.record.program, code.as_bytes())?;
        for (name, text) in waiting {
            if self
                .files
                .lend(&format!("{ATTACHED}/{name}"), text.as_bytes())
                .is_err()
            {
                // The program works without it, and is told.
                self.attached.retain(|there| there != *name);
                self.left_out.push((*name).clone());
            }
        }
        Ok(())
    }

    /// The program's name in the workspace.
    pub(super) fn program(&self) -> &str {
        &self.record.program
    }

    /// The files of the workspace without the attached ones, which the program did not make.
    pub(super) fn not_attached<T>(&self, mut files: HashMap<String, T>) -> HashMap<String, T> {
        files.retain(|path, _| {
            !attached_name(path).is_some_and(|name| self.attached.iter().any(|there| there == name))
        });
        files
    }

    /// Adds to a run's report the attached files that were there and those that were not.
    pub(super) fn tell(&self, report: &mut Value) {
        if !self.attached.is_empty() {
            report[ATTACHED] = json!(self.attached);
        }
        if !self.left_out.is_empty() {
            report["attachments_not_given"] = json!(self.left_out);
        }
    }
}

impl Drop for Lent {
    fn drop(&mut self) {
        let turn = self.records.turn();
        self.held = None;
        let _ = std::fs::remove_file(&self.path);
        let _ = self.files.remove(&self.record.program);
        let chat = self.path.file_name().and_then(|name| name.to_str());
        let chat = chat.and_then(|name| name.split('.').next());
        let others = self.records.others(chat.unwrap_or_default());
        if !others.unknown {
            let mine = self.record.attached.iter().cloned().collect();
            remove_attached(&self.files, &mine, &others.attached);
        }
        drop(turn);
    }
}

fn attached_name(path: &str) -> Option<&str> {
    path.strip_prefix(ATTACHED)?.strip_prefix('/')
}

/// Which files of the workspace of `chat` are the attached ones of a run that goes on, or that was
/// cut off: they are not what the chat made.
pub(in crate::chat) fn attached_in(config_dir: &Path, chat: &str) -> impl Fn(&str) -> bool {
    let others = Records::of(config_dir).others(chat);
    move |path| {
        attached_name(path).is_some_and(|name| {
            let hash = sha256(name);
            others.attached.contains(&hash) || others.left.contains(&hash)
        })
    }
}

/// Removes what the runs of an app that was killed left in the workspaces. For when Cortex
/// starts; what another Cortex is running now stays.
pub(crate) fn clear_what_was_left(config_dir: &Path) {
    let workspaces = chat_dir(config_dir).join("sandbox");
    let records = Records::of(config_dir);
    let mut chats: HashSet<String> = records.all().into_iter().map(|(chat, _)| chat).collect();
    let folders = std::fs::read_dir(&workspaces);
    for entry in folders.into_iter().flatten().flatten() {
        let holds_program = std::fs::read_dir(entry.path())
            .into_iter()
            .flatten()
            .flatten()
            .any(|file| file.file_name().to_string_lossy().starts_with(PROGRAM));
        if let (true, Ok(chat)) = (holds_program, entry.file_name().into_string()) {
            chats.insert(chat);
        }
    }
    chats.retain(|chat| valid_id(chat));
    if chats.is_empty() {
        return;
    }
    let Ok(_turn) = records.turn() else {
        return;
    };
    for chat in chats {
        if workspaces.join(&chat).is_dir() {
            if let Ok(files) = Workspace::open(config_dir, &chat) {
                records.clear(&files, &chat);
                continue;
            }
        }
        // The chat's folder is gone, and with it what the record names.
        for record in records.others(&chat).ended {
            let _ = std::fs::remove_file(record);
        }
    }
}

#[cfg(test)]
mod tests;
