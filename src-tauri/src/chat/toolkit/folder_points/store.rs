//! The records and copies of one folder in Cortex's data folder, and how long they stay.
//!
//! `chat/restore-points/<folder>/` holds `folder.json` (which folder it is), `now.json` (the last
//! picture, so that the next one reads only what differs), `objects/` and one folder per record in
//! `points/`.

use std::collections::{BTreeMap, HashSet};
use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Duration, Utc};

use super::objects::{make_private, publish, Existing, Names, Objects};
use super::place::Place;
use super::record::{copies_of, Head, Record};
use super::state::State;
use crate::chat::at_rest;
use crate::tools::allowed_folder::AllowedFolder;

/// Under the settings folder.
const ROOT: &str = "chat/restore-points";

/// How long records stay, and how much they may take.
#[derive(Debug, Clone, Copy)]
pub(super) struct Keeping {
    /// Records of one chat in one folder.
    pub per_chat: usize,
    pub days: i64,
    /// Of all folders together, on the disk.
    pub bytes: u64,
    /// Never leaves less than this free on the disk.
    pub free: u64,
}

pub(super) struct Store {
    dir: PathBuf,
    pub folder: AllowedFolder,
    pub objects: Objects,
}

/// Nobody else changes this folder's records while it is kept, another window's app included.
#[must_use = "the records are let go as soon as this drops"]
pub(super) struct Held(#[allow(dead_code)] File);

pub(super) type Known = BTreeMap<Place, State>;

impl Store {
    /// The records of `folder`; made when there are none.
    pub fn open(config_dir: &Path, folder: &AllowedFolder) -> io::Result<Self> {
        let root = config_dir.join(ROOT);
        let names = Names::open(&root.join("names.key"))?;
        let id = names.name(folder.path.as_os_str().as_encoded_bytes())?;
        let dir = root.join(id);
        make_private(&dir)?;
        publish(
            &dir.join("folder.json"),
            &serde_json::to_vec(folder)?,
            Existing::Replaced,
        )?;
        Ok(Self::at(dir, folder.clone(), names))
    }

    fn at(dir: PathBuf, folder: AllowedFolder, names: Names) -> Self {
        Self {
            objects: Objects::new(dir.join("objects"), names),
            dir,
            folder,
        }
    }

    /// Of every folder that has records.
    pub fn all(config_dir: &Path) -> io::Result<Vec<Self>> {
        let root = config_dir.join(ROOT);
        let folders = match std::fs::read_dir(&root) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            other => other?,
        };
        let mut all = Vec::new();
        for entry in folders {
            let dir = entry?.path();
            let folder = match at_rest::read(dir.join("folder.json")) {
                Ok(folder) => serde_json::from_slice(&folder)?,
                // The key beside them, or one that is being made or removed.
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
                    ) =>
                {
                    continue
                }
                Err(e) => return Err(e),
            };
            let names = Names::open(&root.join("names.key"))?;
            all.push(Self::at(dir, folder, names));
        }
        Ok(all)
    }

    /// Waits until no one else changes the records; `None` when `stopped` says so first.
    pub fn hold(&self, stopped: &dyn Fn() -> bool) -> io::Result<Option<Held>> {
        loop {
            // The folder itself, because the files in it are replaced when they are sealed.
            let dir = File::open(&self.dir)?;
            match dir.try_lock() {
                Ok(()) => return Ok(Some(Held(dir))),
                Err(std::fs::TryLockError::Error(e)) => return Err(e),
                Err(std::fs::TryLockError::WouldBlock) if stopped() => return Ok(None),
                Err(std::fs::TryLockError::WouldBlock) => {
                    std::thread::sleep(std::time::Duration::from_millis(50));
                }
            }
        }
    }

    /// Waits until the copies are on the disk, before a record says that they are kept: all at once,
    /// which costs far less than one by one.
    pub fn flush(&self) {
        #[cfg(target_os = "linux")]
        if let Err(e) = File::open(&self.dir).and_then(|dir| Ok(rustix::fs::syncfs(dir)?)) {
            log::warn!("the copies of a restore point were not flushed: {e}");
        }
    }

    fn points(&self) -> PathBuf {
        self.dir.join("points")
    }

    /// The folders of the records, the oldest first.
    fn numbered(&self) -> io::Result<Vec<(u32, PathBuf)>> {
        let entries = match std::fs::read_dir(self.points()) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            other => other?,
        };
        let mut found = Vec::new();
        for entry in entries {
            let path = entry?.path();
            let n = path.file_name().and_then(|n| n.to_str()?.parse().ok());
            found.extend(n.map(|n| (n, path)));
        }
        found.sort_unstable();
        Ok(found)
    }

    /// Every record, the oldest first.
    pub fn records(&self) -> io::Result<Vec<Record>> {
        let mut records = Vec::new();
        for (_, dir) in self.numbered()? {
            records.extend(Record::load(&dir)?);
        }
        Ok(records)
    }

    pub fn begin(&self, head: Head) -> io::Result<Record> {
        let last = self.numbered()?.last().map_or(0, |(n, _)| *n);
        Record::begin(&self.points(), last + 1, head)
    }

    /// The states of the last picture; none when it cannot be read, which only costs time.
    pub fn known(&self) -> Known {
        at_rest::read(self.dir.join("now.json"))
            .ok()
            .and_then(|now| serde_json::from_slice(&now).ok())
            .unwrap_or_default()
    }

    pub fn know(&self, now: &Known) -> io::Result<()> {
        publish(
            &self.dir.join("now.json"),
            &serde_json::to_vec(now)?,
            Existing::Replaced,
        )
    }

    /// Removes the records that `goes` names, and the copies nobody needs then: all of them when no
    /// record is left. The caller holds the records. How many went.
    pub fn remove(&self, goes: impl Fn(&Record) -> bool) -> io::Result<usize> {
        // One that cannot be read stops this: the copies it needs are not known.
        let (gone, stay): (Vec<_>, Vec<_>) = self.records()?.into_iter().partition(goes);
        let count = gone.len();
        if count == 0 {
            return Ok(0);
        }
        for record in gone {
            record.remove()?;
        }
        if stay.is_empty() {
            match std::fs::remove_file(self.dir.join("now.json")) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
                _ => {}
            }
        }
        let known = self.known();
        let mut used: HashSet<&str> = stay.iter().flat_map(Record::copies).collect();
        used.extend(known.values().flat_map(copies_of));
        self.objects.remove_unused(&used)?;
        Ok(count)
    }

    /// Removes all of a folder that has no record, for who is not about to write one. The caller
    /// holds the records.
    pub fn remove_empty(&self) -> io::Result<()> {
        match self.numbered()?.is_empty() {
            true => std::fs::remove_dir_all(&self.dir),
            false => Ok(()),
        }
    }

    /// Removes what is too old, and what is more than a chat keeps.
    pub fn prune(&self, keeping: &Keeping, now: DateTime<Utc>) -> io::Result<usize> {
        let old = now - Duration::days(keeping.days);
        let records = self.records()?;
        let mut goes = HashSet::new();
        let mut of_chat = BTreeMap::<&str, usize>::new();
        for record in records.iter().rev() {
            let count = of_chat.entry(&record.head.chat).or_default();
            *count += 1;
            if *count > keeping.per_chat || record.head.at < old {
                goes.insert(record.n);
            }
        }
        goes.retain(|n| records.iter().any(|r| r.n == *n && !may_run(r, now)));
        self.remove(|record| goes.contains(&record.n))
    }
}

/// Whether a record may be of a request that still runs.
fn may_run(record: &Record, now: DateTime<Utc>) -> bool {
    record.ended.is_none() && now - record.head.at < Duration::days(1)
}

/// What the records and copies of every folder take.
pub(super) fn size(config_dir: &Path) -> u64 {
    walkdir::WalkDir::new(config_dir.join(ROOT))
        .into_iter()
        .filter_map(Result::ok)
        .filter_map(|entry| entry.metadata().ok())
        .filter(std::fs::Metadata::is_file)
        .map(|meta| meta.len())
        .sum()
}

/// What is free for the person on the disk of `dir`; unknown is no limit.
fn free(dir: &Path) -> u64 {
    #[cfg(unix)]
    {
        rustix::fs::statvfs(dir).map_or(u64::MAX, |disk| disk.f_bavail.saturating_mul(disk.f_frsize))
    }
    #[cfg(not(unix))]
    {
        let _ = dir;
        u64::MAX
    }
}

/// How much more may be kept now, after removing the oldest records where `needed` does not fit.
/// The caller holds the records of `mine`, whose own oldest go too.
pub(super) fn make_room(
    config_dir: &Path,
    mine: &Store,
    keeping: &Keeping,
    needed: u64,
    now: DateTime<Utc>,
) -> io::Result<u64> {
    loop {
        let room = keeping
            .bytes
            .saturating_sub(size(config_dir))
            .min(free(config_dir).saturating_sub(keeping.free));
        if room >= needed || !remove_oldest(config_dir, mine, now)? {
            return Ok(room);
        }
    }
}

/// Removes the oldest record of any folder; `false` when there is none to remove.
fn remove_oldest(config_dir: &Path, mine: &Store, now: DateTime<Utc>) -> io::Result<bool> {
    let mut oldest: Option<(DateTime<Utc>, u32, Store, Option<Held>)> = None;
    for store in Store::all(config_dir)? {
        let held = if store.dir == mine.dir {
            None
        } else {
            match store.hold(&|| true)? {
                Some(held) => Some(held),
                // Someone works with it.
                None => continue,
            }
        };
        let first = store.records()?.into_iter().find(|r| !may_run(r, now));
        if let Some(first) = first {
            if oldest.as_ref().is_none_or(|(at, ..)| first.head.at < *at) {
                oldest = Some((first.head.at, first.n, store, held));
            }
        }
    }
    let Some((_, n, store, _held)) = oldest else {
        return Ok(false);
    };
    let removed = store.remove(|record| record.n == n)? > 0;
    if store.dir != mine.dir {
        store.remove_empty()?;
    }
    Ok(removed)
}
