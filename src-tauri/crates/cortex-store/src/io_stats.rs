//! A count of the files the calling thread reads from disk, for measuring how much a piece of
//! work reads (see `docs/performance.md`). [`crate::at_rest::read`] and the plain branch of
//! [`crate::settings_file::read_json`] add to it, which covers nearly every read of the settings
//! folder. Each attempt counts, a missing file included: it is still a trip to the disk. Folder
//! listings and `stat` calls do not count; they are what a cache may still do.
//!
//! The count is per thread, so work on other threads (another turn, a parallel test) never adds
//! to it. Work that hops threads in the middle is not counted whole: measure synchronous spans.
//!
//! The same hook also tells [`crate::file_cache`] which files a loader read: while [`record`]
//! runs, each read is noted with the file's stamp taken before the read, so a write that lands
//! between the stamp and the read makes the cached value look stale rather than fresh.

use std::cell::RefCell;
use std::path::{Path, PathBuf};

use crate::file_cache::{stamp, Stamp};

/// Files read, each with its stamp from just before the read (`None`: it did not exist).
pub(crate) type Files = Vec<(PathBuf, Option<Stamp>)>;

/// One file in a recording, and whether it was read (rather than only noted).
type Recorded = (PathBuf, Option<Stamp>, bool);

/// This thread's reads: how many, and the files of each recording in progress.
struct Reads {
    count: u64,
    /// One list per nested [`record`], each file marked read (or only noted); empty (and free)
    /// when nothing records.
    recording: Vec<Vec<Recorded>>,
}

thread_local! {
    // Process-wide: this thread's reads, for measurement and for the file cache to learn what a
    // loader read; it holds no state the app depends on between calls, and a thread-local
    // cannot be shared with the code that reads files by path.
    static READS: RefCell<Reads> = const {
        RefCell::new(Reads { count: 0, recording: Vec::new() })
    };
}

/// Adds one read of `path` to this thread's count, and to every recording in progress.
pub(crate) fn add_read(path: &Path) {
    READS.with(|r| {
        let mut r = r.borrow_mut();
        r.count = r.count.wrapping_add(1);
        if !r.recording.is_empty() {
            let stamped = (path.to_path_buf(), stamp(path), true);
            for frame in r.recording.iter_mut() {
                frame.push(stamped.clone());
            }
        }
    });
}

/// Adds files a cached value was made from to every recording in progress, so a load that uses
/// a cached value still depends on the files behind it.
pub(crate) fn note(files: &[(PathBuf, Option<Stamp>)]) {
    READS.with(|r| {
        for frame in r.borrow_mut().recording.iter_mut() {
            frame.extend(files.iter().map(|(p, s)| (p.clone(), *s, false)));
        }
    });
}

/// Runs `f` and returns its result with the files this thread read while it ran, and those of
/// the cached values it used.
pub(crate) fn record<R>(f: impl FnOnce() -> R) -> (R, Files) {
    let (out, files) = recorded(f);
    (out, files.into_iter().map(|(p, s, _)| (p, s)).collect())
}

fn recorded<R>(f: impl FnOnce() -> R) -> (R, Vec<Recorded>) {
    READS.with(|r| r.borrow_mut().recording.push(Vec::new()));
    // Popped even when `f` panics, so a later recording on this thread starts clean.
    struct Pop;
    impl Drop for Pop {
        fn drop(&mut self) {
            READS.with(|r| r.borrow_mut().recording.pop());
        }
    }
    let pop = Pop;
    let out = f();
    let files = READS.with(|r| r.borrow_mut().recording.last_mut().map(std::mem::take));
    drop(pop);
    (out, files.unwrap_or_default())
}

/// Runs `f` and returns its result with the paths this thread read while it ran, in order: what
/// a test names when a count is not what it expected.
pub fn files_read<R>(f: impl FnOnce() -> R) -> (R, Vec<PathBuf>) {
    let (out, files) = recorded(f);
    let read = files.into_iter().filter(|(_, _, read)| *read);
    (out, read.map(|(path, _, _)| path).collect())
}

/// Runs `f` and returns its result with the number of files this thread read while it ran.
pub fn count<R>(f: impl FnOnce() -> R) -> (R, u64) {
    let total = || READS.with(|r| r.borrow().count);
    let before = total();
    let out = f();
    (out, total().wrapping_sub(before))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings_file::{read_json, Storage};

    #[test]
    fn counts_sealed_and_plain_reads() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.json");
        std::fs::write(&file, "{}").unwrap();
        let ((), reads) = count(|| {
            crate::at_rest::read(&file).unwrap();
            let _: Option<serde_json::Value> = read_json(&file, Storage::Sealed).unwrap();
            let _: Option<serde_json::Value> = read_json(&file, Storage::Plain).unwrap();
            // A missing file is still a trip to the disk.
            let _: Option<serde_json::Value> =
                read_json(&dir.path().join("missing.json"), Storage::Plain).unwrap();
        });
        assert_eq!(reads, 4);
        // Nested spans each see their own reads, and the outer one sees all of them.
        let ((_, inner), outer) = count(|| {
            crate::at_rest::read(&file).unwrap();
            count(|| crate::at_rest::read(&file).unwrap())
        });
        assert_eq!((inner, outer), (1, 2));
    }

    #[test]
    fn records_the_paths_read_in_nested_spans() {
        let dir = tempfile::tempdir().unwrap();
        let a = dir.path().join("a.json");
        let b = dir.path().join("b.json");
        std::fs::write(&a, "{}").unwrap();
        let ((_, inner), outer) = files_read(|| {
            crate::at_rest::read(&a).unwrap();
            files_read(|| crate::at_rest::read(&b).is_err())
        });
        assert_eq!(inner, vec![b.clone()]);
        assert_eq!(outer, vec![a, b]);
    }

    #[test]
    fn does_not_count_other_threads() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.json");
        std::fs::write(&file, "{}").unwrap();
        let other = file.clone();
        let ((), reads) = count(|| {
            std::thread::spawn(move || {
                for _ in 0..5 {
                    crate::at_rest::read(&other).unwrap();
                }
            })
            .join()
            .unwrap();
            crate::at_rest::read(&file).unwrap();
        });
        assert_eq!(reads, 1);
    }
}
