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
use crate::support::folder::Folder;
use crate::tools::allowed_folder::AllowedFolder;

/// Under the settings folder.
pub(crate) const ROOT: &str = "chat/restore-points";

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
    pub(super) fn open(config_dir: &Path, folder: &AllowedFolder) -> io::Result<Self> {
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
    pub(super) fn all(config_dir: &Path) -> io::Result<Vec<Self>> {
        let root = config_dir.join(ROOT);
        let folders = match std::fs::read_dir(&root) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            other => other?,
        };
        let mut all = Vec::new();
        for entry in folders {
            let dir = entry?.path();
            let folder = match at_rest::read(dir.join("folder.json")) {
                Ok(folder) => match serde_json::from_slice(&folder) {
                    Ok(folder) => folder,
                    // One damaged folder does not stop the others.
                    Err(e) => {
                        log::warn!("the restore points of a folder cannot be read: {e}");
                        continue;
                    }
                },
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
    pub(super) fn hold(&self, stopped: &dyn Fn() -> bool) -> io::Result<Option<Held>> {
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

    /// Waits until all that was written is on the disk: at once, which costs far less than one by
    /// one. Copies are flushed before a record names them.
    pub(super) fn flush(&self) -> io::Result<()> {
        #[cfg(target_os = "linux")]
        rustix::fs::syncfs(File::open(&self.dir)?)?;
        Ok(())
    }

    /// Where the settings folder is inside `folder`, if it is.
    pub(super) fn data_in(&self, folder: &Folder) -> Option<PathBuf> {
        let data = self.dir.ancestors().nth(3)?.canonicalize().ok()?;
        Some(data.strip_prefix(folder.path()).ok()?.to_path_buf())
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

    /// Every record, the oldest first, without those that are damaged: nothing is put back from
    /// them, and they do not stop the others.
    pub(super) fn records(&self) -> io::Result<Vec<Record>> {
        let mut records = Vec::new();
        for (_, dir) in self.numbered()? {
            match Record::load(&dir) {
                Ok(record) => records.extend(record),
                Err(e) if is_damaged(&e) => log::warn!("a restore point is damaged: {e}"),
                Err(e) => return Err(e),
            }
        }
        Ok(records)
    }

    pub(super) fn begin(&self, head: Head) -> io::Result<Record> {
        let last = self.numbered()?.last().map_or(0, |(n, _)| *n);
        Record::begin(&self.points(), last + 1, head)
    }

    /// The states of the last picture; none when it cannot be read, which only costs time.
    pub(super) fn known(&self) -> Known {
        at_rest::read(self.dir.join("now.json"))
            .ok()
            .and_then(|now| serde_json::from_slice(&now).ok())
            .unwrap_or_default()
    }

    pub(super) fn know(&self, now: &Known) -> io::Result<()> {
        publish(
            &self.dir.join("now.json"),
            &serde_json::to_vec(now)?,
            Existing::Replaced,
        )
    }

    /// Removes the records that `goes` names, and the copies nobody needs then: all of them when no
    /// record is left. The caller holds the records. How many went.
    pub(super) fn remove(&self, goes: impl Fn(&Record) -> bool) -> io::Result<usize> {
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
        self.remove_unused_by(&stay)?;
        Ok(count)
    }

    /// Removes the copies that no record needs, such as those of a picture that was stopped. The
    /// caller holds the records.
    pub(super) fn remove_unused(&self) -> io::Result<()> {
        self.remove_unused_by(&self.records()?)
    }

    fn remove_unused_by(&self, records: &[Record]) -> io::Result<()> {
        let known = self.known();
        let mut used: HashSet<&str> = records.iter().flat_map(Record::copies).collect();
        used.extend(known.values().flat_map(copies_of));
        self.objects.remove_unused(&used)?;
        Ok(())
    }

    /// Removes all of a folder that has no record, for who is not about to write one. The caller
    /// holds the records.
    pub(super) fn remove_empty(&self) -> io::Result<()> {
        match self.numbered()?.is_empty() {
            true => std::fs::remove_dir_all(&self.dir),
            false => Ok(()),
        }
    }

    /// Removes what is too old, what is more than a chat keeps, and what is damaged.
    pub(super) fn prune(&self, keeping: &Keeping, now: DateTime<Utc>) -> io::Result<usize> {
        let old = now - Duration::days(keeping.days);
        let records = self.records()?;
        for (n, dir) in self.numbered()? {
            if !records.iter().any(|record| record.n == n) {
                std::fs::remove_dir_all(dir)?;
            }
        }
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

/// Whether what was read makes no sense, and not that it could not be read now.
fn is_damaged(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::InvalidData | io::ErrorKind::UnexpectedEof
    )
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

/// Whether `needed` fits on the disk of the person's folder at `dir`.
pub(super) fn fits(dir: &Path, needed: u64, keeping: &Keeping) -> bool {
    needed == 0 || free(dir).saturating_sub(keeping.free) >= needed
}

/// What is free for the person on the disk of `dir`; unknown is no limit.
fn free(dir: &Path) -> u64 {
    #[cfg(unix)]
    {
        rustix::fs::statvfs(dir)
            .map_or(u64::MAX, |disk| disk.f_bavail.saturating_mul(disk.f_frsize))
    }
    #[cfg(not(unix))]
    {
        let _ = dir;
        u64::MAX
    }
}

/// How much more may be kept now, after removing the oldest records where `needed` does not fit.
/// The caller holds the records of `mine`, of which those before `needs` go too.
pub(super) fn make_room(
    config_dir: &Path,
    mine: &Store,
    keeping: &Keeping,
    needed: u64,
    needs: u32,
) -> io::Result<u64> {
    loop {
        let room = keeping
            .bytes
            .saturating_sub(size(config_dir))
            .min(free(config_dir).saturating_sub(keeping.free));
        if room >= needed || !remove_oldest(config_dir, mine, needs)? {
            return Ok(room);
        }
    }
}

/// Removes the oldest record of any folder; `false` when there is none to remove.
fn remove_oldest(config_dir: &Path, mine: &Store, needs: u32) -> io::Result<bool> {
    let now = Utc::now();
    let mut oldest: Option<(DateTime<Utc>, u32, Store, Option<Held>)> = None;
    for store in Store::all(config_dir)? {
        let is_mine = store.dir == mine.dir;
        let held = if is_mine {
            None
        } else {
            match store.hold(&|| true)? {
                Some(held) => Some(held),
                // Someone works with it.
                None => continue,
            }
        };
        let mut records = store.records()?.into_iter();
        let first = records.find(|r| !may_run(r, now) && !(is_mine && r.n >= needs));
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
