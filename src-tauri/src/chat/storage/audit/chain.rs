//! The log on disk: a hash chain over numbered segments, a head that anchors it, rotation,
//! retention, clearing and verification.
//!
//! A stored line is `{"hash":"<sha256>","entry":{…}}`, where the hash is of the entry's JSON
//! exactly as written, and the entry holds its `seq` and the previous entry's hash (`prev`).
//! Verification hashes the bytes as stored, so a field added to [`Entry`] later cannot break an
//! old line. Segments (`seg-<n>.jsonl`) start afresh each day and after [`SEGMENT_ENTRIES`];
//! retention removes whole segments and moves the head's anchor past them, so what is left still
//! verifies. Every file here is sealed (`at_rest::ALWAYS_SEALED`).

mod gaps;
mod publication;

#[cfg(test)]
pub(crate) use gaps::clear;
#[cfg(test)]
pub(crate) use gaps::Hole;
pub(crate) use gaps::{holes_of, mend, missed, start_over, writable};

use std::path::{Path, PathBuf};

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};

use super::{dir, sha256, Entry, Kind, Outcome};
use crate::support::error::StoreError;
use publication::{persist_text, promote, remove};

/// Entries per segment, at most: each write rewrites the current segment, so it stays small.
const SEGMENT_ENTRIES: usize = 2_000;
/// The `prev` of the first entry ever.
const ZERO: &str = "0000000000000000000000000000000000000000000000000000000000000000";
const LINE_START: &str = "{\"hash\":\"";
const LINE_MIDDLE: &str = "\",\"entry\":";

/// How long entries are kept. 90 days unless the person chose otherwise (report 09 §6.6).
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) enum Retention {
    #[serde(rename = "30")]
    Days30,
    #[default]
    #[serde(rename = "90")]
    Days90,
    #[serde(rename = "365")]
    Days365,
    #[serde(rename = "forever")]
    Forever,
}

impl Retention {
    fn days(self) -> Option<i64> {
        match self {
            Retention::Days30 => Some(30),
            Retention::Days90 => Some(90),
            Retention::Days365 => Some(365),
            Retention::Forever => None,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Policy {
    retention: Retention,
}

/// Where the chain starts now: the first entry kept, the hash before it and its segment.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub(crate) struct Anchor {
    pub seq: u64,
    pub prev: String,
    pub segment: u32,
}

/// The chain's head: where it is written and what its last entry was.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Head {
    /// The segment being written.
    pub segment: u32,
    /// The day its first entry was written; a new day starts a new segment.
    #[serde(default)]
    pub segment_day: Option<NaiveDate>,
    /// The next entry's `seq`.
    pub next: u64,
    /// The last entry's hash.
    pub hash: String,
    pub anchor: Anchor,
    /// The day retention last ran.
    #[serde(default)]
    pub pruned_on: Option<NaiveDate>,
}

impl Default for Head {
    fn default() -> Self {
        Head {
            segment: 1,
            segment_day: None,
            next: 0,
            hash: ZERO.into(),
            anchor: Anchor {
                seq: 0,
                prev: ZERO.into(),
                segment: 1,
            },
            pruned_on: None,
        }
    }
}

/// What verification found wrong first.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Problem {
    /// An entry's text does not match its hash.
    Edited,
    /// An entry does not follow the one before it: one was removed or moved.
    BrokenLink,
    /// A whole segment is gone.
    MissingSegment,
    /// The head names entries that are not there: the newest were removed.
    MissingTail,
    /// A line or a file could not be read (damaged, or sealed with another key).
    Damaged,
    /// Entries are there but their head is not.
    NoHead,
}

/// The result of checking the retained entries against their head.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Verified {
    pub ok: bool,
    /// Entries checked before the first problem (all of them when `ok`).
    pub entries: u64,
    pub problem: Option<Problem>,
    /// The entry (`seq`) or segment where the problem is.
    pub at: Option<u64>,
    /// The head's last hash, for an export.
    pub head: Option<String>,
}

fn head_path(config_dir: &Path) -> PathBuf {
    dir(config_dir).join("head.json")
}

fn policy_path(config_dir: &Path) -> PathBuf {
    dir(config_dir).join("policy.json")
}

fn segment_path(config_dir: &Path, n: u32) -> PathBuf {
    dir(config_dir).join(format!("seg-{n:08}.jsonl"))
}

#[derive(Default)]
struct LogFiles {
    segments: Vec<u32>,
    legacy: Vec<PathBuf>,
}

/// Never mistake an incomplete listing for a missing segment or an empty log.
fn files(config_dir: &Path) -> Result<LogFiles, StoreError> {
    let folder = dir(config_dir);
    let mut files = LogFiles::default();
    let read = match std::fs::read_dir(&folder) {
        Ok(read) => read,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(files),
        Err(e) => return Err(StoreError::read(&folder, e)),
    };
    for entry in read {
        let path = entry.map_err(|e| StoreError::read(&folder, e))?.path();
        if path.extension().is_none_or(|x| x != "jsonl") {
            continue;
        }
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default();
        if let Some(number) = stem.strip_prefix("seg-") {
            let n = number.parse().map_err(|_| needs_recovery())?;
            if n == 0 || path != segment_path(config_dir, n) {
                return Err(needs_recovery());
            }
            files.segments.push(n);
        } else if NaiveDate::parse_from_str(&format!("{stem}-01"), "%Y-%m-%d").is_ok() {
            // Only the retired YYYY-MM logs belong to a clear. An unrelated
            // JSONL export in this directory must never become retry work.
            files.legacy.push(path);
        }
    }
    files.segments.sort_unstable();
    Ok(files)
}

/// A stored line's hash and the entry's text exactly as written; `None` when it is not one.
fn split_line(line: &str) -> Option<(&str, &str)> {
    let rest = line.strip_prefix(LINE_START)?;
    let (hash, rest) = rest.split_at_checked(64)?;
    let entry = rest.strip_prefix(LINE_MIDDLE)?.strip_suffix('}')?;
    Some((hash, entry))
}

fn read_text(path: &Path) -> Result<String, StoreError> {
    crate::chat::at_rest::read_to_string(path).map_err(|e| StoreError::read(path, e))
}

pub(super) fn sealed(path: &Path, text: &str) -> Result<Vec<u8>, StoreError> {
    use crate::chat::at_rest;
    let bytes = at_rest::seal_for(path, text.as_bytes()).map_err(|e| StoreError::write(path, e))?;
    if !bytes.starts_with(at_rest::MAGIC) {
        return Err(StoreError::write(
            path,
            std::io::ErrorKind::PermissionDenied.into(),
        ));
    }
    Ok(bytes)
}

fn write_text(path: &Path, text: &str) -> Result<(), StoreError> {
    persist_text(path, text, false)
}

fn load_head(config_dir: &Path) -> Result<Option<Head>, StoreError> {
    let path = head_path(config_dir);
    match crate::chat::at_rest::read_to_string(&path) {
        Ok(text) => serde_json::from_str(&text)
            .map(Some)
            .map_err(|source| StoreError::Parse { path, source }),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(StoreError::read(&path, e)),
    }
}

fn save_head(config_dir: &Path, head: &Head) -> Result<(), StoreError> {
    write_head(head_path(config_dir), head)
}

fn write_head(path: PathBuf, head: &Head) -> Result<(), StoreError> {
    let text = serde_json::to_string(head).map_err(|source| StoreError::Encode {
        path: path.clone(),
        source,
    })?;
    write_text(&path, &text)
}

fn pending_path(config_dir: &Path) -> PathBuf {
    dir(config_dir).join("pending-head.json")
}

fn needs_recovery() -> StoreError {
    StoreError::Invalid("The activity log needs recovery.".into())
}

/// A stopped writer may have replaced the segment but not the head. Never roll
/// back an intact committed log, even if an old intent matches a segment on disk.
fn recover(config_dir: &Path, files: &LogFiles, head: &mut Option<Head>) -> Result<(), StoreError> {
    let path = pending_path(config_dir);
    if !path.try_exists().map_err(|e| StoreError::read(&path, e))? {
        return Ok(());
    }
    let pending: Head =
        serde_json::from_str(&read_text(&path)?).map_err(|source| StoreError::Parse {
            path: path.clone(),
            source,
        })?;
    if verify_locked(config_dir, head.as_ref(), files).ok {
        return remove(&path);
    }
    if head.is_none() {
        // Rebuilding a missing head itself stages a Rebuilt entry. If the writer
        // stopped before saving that entry, the original segments still verify.
        let (rebuilt, _) = head_or_rebuilt(config_dir, None)?;
        if rebuilt.next.checked_add(1) == Some(pending.next)
            && rebuilt.anchor == pending.anchor
            && verify_locked(config_dir, Some(&rebuilt), files).ok
        {
            return remove(&path);
        }
    }
    if files.segments.last() != Some(&pending.segment)
        || !verify_locked(config_dir, Some(&pending), files).ok
    {
        return Err(needs_recovery());
    }
    let text = read_text(&segment_path(config_dir, pending.segment))?;
    let mut lines = text.lines();
    let tail = lines
        .next_back()
        .and_then(parse_entry)
        .ok_or_else(needs_recovery)?;
    if let Some(old) = head.as_ref() {
        if tail.seq != old.next
            || tail.prev != old.hash
            || !(old.segment..=old.segment.saturating_add(1)).contains(&pending.segment)
            || (pending.segment != old.segment && lines.next().is_some())
        {
            return Err(needs_recovery());
        }
        if pending.anchor != old.anchor {
            // The new anchor must not be allowed to hide a broken predecessor.
            let mut extended = pending.clone();
            extended.anchor = old.anchor.clone();
            let clear = tail.kind == Kind::Cleared
                && pending.anchor.seq == old.next
                && pending.anchor.segment == pending.segment
                && pending.segment > old.segment;
            let prune = tail.kind == Kind::Retention
                && pending.anchor.segment > old.anchor.segment
                && pending.anchor.segment <= old.segment;
            if !(clear || prune)
                || (old.next != 0 && !verify_locked(config_dir, Some(&extended), files).ok)
            {
                return Err(needs_recovery());
            }
        }
    } else if files.segments.first() != Some(&pending.anchor.segment)
        || !(tail.kind == Kind::Rebuilt || (tail.seq == 0 && tail.prev == ZERO))
    {
        // A first write (including clearing an empty log) or a missing-head rebuild.
        return Err(needs_recovery());
    }
    promote(config_dir)?;
    *head = Some(pending);
    Ok(())
}

fn parse_entry(line: &str) -> Option<Entry> {
    let (_, raw) = split_line(line)?;
    serde_json::from_str(raw).ok()
}

fn check_tail(head: &Head, text: &str) -> Result<(), StoreError> {
    let (last, raw) = text
        .lines()
        .next_back()
        .and_then(split_line)
        .ok_or_else(needs_recovery)?;
    if last != head.hash
        || !serde_json::from_str::<Entry>(raw)
            .is_ok_and(|e| e.seq.checked_add(1) == Some(head.next))
    {
        return Err(needs_recovery());
    }
    Ok(())
}

/// Lock a stable, empty file, not a head replaced by rename or a file rewritten
/// by at-rest conversion. The window and terminal may be different processes.
fn lock_file(config_dir: &Path) -> Result<std::fs::File, StoreError> {
    let path = config_dir.join(".audit-writer.lock");
    std::fs::File::options()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(&path)
        .map_err(|e| StoreError::write(&path, e))
}

fn writer(config_dir: &Path) -> Result<(std::fs::File, Option<Head>), StoreError> {
    std::fs::create_dir_all(dir(config_dir)).map_err(|e| StoreError::write(&dir(config_dir), e))?;
    let lock = lock_file(config_dir)?;
    lock.lock().map_err(|e| StoreError::write(config_dir, e))?;
    let files = files(config_dir)?;
    let mut head = load_head(config_dir)?;
    recover(config_dir, &files, &mut head)?;
    if let Some(committed) = &head {
        if files.segments.last().copied() != (committed.next != 0).then_some(committed.segment) {
            return Err(needs_recovery());
        }
        cleanup(config_dir, committed, &files)?;
    }
    Ok((lock, head))
}

/// The committed anchor is the durable deletion boundary. Retry on every writer,
/// including after promotion, a partial unlink, a policy change or a same-day retry.
fn cleanup(config_dir: &Path, head: &Head, files: &LogFiles) -> Result<(), StoreError> {
    let anchor = &head.anchor;
    let obsolete = files.segments.partition_point(|&n| n < anchor.segment);
    let may_have_legacy = !files.legacy.is_empty() && anchor.segment > 1;
    if obsolete == 0 && !may_have_legacy {
        return Ok(());
    }
    let text = read_text(&segment_path(config_dir, anchor.segment))?;
    let first = text
        .lines()
        .next()
        .and_then(parse_entry)
        .ok_or_else(needs_recovery)?;
    if first.seq != anchor.seq || first.prev != anchor.prev || anchor.segment > head.segment {
        return Err(needs_recovery());
    }
    for &n in &files.segments[..obsolete] {
        if let Err(e) = remove(&segment_path(config_dir, n)) {
            // What the person cleared must be gone before anything else is written; what has
            // only passed its time is tried again, and must not cost a new entry.
            if first.kind == Kind::Cleared {
                return Err(e);
            }
            log::warn!("could not remove an old part of the activity log: {e}");
        }
    }
    // Retention leaves legacy monthly logs alone. Clear always starts a new
    // segment at the anchor, so its intent survives even the last segment unlink.
    if may_have_legacy && first.kind == Kind::Cleared {
        for path in &files.legacy {
            remove(path)?;
        }
    }
    Ok(())
}

/// The head, and whether it was rebuilt from the segments because it was missing (a lost file,
/// or one removed with the newest entries: the caller records that it happened).
fn head_or_rebuilt(config_dir: &Path, head: Option<Head>) -> Result<(Head, bool), StoreError> {
    if let Some(head) = head {
        return Ok((head, false));
    }
    let segs = files(config_dir)?.segments;
    let mut head = Head::default();
    let (Some(&first), Some(&last)) = (segs.first(), segs.last()) else {
        return Ok((head, false));
    };
    let first_entry = read_text(&segment_path(config_dir, first))?
        .lines()
        .next()
        .and_then(parse_entry)
        .ok_or_else(needs_recovery)?;
    head.anchor = Anchor {
        seq: first_entry.seq,
        prev: first_entry.prev,
        segment: first,
    };
    let text = read_text(&segment_path(config_dir, last))?;
    let (hash, raw) = text
        .lines()
        .next_back()
        .and_then(split_line)
        .ok_or_else(needs_recovery)?;
    let tail = serde_json::from_str::<Entry>(raw).map_err(|_| needs_recovery())?;
    head.next = tail.seq.checked_add(1).ok_or_else(needs_recovery)?;
    head.hash = hash.to_string();
    head.segment = last;
    head.segment_day = Some(tail.at.date_naive());
    Ok((head, true))
}

/// The head, rebuilt and said so in the log when it was missing.
fn head_for_writing(config_dir: &Path, head: Option<Head>) -> Result<Head, StoreError> {
    let (mut head, rebuilt) = head_or_rebuilt(config_dir, head)?;
    if rebuilt {
        let entry = Entry {
            detail: "the chain's head was missing and was rebuilt from the entries".into(),
            ..Entry::new(Kind::Rebuilt, Outcome::Rebuilt, "", "")
        };
        write_one(config_dir, &mut head, entry)?;
    }
    Ok(head)
}

/// Chains `entry` after the head and writes it, starting a new segment when the current one is
/// full or from another day.
fn write_one(config_dir: &Path, head: &mut Head, mut entry: Entry) -> Result<(), StoreError> {
    entry.seq = head.next;
    entry.prev = head.hash.clone();
    let path = segment_path(config_dir, head.segment);
    let json = serde_json::to_string(&entry).map_err(|source| StoreError::Encode {
        path: path.clone(),
        source,
    })?;
    let hash = sha256(&json);
    let today = entry.at.date_naive();
    let mut text = match crate::chat::at_rest::read_to_string(&path) {
        Ok(text) => {
            check_tail(head, &text)?;
            text
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound && head.next == head.anchor.seq => {
            String::new()
        }
        Err(e) => return Err(StoreError::read(&path, e)),
    };
    let full = text.lines().count() >= SEGMENT_ENTRIES;
    let new_day = head.segment_day.is_some_and(|day| day != today);
    let path = if !text.is_empty() && (full || new_day) {
        head.segment = head.segment.checked_add(1).ok_or_else(needs_recovery)?;
        text.clear();
        segment_path(config_dir, head.segment)
    } else {
        path
    };
    let new_segment = text.is_empty();
    if new_segment {
        head.segment_day = Some(today);
    }
    text.push_str(&format!("{LINE_START}{hash}{LINE_MIDDLE}{json}}}\n"));
    head.next = head.next.checked_add(1).ok_or_else(needs_recovery)?;
    head.hash = hash;
    write_head(pending_path(config_dir), head)?;
    if let Err(e) = persist_text(&path, &text, new_segment) {
        let _ = remove(&pending_path(config_dir));
        return Err(e);
    }
    promote(config_dir)
}

/// Removes whole segments past the retention, at most once a day, and records it.
fn prune(config_dir: &Path, head: &mut Head, now: DateTime<Utc>) -> Result<(), StoreError> {
    let today = now.date_naive();
    if head.pruned_on == Some(today) {
        return Ok(());
    }
    head.pruned_on = Some(today);
    let Some(days) = retention(config_dir).days() else {
        return save_head(config_dir, head);
    };
    let cutoff = now - chrono::Duration::days(days);
    let mut removed = 0u64;
    let files = files(config_dir)?;
    // A file that would not go last time is below the anchor and no longer part of the log.
    let first = head.anchor.segment;
    for &n in files.segments.iter().filter(|&&n| n >= first) {
        if n >= head.segment {
            break;
        }
        if n != head.anchor.segment {
            return Err(needs_recovery());
        }
        let path = segment_path(config_dir, n);
        let text = read_text(&path)?;
        let Some((hash, last)) = text
            .lines()
            .next_back()
            .and_then(split_line)
            .and_then(|(h, e)| Some((h, serde_json::from_str::<Entry>(e).ok()?)))
        else {
            break;
        };
        if last.at >= cutoff {
            break;
        }
        let next = last.seq.checked_add(1).ok_or_else(needs_recovery)?;
        if next <= head.anchor.seq || next >= head.next {
            return Err(needs_recovery());
        }
        removed += next - head.anchor.seq;
        head.anchor = Anchor {
            seq: next,
            prev: hash.to_string(),
            segment: n + 1,
        };
    }
    if removed == 0 {
        return save_head(config_dir, head);
    }
    let entry = Entry {
        detail: format!("{removed} entries older than {days} days removed"),
        ..Entry::new(Kind::Retention, Outcome::Pruned, "", "")
    };
    write_one(config_dir, head, entry)?;
    cleanup(config_dir, head, &files)
}

/// Stop between the retention commit and the entry that triggered it.
#[cfg(test)]
pub(super) fn prune_for_test(config_dir: &Path) -> Result<(), StoreError> {
    let (_writer, head) = writer(config_dir)?;
    let mut head = head_for_writing(config_dir, head)?;
    prune(config_dir, &mut head, Utc::now())
}

/// Appends `entry` (already masked) to the chain, after saying any gap before it.
pub(super) fn append(config_dir: &Path, entry: Entry) -> Result<(), StoreError> {
    let (mut lock, head) = writer(config_dir)?;
    let mut head = head_for_writing(config_dir, head)?;
    if let Err(e) = prune(config_dir, &mut head, entry.at) {
        // Old entries that will not go must not cost the new one. The failure may have left a
        // staged write, so start again from what is on disk.
        log::warn!("could not remove old entries of the activity log: {e}");
        drop(lock);
        let (again, committed) = writer(config_dir)?;
        lock = again;
        head = head_for_writing(config_dir, committed)?;
    }
    gaps::say(config_dir, &mut head)?;
    let written = write_one(config_dir, &mut head, entry);
    drop(lock);
    written
}

/// Readers wait out a writer's segment/head replacement. Only writers recover
/// interrupted operations; a read must still report a genuinely incomplete log.
fn read_locked<T>(
    config_dir: &Path,
    read: impl FnOnce(Option<Head>, LogFiles) -> T,
) -> Result<T, StoreError> {
    let lock = lock_file(config_dir)?;
    lock.lock_shared()
        .map_err(|e| StoreError::read(config_dir, e))?;
    Ok(read(load_head(config_dir)?, files(config_dir)?))
}

fn kept<'a>(
    config_dir: &'a Path,
    head: Option<&Head>,
    files: &'a LogFiles,
) -> impl Iterator<Item = (u32, Option<String>)> + 'a {
    let anchor = head.map_or(0, |h| h.anchor.segment);
    files
        .segments
        .iter()
        .copied()
        .filter(move |&n| n >= anchor)
        .map(move |n| (n, read_text(&segment_path(config_dir, n)).ok()))
}

/// Entries since `since` (all kept when `None`), oldest first.
pub(crate) fn entries(config_dir: &Path, since: Option<DateTime<Utc>>) -> Vec<Entry> {
    read_locked(config_dir, |head, files| {
        let mut entries = Vec::new();
        for (_, text) in kept(config_dir, head.as_ref(), &files) {
            if let Some(text) = text {
                entries.extend(
                    text.lines()
                        .filter_map(parse_entry)
                        .filter(|e| since.is_none_or(|s| e.at >= s)),
                );
            }
        }
        entries
    })
    .unwrap_or_default()
}

/// Verify the very bytes being exported. Release the shared lock before formatting.
pub(super) fn snapshot(config_dir: &Path) -> (Option<Head>, Verified, Vec<String>, Retention) {
    let Ok((head, segments, policy)) = read_locked(config_dir, |head, files| {
        let segments = kept(config_dir, head.as_ref(), &files).collect::<Vec<_>>();
        (head, segments, retention(config_dir))
    }) else {
        return (None, unreadable(), Vec::new(), Retention::default());
    };
    let verified = verify_segments(
        head.as_ref(),
        segments.iter().map(|(n, text)| (*n, text.as_deref())),
    );
    let texts = segments.into_iter().filter_map(|(_, text)| text).collect();
    (head, verified, texts, policy)
}

/// Settings must not display counts from one commit and verification from another.
pub(crate) fn summary(config_dir: &Path) -> (Vec<Entry>, Verified, Retention) {
    let (_, verified, segments, policy) = snapshot(config_dir);
    let entries = segments
        .iter()
        .flat_map(|text| text.lines())
        .filter_map(parse_entry)
        .collect();
    (entries, verified, policy)
}

fn unreadable() -> Verified {
    Verified {
        ok: false,
        entries: 0,
        problem: Some(Problem::Damaged),
        at: None,
        head: None,
    }
}

/// Checks the whole kept chain against its head; the first problem, and where.
#[cfg(test)]
pub(crate) fn verify(config_dir: &Path) -> Verified {
    read_locked(config_dir, |head, files| {
        verify_locked(config_dir, head.as_ref(), &files)
    })
    .unwrap_or_else(|_| unreadable())
}

fn verify_locked(config_dir: &Path, head: Option<&Head>, files: &LogFiles) -> Verified {
    verify_segments(head, kept(config_dir, head, files))
}

fn verify_segments<T: AsRef<str>>(
    head: Option<&Head>,
    mut segments: impl Iterator<Item = (u32, Option<T>)>,
) -> Verified {
    let fail = |problem, entries, at| Verified {
        ok: false,
        entries,
        problem: Some(problem),
        at,
        head: None,
    };
    let head = match head {
        Some(head) => head,
        None if segments.next().is_none() => {
            return Verified {
                ok: true,
                entries: 0,
                problem: None,
                at: None,
                head: None,
            }
        }
        None => return fail(Problem::NoHead, 0, None),
    };
    let mut running = head.anchor.prev.clone();
    let mut next = head.anchor.seq;
    let mut checked = 0u64;
    let mut expected = u64::from(head.anchor.segment);
    for (n, text) in segments {
        if u64::from(n) != expected {
            return fail(Problem::MissingSegment, checked, Some(expected));
        }
        expected += 1;
        let Some(text) = text else {
            return fail(Problem::Damaged, checked, Some(next));
        };
        if text.as_ref().is_empty() {
            return fail(Problem::MissingTail, checked, Some(next));
        }
        for line in text.as_ref().lines() {
            let Some((hash, raw)) = split_line(line) else {
                return fail(Problem::Damaged, checked, Some(next));
            };
            let Ok(entry) = serde_json::from_str::<Entry>(raw) else {
                return fail(Problem::Damaged, checked, Some(next));
            };
            if sha256(raw) != hash {
                return fail(Problem::Edited, checked, Some(entry.seq));
            }
            if entry.seq != next || entry.prev != running {
                return fail(Problem::BrokenLink, checked, Some(entry.seq));
            }
            running = hash.to_string();
            let Some(successor) = next.checked_add(1) else {
                return fail(Problem::Damaged, checked, Some(next));
            };
            next = successor;
            checked += 1;
        }
    }
    if next != head.next
        || running != head.hash
        || (head.next != 0 && expected != u64::from(head.segment) + 1)
    {
        return fail(Problem::MissingTail, checked, Some(next));
    }
    Verified {
        ok: true,
        entries: checked,
        problem: None,
        at: None,
        head: Some(head.hash.clone()),
    }
}

/// How long entries are kept.
pub(crate) fn retention(config_dir: &Path) -> Retention {
    crate::chat::at_rest::read_to_string(policy_path(config_dir))
        .ok()
        .and_then(|t| serde_json::from_str::<Policy>(&t).ok())
        .unwrap_or_default()
        .retention
}

/// Keeps entries for `retention` from now on; the next write applies it.
pub(crate) fn set_retention(config_dir: &Path, retention: Retention) -> Result<(), StoreError> {
    let (_writer, head) = writer(config_dir)?;
    let path = policy_path(config_dir);
    let text =
        serde_json::to_string(&Policy { retention }).map_err(|source| StoreError::Encode {
            path: path.clone(),
            source,
        })?;
    write_text(&path, &text)?;
    // Applied at the next write, today included.
    if let Some(mut head) = head {
        head.pruned_on = None;
        save_head(config_dir, &head)?;
    }
    Ok(())
}
