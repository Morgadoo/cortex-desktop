//! A count of the files the calling thread reads from disk, for measuring how much a piece of
//! work reads (see `docs/performance.md`). [`crate::at_rest::read`] and the plain branch of
//! [`crate::settings_file::read_json`] add to it, which covers nearly every read of the settings
//! folder. Each attempt counts, a missing file included: it is still a trip to the disk. Folder
//! listings and `stat` calls do not count; they are what a cache may still do.
//!
//! The count is per thread, so work on other threads (another turn, a parallel test) never adds
//! to it. Work that hops threads in the middle is not counted whole: measure synchronous spans.

use std::cell::Cell;

thread_local! {
    // Process-wide: a counter of this thread's reads, for measurement; holds no state the app
    // depends on, and a thread-local cannot be shared with the code that reads files by path.
    static READS: Cell<u64> = const { Cell::new(0) };
}

/// Adds one read to this thread's count.
pub(crate) fn add_read() {
    READS.with(|r| r.set(r.get().wrapping_add(1)));
}

/// Runs `f` and returns its result with the number of files this thread read while it ran.
pub fn count<R>(f: impl FnOnce() -> R) -> (R, u64) {
    let before = READS.with(Cell::get);
    let out = f();
    (out, READS.with(Cell::get).wrapping_sub(before))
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
