//! The data folder's format versions, read at start before anything else touches the folder
//! (V1.2 `data-migrations`, `docs/data-formats.md`).
//!
//! `data-format.json` at the folder's root records one version per [`Format`]. It is plain, so
//! start can read it before the at-rest key is in hand, and it is the v1 marker: no build before
//! versão pessoal 1 wrote it, so a folder with files and no manifest was made before v1.
//! [`prepare`] handles the folder's state (empty, before v1, newer); [`migrate`] then brings
//! older formats up to date, with a backup.

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::settings_file::{read_json, write_json, Storage};

mod migrate;
pub use migrate::{migrate, possible, steps, Failure, Migrated, Migration, BACKUPS};

/// The manifest's name, at the data folder's root.
pub const MANIFEST: &str = "data-format.json";
/// What the window tells the person once, at the folder's root.
pub const NOTICE: &str = "data-notice.json";
/// The manifest's own layout. A higher value was written by a newer app.
const MANIFEST_VERSION: u32 = 1;
/// The middle of the name a folder from before v1 is moved to: `<folder>-antes-da-v1-<date>`.
pub const SET_ASIDE: &str = "antes-da-v1";

/// One area of the data folder with one owner (`docs/architecture.md`, "Where data lives").
/// A migration step changes one format.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Format {
    /// `settings.json`, `accounts/<id>/settings.json`, `diagnostics.json`.
    Settings,
    /// `accounts/<id>/` connector files: `mcp_servers.json`, `connector_state.json`, `mcp_tools/`.
    Connections,
    /// Chats and projects: `chat/conversations/`, `index/`, `backups/`, `trash/`, `projects.json`.
    Conversations,
    /// The Biblioteca: memories, knowledge, libraries, embeddings, search, calendars, feeds.
    Library,
    /// Agents, tasks, workflows, skills, routines, code tasks.
    Automation,
    /// The sandbox, script tools, tools, OpenAPI, the workbench, the computer.
    Toolkit,
    /// Providers, privacy, the Decisor, local model choices (`chat/`, `models/`).
    Models,
    /// Slack, Discord, Telegram, the local API.
    Integrations,
    /// The audit log, page reads, recent files, the trace database.
    Activity,
    /// `chat/artifact-store/`: `artifact.json` (`schemaVersion`) and `items.json` (`formatVersion`).
    ArtifactStore,
    /// Agent machines: `machines/`, `chat/agent-runs/`.
    Machines,
    /// Encryption at rest: `chat/encryption.json`.
    Encryption,
    /// The live-run registry: `chat/live-runs/<id>/` (`run.json`'s `formatVersion`, a `v` per
    /// line of `events.jsonl`).
    LiveRuns,
    /// Code packages: `chat/packages/` (`state.json`'s `formatVersion`; the layout of the list of
    /// reports in its first line).
    Packages,
}

/// A version per format.
pub type Versions = BTreeMap<Format, u32>;

impl Format {
    pub const ALL: [Format; 14] = [
        Format::Settings,
        Format::Connections,
        Format::Conversations,
        Format::Library,
        Format::Automation,
        Format::Toolkit,
        Format::Models,
        Format::Integrations,
        Format::Activity,
        Format::ArtifactStore,
        Format::Machines,
        Format::Encryption,
        Format::LiveRuns,
        Format::Packages,
    ];

    /// Its key in the manifest.
    pub fn key(self) -> &'static str {
        match self {
            Format::Settings => "settings",
            Format::Connections => "connections",
            Format::Conversations => "conversations",
            Format::Library => "library",
            Format::Automation => "automation",
            Format::Toolkit => "toolkit",
            Format::Models => "models",
            Format::Integrations => "integrations",
            Format::Activity => "activity",
            Format::ArtifactStore => "artifactStore",
            Format::Machines => "machines",
            Format::Encryption => "encryption",
            Format::LiveRuns => "liveRuns",
            Format::Packages => "packages",
        }
    }

    fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|f| f.key() == key)
    }

    /// The version this app writes. Where files carry their own version, it is the same number.
    pub fn current(self) -> u32 {
        match self {
            // Each conversation's `schema`.
            Format::Conversations => crate::store::SCHEMA,
            Format::Library => 2,
            // `artifact.json`'s `schemaVersion` is 1; `items.json`'s `formatVersion` follows it.
            Format::ArtifactStore => crate::artifacts::ITEMS_FORMAT_VERSION,
            _ => 1,
        }
    }
}

/// Every format at the version this app writes.
pub fn current_versions() -> Versions {
    Format::ALL.into_iter().map(|f| (f, f.current())).collect()
}

/// `data-format.json`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    pub format_version: u32,
    /// The app version that last wrote it: made the folder or migrated it.
    #[serde(default)]
    pub written_by: String,
    pub formats: BTreeMap<String, u32>,
}

impl Manifest {
    pub fn new(versions: &Versions, app_version: &str) -> Self {
        Self {
            format_version: MANIFEST_VERSION,
            written_by: app_version.into(),
            formats: versions.iter().map(|(f, v)| (f.key().into(), *v)).collect(),
        }
    }
}

pub fn read_manifest(dir: &Path) -> Result<Option<Manifest>, String> {
    read_json(&dir.join(MANIFEST), Storage::Plain).map_err(|e| e.to_string())
}

pub fn write_manifest(dir: &Path, manifest: &Manifest) -> Result<(), String> {
    write_json(&dir.join(MANIFEST), Storage::Plain, manifest).map_err(|e| e.to_string())
}

/// What a data folder is, before anything reads it.
#[derive(Debug, PartialEq)]
pub enum Found {
    /// No folder, or nothing in it: a first start.
    Empty,
    /// Files but no manifest: made before v1.
    BeforeV1,
    /// A v1 folder, each format at the version found (a format it lacks at the current one).
    Marked(Versions),
    /// Written by a newer app, or a manifest that cannot be read: never written to.
    Newer(String),
}

/// Reads the folder's state against `current`, the versions this app knows.
pub fn inspect(dir: &Path, current: &Versions) -> Found {
    if is_empty(dir) {
        return Found::Empty;
    }
    let manifest = match read_manifest(dir) {
        Ok(Some(manifest)) => manifest,
        Ok(None) => return Found::BeforeV1,
        Err(e) => return Found::Newer(format!("{MANIFEST} cannot be read: {e}")),
    };
    if manifest.format_version > MANIFEST_VERSION {
        return Found::Newer(format!(
            "{MANIFEST} has layout {}, this app knows {MANIFEST_VERSION}",
            manifest.format_version
        ));
    }
    let mut versions = current.clone();
    for (key, found) in &manifest.formats {
        let Some(known) = Format::from_key(key).and_then(|f| current.get(&f).map(|v| (f, *v)))
        else {
            return Found::Newer(format!(
                "{MANIFEST} names a format this app does not know: {key}"
            ));
        };
        if *found > known.1 {
            return Found::Newer(format!(
                "{key} is at version {found}, this app knows {}",
                known.1
            ));
        }
        versions.insert(known.0, *found);
    }
    Found::Marked(versions)
}

/// Files the system leaves in any folder, which do not make it "used".
pub(crate) const SYSTEM_FILES: [&str; 3] = [".DS_Store", "Thumbs.db", "desktop.ini"];

/// No file in the folder or below it, other than the system's.
fn is_empty(dir: &Path) -> bool {
    walkdir::WalkDir::new(dir)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|e| !e.file_type().is_dir())
        .all(|e| SYSTEM_FILES.iter().any(|s| e.file_name() == *s))
}

/// What to do with a folder from before v1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BeforeV1 {
    /// Move it aside and start with an empty folder: release builds.
    SetAside,
    /// Leave it as it is, unmarked: debug builds unless told otherwise.
    Keep,
    /// Write the manifest, so its data counts as v1: a developer's own profile.
    Adopt,
}

/// What [`prepare`] did.
#[derive(Debug, PartialEq)]
pub enum Prepared {
    /// An empty folder, now with a manifest.
    New,
    /// A v1 folder; the formats below their current version still need [`migrate`].
    Marked(Versions),
    /// The folder from before v1 is now at this path; an empty one with a manifest and the
    /// notice took its place.
    SetAside(PathBuf),
    /// A folder from before v1 left as it is ([`BeforeV1::Keep`]).
    Kept,
    /// A folder from before v1 now marked as v1 ([`BeforeV1::Adopt`]).
    Adopted,
    /// A folder from before v1 that could not be moved; left as it is, tried again next start.
    NotMoved(String),
    /// The manifest could not be written, so the next start would take what is saved now for data
    /// from before v1.
    NotMarked(String),
    /// Newer data, untouched.
    Refused(String),
}

impl Prepared {
    /// Whether the app may start on the folder, and open or change a file in it.
    pub fn is_ready(&self) -> bool {
        !matches!(
            self,
            Self::NotMoved(_) | Self::NotMarked(_) | Self::Refused(_)
        )
    }
}

/// The first thing start does with the data folder. `today` names a set-aside folder
/// (`YYYY-MM-DD`).
pub fn prepare(
    dir: &Path,
    policy: BeforeV1,
    today: &str,
    current: &Versions,
    app_version: &str,
) -> Prepared {
    let mark = || write_manifest(dir, &Manifest::new(current, app_version));
    let marked = |done| match mark() {
        Ok(()) => done,
        Err(e) => Prepared::NotMarked(e),
    };
    match inspect(dir, current) {
        Found::Empty => marked(Prepared::New),
        Found::Marked(versions) => Prepared::Marked(versions),
        Found::Newer(why) => Prepared::Refused(why),
        Found::BeforeV1 => match policy {
            BeforeV1::Keep => Prepared::Kept,
            BeforeV1::Adopt => marked(Prepared::Adopted),
            BeforeV1::SetAside => match set_aside(dir, today, mark) {
                Ok(old) => Prepared::SetAside(old),
                Err(e) => Prepared::NotMoved(e),
            },
        },
    }
}

/// Renames `dir` to `<dir>-antes-da-v1-<today>` beside it (`-2`, `-3`… when taken). Nothing is
/// copied or deleted: a rename beside it is atomic on every platform. When the new folder cannot be
/// made, marked and given its notice, the old one goes back to its place.
fn set_aside(
    dir: &Path,
    today: &str,
    mark: impl FnOnce() -> Result<(), String>,
) -> Result<PathBuf, String> {
    let (Some(parent), Some(name)) = (dir.parent(), dir.file_name()) else {
        return Err("the data folder has no parent".into());
    };
    let name = name.to_string_lossy();
    for n in 1..1000 {
        let target = match n {
            1 => parent.join(format!("{name}-{SET_ASIDE}-{today}")),
            _ => parent.join(format!("{name}-{SET_ASIDE}-{today}-{n}")),
        };
        if std::fs::symlink_metadata(&target).is_err() {
            std::fs::rename(dir, &target).map_err(|e| e.to_string())?;
            let notice = DataNotice {
                kind: DataNoticeKind::SetAside,
                folder: target.to_string_lossy().into_owned(),
            };
            return match mark().and_then(|()| write_notice(dir, &notice)) {
                Ok(()) => Ok(target),
                Err(e) => {
                    let _ = std::fs::remove_file(dir.join(MANIFEST));
                    let _ = std::fs::remove_dir(dir);
                    match std::fs::rename(&target, dir) {
                        Ok(()) => Err(e),
                        Err(back) => Err(format!("{e}; it is now {}: {back}", target.display())),
                    }
                }
            };
        }
    }
    Err("no free name for the old data folder".into())
}

/// The folders that may still hold data sealed with this folder's key: the backups in it, and
/// the folders set aside beside it.
pub(crate) fn earlier_copies(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let mut found = folders(&dir.join(BACKUPS), |_| true)?;
    if let (Some(parent), Some(name)) = (dir.parent(), dir.file_name()) {
        let prefix = format!("{}-{SET_ASIDE}-", name.to_string_lossy());
        found.extend(folders(parent, |name| name.starts_with(&prefix))?);
    }
    Ok(found)
}

fn folders(parent: &Path, wanted: impl Fn(&str) -> bool) -> io::Result<Vec<PathBuf>> {
    let entries = match std::fs::read_dir(parent) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let mut found = Vec::new();
    for entry in entries {
        let entry = entry?;
        if wanted(&entry.file_name().to_string_lossy()) && entry.path().is_dir() {
            found.push(entry.path());
        }
    }
    Ok(found)
}

/// Why the window tells the person something about their data folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum DataNoticeKind {
    /// A folder from before v1 was moved aside.
    SetAside,
}

/// `data-notice.json`: shown once by the window, removed when the person dismisses it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct DataNotice {
    pub kind: DataNoticeKind,
    /// The old folder's full path.
    pub folder: String,
}

pub fn read_notice(dir: &Path) -> Option<DataNotice> {
    read_json(&dir.join(NOTICE), Storage::Plain)
        .map_err(|e| log::warn!("{e}"))
        .ok()
        .flatten()
}

fn write_notice(dir: &Path, notice: &DataNotice) -> Result<(), String> {
    write_json(&dir.join(NOTICE), Storage::Plain, notice).map_err(|e| e.to_string())
}

pub fn clear_notice(dir: &Path) -> io::Result<()> {
    match std::fs::remove_file(dir.join(NOTICE)) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests;
