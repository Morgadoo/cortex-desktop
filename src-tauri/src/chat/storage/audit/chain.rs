//! The log on disk: a hash chain over numbered segments, a head that anchors it, rotation,
//! retention, clearing and verification.
//!
//! A stored line is `{"hash":"<sha256>","entry":{…}}`, where the hash is of the entry's JSON
//! exactly as written, and the entry holds its `seq` and the previous entry's hash (`prev`).
//! Verification hashes the bytes as stored, so a field added to [`Entry`] later cannot break an
//! old line. Segments (`seg-<n>.jsonl`) start afresh each day and after [`SEGMENT_ENTRIES`];
//! retention removes whole segments and moves the head's anchor past them, so what is left still
//! verifies. Every file here is sealed (`at_rest::ALWAYS_SEALED`).

use std::path::{Path, PathBuf};

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};

use super::{dir, sha256, Entry, Kind, Outcome};
use crate::support::error::StoreError;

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

/// The result of [`verify`].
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

/// The segments on disk, by number, in order.
fn segments(config_dir: &Path) -> Vec<u32> {
    let Ok(read) = std::fs::read_dir(dir(config_dir)) else {
        return Vec::new();
    };
    let mut out: Vec<u32> = read
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            name.strip_prefix("seg-")?
                .strip_suffix(".jsonl")?
                .parse()
                .ok()
        })
        .collect();
    out.sort_unstable();
    out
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
    // Legacy unit fixtures use isolated, uninitialised stores for best-effort entries.
    #[cfg(test)]
    if crate::chat::at_rest::held_key().is_none() {
        return crate::chat::at_rest::write(path, text).map_err(|e| StoreError::write(path, e));
    }
    std::fs::write(path, sealed(path, text)?).map_err(|e| StoreError::write(path, e))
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
    let path = head_path(config_dir);
    let text = serde_json::to_string(head).map_err(|source| StoreError::Encode {
        path: path.clone(),
        source,
    })?;
    write_text(&path, &text)
}

/// The head, and whether it was rebuilt from the segments because it was missing (a lost file,
/// or one removed with the newest entries: the caller records that it happened).
fn head_or_rebuilt(config_dir: &Path) -> Result<(Head, bool), StoreError> {
    if let Some(head) = load_head(config_dir)? {
        return Ok((head, false));
    }
    let segs = segments(config_dir);
    let mut head = Head::default();
    let (Some(&first), Some(&last)) = (segs.first(), segs.last()) else {
        return Ok((head, false));
    };
    let first_entry = read_text(&segment_path(config_dir, first))?
        .lines()
        .next()
        .and_then(split_line)
        .and_then(|(_, e)| serde_json::from_str::<Entry>(e).ok());
    if let Some(e) = first_entry {
        head.anchor = Anchor {
            seq: e.seq,
            prev: e.prev,
            segment: first,
        };
    }
    let text = read_text(&segment_path(config_dir, last))?;
    if let Some((hash, e)) = text.lines().last().and_then(split_line) {
        if let Ok(e) = serde_json::from_str::<Entry>(e) {
            head.next = e.seq + 1;
            head.hash = hash.to_string();
            head.segment = last;
            head.segment_day = Some(e.at.date_naive());
        }
    }
    Ok((head, true))
}

/// The head, rebuilt and said so in the log when it was missing.
fn head_for_writing(config_dir: &Path) -> Result<Head, StoreError> {
    let (mut head, rebuilt) = head_or_rebuilt(config_dir)?;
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
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(StoreError::read(&path, e)),
    };
    let full = text.lines().count() >= SEGMENT_ENTRIES;
    let new_day = head.segment_day.is_some_and(|day| day != today);
    let path = if !text.is_empty() && (full || new_day) {
        head.segment += 1;
        text.clear();
        segment_path(config_dir, head.segment)
    } else {
        path
    };
    if text.is_empty() {
        head.segment_day = Some(today);
    }
    text.push_str(&format!("{LINE_START}{hash}{LINE_MIDDLE}{json}}}\n"));
    write_text(&path, &text)?;
    head.next += 1;
    head.hash = hash;
    save_head(config_dir, head)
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
    for n in segments(config_dir) {
        if n >= head.segment {
            break;
        }
        if n < head.anchor.segment {
            // Left behind by an earlier pass that could not remove it.
            let _ = std::fs::remove_file(segment_path(config_dir, n));
            continue;
        }
        let path = segment_path(config_dir, n);
        let text = read_text(&path)?;
        let Some((hash, last)) = text
            .lines()
            .last()
            .and_then(split_line)
            .and_then(|(h, e)| Some((h, serde_json::from_str::<Entry>(e).ok()?)))
        else {
            break;
        };
        if last.at >= cutoff {
            break;
        }
        std::fs::remove_file(&path).map_err(|e| StoreError::write(&path, e))?;
        removed += last.seq + 1 - head.anchor.seq;
        head.anchor = Anchor {
            seq: last.seq + 1,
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
    write_one(config_dir, head, entry)
}

/// Appends `entry` (already masked) to the chain.
pub(super) fn append(config_dir: &Path, entry: Entry) -> Result<(), StoreError> {
    let _one_writer = cortex_store::file_lock::hold(&head_path(config_dir));
    std::fs::create_dir_all(dir(config_dir)).map_err(|e| StoreError::write(&dir(config_dir), e))?;
    let mut head = head_for_writing(config_dir)?;
    prune(config_dir, &mut head, entry.at)?;
    write_one(config_dir, &mut head, entry)
}

/// The stored lines of the kept segments, oldest first, as written.
pub(super) fn lines(config_dir: &Path) -> Vec<String> {
    let anchor = load_head(config_dir)
        .ok()
        .flatten()
        .map_or(0, |h| h.anchor.segment);
    segments(config_dir)
        .into_iter()
        .filter(|n| *n >= anchor)
        .flat_map(|n| {
            read_text(&segment_path(config_dir, n))
                .unwrap_or_default()
                .lines()
                .map(str::to_string)
                .collect::<Vec<_>>()
        })
        .collect()
}

/// Entries since `since` (all kept when `None`), oldest first.
pub(crate) fn entries(config_dir: &Path, since: Option<DateTime<Utc>>) -> Vec<Entry> {
    lines(config_dir)
        .iter()
        .filter_map(|l| split_line(l).and_then(|(_, e)| serde_json::from_str::<Entry>(e).ok()))
        .filter(|e| since.is_none_or(|s| e.at >= s))
        .collect()
}

/// The chain's head, when there is a log.
pub(crate) fn head(config_dir: &Path) -> Option<Head> {
    load_head(config_dir).ok().flatten()
}

/// Checks the whole kept chain against its head; the first problem, and where.
pub(crate) fn verify(config_dir: &Path) -> Verified {
    let fail = |problem, entries, at| Verified {
        ok: false,
        entries,
        problem: Some(problem),
        at,
        head: None,
    };
    let segs = segments(config_dir);
    let head = match load_head(config_dir) {
        Ok(Some(head)) => head,
        Ok(None) if segs.is_empty() => {
            return Verified {
                ok: true,
                entries: 0,
                problem: None,
                at: None,
                head: None,
            }
        }
        Ok(None) => return fail(Problem::NoHead, 0, None),
        Err(_) => return fail(Problem::Damaged, 0, None),
    };
    let mut running = head.anchor.prev.clone();
    let mut next = head.anchor.seq;
    let mut checked = 0u64;
    let mut expected = head.anchor.segment;
    for n in segs.into_iter().filter(|n| *n >= head.anchor.segment) {
        if n != expected {
            return fail(Problem::MissingSegment, checked, Some(u64::from(expected)));
        }
        expected = n + 1;
        let Ok(text) = read_text(&segment_path(config_dir, n)) else {
            return fail(Problem::Damaged, checked, Some(next));
        };
        for line in text.lines() {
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
            next += 1;
            checked += 1;
        }
    }
    if next != head.next || running != head.hash {
        return fail(Problem::MissingTail, checked, Some(next));
    }
    Verified {
        ok: true,
        entries: checked,
        problem: None,
        at: None,
        head: Some(head.hash),
    }
}

/// Removes every entry and leaves one `cleared` entry that continues the chain and says how many
/// went. Files of the old monthly format go too.
pub(crate) fn clear(config_dir: &Path) -> Result<(), StoreError> {
    let _one_writer = cortex_store::file_lock::hold(&head_path(config_dir));
    std::fs::create_dir_all(dir(config_dir)).map_err(|e| StoreError::write(&dir(config_dir), e))?;
    let mut head = head_for_writing(config_dir)?;
    let removed = head.next - head.anchor.seq;
    for entry in std::fs::read_dir(dir(config_dir))
        .map_err(|e| StoreError::read(&dir(config_dir), e))?
        .flatten()
    {
        let path = entry.path();
        if path.extension().is_some_and(|x| x == "jsonl") {
            std::fs::remove_file(&path).map_err(|e| StoreError::write(&path, e))?;
        }
    }
    head.segment += 1;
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
    write_one(config_dir, &mut head, entry)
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
    let _one_writer = cortex_store::file_lock::hold(&head_path(config_dir));
    std::fs::create_dir_all(dir(config_dir)).map_err(|e| StoreError::write(&dir(config_dir), e))?;
    let path = policy_path(config_dir);
    let text =
        serde_json::to_string(&Policy { retention }).map_err(|source| StoreError::Encode {
            path: path.clone(),
            source,
        })?;
    write_text(&path, &text)?;
    // Applied at the next write, today included.
    if let Some(mut head) = load_head(config_dir)? {
        head.pruned_on = None;
        save_head(config_dir, &head)?;
    }
    Ok(())
}
