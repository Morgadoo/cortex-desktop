//! Where the chain has gaps: what could not be written and is said afterwards, what is there and
//! cannot be read, and a log too damaged to continue.

use std::path::Path;

use chrono::{DateTime, Utc};
use serde::Serialize;

use super::*;
use crate::chat::storage::audit::gap;

/// Says the gap, when there is one, as one entry after the last one recorded.
pub(super) fn say(config_dir: &Path, head: &mut Head) -> Result<(), StoreError> {
    gap::settle(config_dir, |gap| {
        let last = || {
            let text = read_text(&segment_path(config_dir, head.segment)).ok()?;
            text.lines().next_back().and_then(parse_entry).map(|e| e.at)
        };
        let entry = Entry {
            since: gap.since.or_else(last),
            until: Some(gap.until),
            missed: gap.missed,
            ..Entry::new(Kind::Gap, Outcome::Missed, "", "")
        };
        write_one(config_dir, head, entry)
    })
}

/// Says a pending gap now, if the log can be written again.
pub(crate) fn mend(config_dir: &Path) {
    if gap::pending(config_dir).is_none() {
        return;
    }
    let mended = writer(config_dir).and_then(|(_writer, head)| {
        let mut head = head_for_writing(config_dir, head)?;
        say(config_dir, &mut head)
    });
    if let Err(e) = mended {
        log::debug!("the activity log still cannot be written: {e}");
    }
}

/// Counts an action the log could not take, one writer at a time when the lock can be had.
pub(crate) fn missed(config_dir: &Path, error: &StoreError) {
    let _lock = lock_file(config_dir)
        .ok()
        .filter(|lock| lock.lock().is_ok());
    gap::missed(config_dir, error);
}

/// Why nothing could be written now, when that shows without writing to the log: the folder takes
/// no new file.
pub(crate) fn writable(config_dir: &Path) -> Result<(), gap::Reason> {
    use std::io::Write as _;
    let folder = dir(config_dir);
    let folder = if folder.is_dir() { &folder } else { config_dir };
    tempfile::tempfile_in(folder)
        .and_then(|mut file| file.write_all(&[0; 4096]))
        .map_err(|e| gap::reason(config_dir, &StoreError::write(folder, e)))
}

/// A part of the log that is there and cannot be read, between the entries around it.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub(crate) struct Hole {
    /// The last entry before it; `None` when it is at the start.
    pub from: Option<DateTime<Utc>>,
    /// The first entry after it; `None` when it is at the end.
    pub to: Option<DateTime<Utc>>,
}

/// The unreadable lines and files between the anchor and the head.
pub(crate) fn holes_of(config_dir: &Path) -> Vec<Hole> {
    read_locked(config_dir, |head, files| {
        let mut holes = Vec::new();
        let (mut last, mut broken) = (None, false);
        let mut expected = head.as_ref().map(|h| h.anchor.segment);
        for (n, text) in kept(config_dir, head.as_ref(), &files) {
            broken |= expected.is_some_and(|e| e != n);
            expected = n.checked_add(1);
            let Some(text) = text else {
                broken = true;
                continue;
            };
            for line in text.lines() {
                match parse_entry(line) {
                    Some(entry) => {
                        if std::mem::take(&mut broken) {
                            holes.push(Hole {
                                from: last,
                                to: Some(entry.at),
                            });
                        }
                        last = Some(entry.at);
                    }
                    None => broken = true,
                }
            }
        }
        let tail_gone = head
            .as_ref()
            .is_some_and(|h| h.next != 0 && expected.is_some_and(|e| e <= h.segment));
        if broken || tail_gone {
            holes.push(Hole {
                from: last,
                to: None,
            });
        }
        holes
    })
    .unwrap_or_default()
}

/// [`clear`] when the person asks for it: a log too damaged to continue is still theirs to
/// clear, so its files are removed and a new chain says so.
pub(crate) fn start_over(config_dir: &Path) -> Result<(), StoreError> {
    match clear(config_dir) {
        Err(e) if gap::reason(config_dir, &e) == gap::Reason::Damaged => discard(config_dir),
        other => other,
    }
}

fn discard(config_dir: &Path) -> Result<(), StoreError> {
    let lock = lock_file(config_dir)?;
    lock.lock().map_err(|e| StoreError::write(config_dir, e))?;
    let folder = dir(config_dir);
    let read = std::fs::read_dir(&folder).map_err(|e| StoreError::read(&folder, e))?;
    for entry in read {
        let path = entry.map_err(|e| StoreError::read(&folder, e))?.path();
        if path.extension().is_some_and(|x| x == "jsonl")
            || path == head_path(config_dir)
            || path == pending_path(config_dir)
        {
            remove(&path)?;
        }
    }
    let entry = Entry {
        detail: "a damaged log was removed".into(),
        ..Entry::new(Kind::Cleared, Outcome::Cleared, "", "")
    };
    write_one(config_dir, &mut Head::default(), entry)
}

/// Removes every entry and leaves one `cleared` entry that continues the chain and says how many
/// went. Files of the old monthly format go too.
pub(crate) fn clear(config_dir: &Path) -> Result<(), StoreError> {
    let (_writer, head) = writer(config_dir)?;
    let mut head = head_for_writing(config_dir, head)?;
    // Clear starts in a new segment, so write_one cannot check the old tail for us.
    if head.next != 0 {
        check_tail(&head, &read_text(&segment_path(config_dir, head.segment))?)?;
    }
    let removed = head
        .next
        .checked_sub(head.anchor.seq)
        .ok_or_else(needs_recovery)?;
    let old = files(config_dir)?;
    head.segment = head.segment.checked_add(1).ok_or_else(needs_recovery)?;
    head.segment_day = None;
    head.anchor = Anchor {
        seq: head.next,
        prev: head.hash.clone(),
        segment: head.segment,
    };
    let entry = Entry {
        detail: format!("{removed} entries removed"),
        ..Entry::new(Kind::Cleared, Outcome::Cleared, "", "")
    };
    write_one(config_dir, &mut head, entry)?;
    cleanup(config_dir, &head, &old)
}
