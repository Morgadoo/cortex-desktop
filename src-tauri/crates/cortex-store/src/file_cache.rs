//! Values made from files, kept until one of those files changes: what lets a chat turn reuse
//! the settings, memories, skills and canvases it parsed on the turn before.
//!
//! A cached value is checked on every use against a stamp of each file it was made from (size,
//! modification time, and on Unix the inode and change time), the same kind of check the
//! conversation index makes. One `stat` per file is the whole cost of a hit. Because the check is
//! on the files themselves, every writer is seen: this app, the terminal mode in another process,
//! sync, restoring an old version, or the user's own editor. There is nothing to invalidate by
//! hand, so no writer can be forgotten.
//!
//! Which files a value depends on is not declared by its loader: [`crate::io_stats`] records
//! every file the loader reads through [`crate::at_rest::read`] or
//! [`crate::settings_file::read_json`], a missing one included (it is cached as absent until it
//! appears). A loader that lists a folder names it, and a new or removed entry in that folder, or
//! in any folder below it, changes that folder's own stamp.

use std::any::{Any, TypeId};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::UNIX_EPOCH;

use crate::io_stats::Files;

/// What a file looked like the last time it was read: two stamps differ when it was written in
/// between, even at the same size within one clock tick (a rename gives it a new inode, and the
/// change time cannot be set back by any program).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stamp {
    len: u64,
    modified_ns: u128,
    /// Inode and change time (seconds, nanoseconds), on Unix only.
    unix: Option<(u64, i64, i64)>,
}

/// The stamp of `path`: one metadata call, no read. `None` when it does not exist.
pub fn stamp(path: &Path) -> Option<Stamp> {
    let meta = std::fs::metadata(path).ok()?;
    Some(Stamp {
        len: meta.len(),
        modified_ns: meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_nanos()),
        unix: unix_stamp(&meta),
    })
}

#[cfg(unix)]
fn unix_stamp(meta: &std::fs::Metadata) -> Option<(u64, i64, i64)> {
    use std::os::unix::fs::MetadataExt;
    Some((meta.ino(), meta.ctime(), meta.ctime_nsec()))
}

#[cfg(not(unix))]
fn unix_stamp(_: &std::fs::Metadata) -> Option<(u64, i64, i64)> {
    None
}

struct Entry {
    files: Files,
    value: Arc<dyn Any + Send + Sync>,
}

/// Values by type and key, each with the stamps of the files it was made from.
#[derive(Default)]
pub struct FileCache {
    entries: Mutex<HashMap<(TypeId, String), Entry>>,
}

impl FileCache {
    /// The value for `key`, made by `load` the first time and again whenever a file `load` read,
    /// or one of `folders` (or a folder below one), has changed since. `key` must name
    /// everything `load` depends on besides files, such as the settings folder. A load that
    /// reads no file and names no folder is not kept.
    pub fn get_or_load<T: Send + Sync + 'static>(
        &self,
        key: &str,
        folders: &[PathBuf],
        load: impl FnOnce() -> T,
    ) -> Arc<T> {
        let id = (TypeId::of::<T>(), key.to_string());
        if let Some(value) = self.fresh::<T>(&id) {
            return value;
        }
        // Folders are stamped before the load lists them, like files before they are read: a
        // change in between leaves a stamp that no longer matches, never a stale value.
        let watched = folder_stamps(folders);
        let (value, mut files) = crate::io_stats::record(load);
        files.extend(watched);
        let value = Arc::new(value);
        // A value made without reading any file came from something else (a profile not yet
        // chosen, say): nothing could tell when it goes stale, so it is not kept.
        if files.is_empty() {
            return value;
        }
        self.lock().insert(
            id,
            Entry {
                files,
                value: value.clone(),
            },
        );
        value
    }

    /// Each file directly in `dir`, by name, as `load` makes it from its path (`None` for one it
    /// cannot use, which is cached too). Only new or changed files are loaded; files that are gone
    /// are forgotten.
    pub fn dir_or_load<T: Send + Sync + 'static>(
        &self,
        dir: &Path,
        load: impl Fn(&Path) -> Option<T>,
    ) -> Vec<Arc<Option<T>>> {
        let mut paths: Vec<PathBuf> = std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.is_file())
            .collect();
        paths.sort();
        let out = paths
            .iter()
            .map(|path| self.get_or_load(&path.to_string_lossy(), &[], || load(path)))
            .collect();
        let kind = TypeId::of::<Option<T>>();
        let present: HashSet<&Path> = paths.iter().map(PathBuf::as_path).collect();
        self.lock().retain(|(t, key), _| {
            let key = Path::new(key);
            *t != kind || key.parent() != Some(dir) || present.contains(key)
        });
        out
    }

    /// The cached value for `id` when none of its files changed.
    fn fresh<T: Send + Sync + 'static>(&self, id: &(TypeId, String)) -> Option<Arc<T>> {
        let entries = self.lock();
        let entry = entries.get(id)?;
        if !entry.files.iter().all(|(path, was)| stamp(path) == *was) {
            return None;
        }
        crate::io_stats::note(&entry.files);
        entry.value.clone().downcast::<T>().ok()
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<(TypeId, String), Entry>> {
        self.entries.lock().unwrap_or_else(|p| p.into_inner())
    }
}

/// How deep below a watched folder its folders are stamped: deeper than any loader looks (a
/// skill's supporting files go five levels down).
const FOLDER_DEPTH: usize = 6;

/// The stamps of `folders` and of every folder below them, to [`FOLDER_DEPTH`] levels.
fn folder_stamps(folders: &[PathBuf]) -> Files {
    fn walk(folder: &Path, depth: usize, out: &mut Files) {
        out.push((folder.to_path_buf(), stamp(folder)));
        if depth == FOLDER_DEPTH {
            return;
        }
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            if entry.file_type().is_ok_and(|t| t.is_dir()) {
                walk(&entry.path(), depth + 1, out);
            }
        }
    }
    let mut out = Files::new();
    for folder in folders {
        walk(folder, 0, &mut out);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// A loader that reads `path` through the counted read and says how often it ran.
    fn reader<'a>(path: &'a Path, runs: &'a AtomicUsize) -> impl FnOnce() -> Option<String> + 'a {
        move || {
            runs.fetch_add(1, Ordering::SeqCst);
            crate::at_rest::read_to_string(path).ok()
        }
    }

    #[test]
    fn same_stamp_returns_the_cached_value() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.json");
        std::fs::write(&file, "one").unwrap();
        let cache = FileCache::default();
        let runs = AtomicUsize::new(0);
        let first = cache.get_or_load("a", &[], reader(&file, &runs));
        let (second, reads) =
            crate::io_stats::count(|| cache.get_or_load("a", &[], reader(&file, &runs)));
        assert_eq!(first.as_deref(), Some("one"));
        assert!(Arc::ptr_eq(&first, &second));
        assert_eq!((runs.load(Ordering::SeqCst), reads), (1, 0));
    }

    #[test]
    fn a_rewrite_is_seen_even_at_the_same_size() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.json");
        std::fs::write(&file, "one").unwrap();
        let cache = FileCache::default();
        let runs = AtomicUsize::new(0);
        cache.get_or_load("a", &[], reader(&file, &runs));
        // Written in place, as an editor that does not rename would, at once and same size.
        std::fs::write(&file, "two").unwrap();
        let after = cache.get_or_load("a", &[], reader(&file, &runs));
        assert_eq!(after.as_deref(), Some("two"));
        // And through a temporary file renamed over it, as the app's own writes are.
        crate::settings_file::write_json(&file, crate::settings_file::Storage::Plain, "x").unwrap();
        let after = cache.get_or_load("a", &[], reader(&file, &runs));
        assert_eq!(after.as_deref(), Some("\"x\""));
        assert_eq!(runs.load(Ordering::SeqCst), 3);
    }

    #[test]
    fn a_deleted_file_reads_as_absent() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.json");
        std::fs::write(&file, "one").unwrap();
        let cache = FileCache::default();
        let runs = AtomicUsize::new(0);
        cache.get_or_load("a", &[], reader(&file, &runs));
        std::fs::remove_file(&file).unwrap();
        assert_eq!(*cache.get_or_load("a", &[], reader(&file, &runs)), None);
        // Absent is cached too, until the file appears.
        assert_eq!(*cache.get_or_load("a", &[], reader(&file, &runs)), None);
        assert_eq!(runs.load(Ordering::SeqCst), 2);
        std::fs::write(&file, "back").unwrap();
        assert_eq!(
            cache.get_or_load("a", &[], reader(&file, &runs)).as_deref(),
            Some("back")
        );
    }

    #[test]
    fn a_new_child_in_a_folder_is_loaded() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("1.txt"), "one").unwrap();
        std::fs::write(dir.path().join("2.txt"), "two").unwrap();
        let cache = FileCache::default();
        let load = |p: &Path| crate::at_rest::read_to_string(p).ok();
        let texts = |v: Vec<Arc<Option<String>>>| -> Vec<String> {
            v.iter().filter_map(|t| (**t).clone()).collect()
        };
        assert_eq!(texts(cache.dir_or_load(dir.path(), load)), ["one", "two"]);
        std::fs::write(dir.path().join("3.txt"), "three").unwrap();
        // Only the new file is read.
        let (all, reads) = crate::io_stats::files_read(|| cache.dir_or_load(dir.path(), load));
        assert_eq!(texts(all), ["one", "two", "three"]);
        assert_eq!(reads, [dir.path().join("3.txt")]);
        std::fs::remove_file(dir.path().join("1.txt")).unwrap();
        assert_eq!(texts(cache.dir_or_load(dir.path(), load)), ["two", "three"]);
        assert_eq!(cache.lock().len(), 2, "a file that is gone is forgotten");
    }

    #[test]
    fn a_folder_load_sees_new_and_removed_entries() {
        let dir = tempfile::tempdir().unwrap();
        let skills = dir.path().join("skills");
        std::fs::create_dir_all(skills.join("a")).unwrap();
        let cache = FileCache::default();
        let names = || {
            let mut names: Vec<String> = std::fs::read_dir(&skills)
                .unwrap()
                .flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect();
            names.sort();
            names
        };
        let folders = [skills.clone()];
        assert_eq!(*cache.get_or_load("s", &folders, names), ["a"]);
        std::fs::create_dir(skills.join("b")).unwrap();
        assert_eq!(*cache.get_or_load("s", &folders, names), ["a", "b"]);
        // A file added inside a folder below it counts as well (a skill's own files).
        std::fs::create_dir_all(skills.join("a").join("refs")).unwrap();
        cache.get_or_load("s", &folders, names);
        std::fs::write(skills.join("a").join("refs").join("notes.md"), "x").unwrap();
        let runs = AtomicUsize::new(0);
        cache.get_or_load("s", &folders, || {
            runs.fetch_add(1, Ordering::SeqCst);
            names()
        });
        assert_eq!(runs.load(Ordering::SeqCst), 1);
        std::fs::remove_dir_all(skills.join("a")).unwrap();
        assert_eq!(*cache.get_or_load("s", &folders, names), ["b"]);
    }

    #[test]
    fn a_value_built_on_a_cached_one_depends_on_its_files() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.json");
        std::fs::write(&file, "one").unwrap();
        let cache = FileCache::default();
        let read = || crate::at_rest::read_to_string(&file).ok();
        cache.get_or_load("inner", &[], read);
        // The outer load reads nothing itself: the inner value is a hit.
        let outer = || {
            cache
                .get_or_load("inner", &[], read)
                .as_deref()
                .map(str::len)
        };
        let second = FileCache::default();
        assert_eq!(*second.get_or_load("outer", &[], outer), Some(3));
        std::fs::write(&file, "three").unwrap();
        assert_eq!(*second.get_or_load("outer", &[], outer), Some(5));
    }

    #[test]
    fn values_of_other_types_or_keys_do_not_mix() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.json");
        std::fs::write(&file, "x").unwrap();
        // Each load reads the file, so each value is kept.
        let read = |v| {
            let _ = crate::at_rest::read(&file);
            v
        };
        let cache = FileCache::default();
        assert_eq!(*cache.get_or_load("k", &[], || read(1u32)), 1);
        assert_eq!(*cache.get_or_load("k", &[], || "text"), "text");
        assert_eq!(*cache.get_or_load("other", &[], || read(2u32)), 2);
        assert_eq!(*cache.get_or_load("k", &[], || read(9u32)), 1);
    }

    #[test]
    fn a_value_that_read_no_file_is_not_kept() {
        let cache = FileCache::default();
        assert_eq!(*cache.get_or_load("k", &[], || 1u32), 1);
        assert_eq!(*cache.get_or_load("k", &[], || 2u32), 2);
    }
}
