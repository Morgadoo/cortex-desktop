//! What is kept as one file and others that it needs: an artifact (its manifest, the files beside
//! it and its blobs) and a skill (`SKILL.md` and its files). Sync decides file by file, so this
//! says which files are not to be deleted because the whole stays.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use cortex_artifacts::{BlobKey, ContentHash, Envelope};
use cortex_store::artifacts::{is_whole_blob, ArtifactStore};

use super::versions::{step, State, Step, Version};
use super::{named, Item, Snapshot};

const STORE: &str = "chat/artifact-store/";
const MANIFEST: &str = "artifact.json";

pub(super) fn is_blob(path: &str) -> bool {
    path.strip_prefix(STORE)
        .is_some_and(|rest| rest.starts_with("blobs/"))
}

pub(super) fn blob_paths(hashes: BTreeSet<ContentHash>) -> BTreeSet<String> {
    let path = |hash| format!("{STORE}{}", BlobKey::of(&hash).as_str());
    hashes.into_iter().map(path).collect()
}

/// `folders` as the report names them.
pub(super) fn from_here(config_dir: &Path, folders: &[PathBuf]) -> Vec<String> {
    let inside = |folder: &PathBuf| named(folder.strip_prefix(config_dir).unwrap_or(folder));
    folders.iter().map(inside).collect()
}

/// What the artifact in `folder` is called, or the folder when its manifest does not say. Asked
/// when it is shown: titles are encrypted, and the settings of the sync may not be.
pub(super) fn title_of(config_dir: &Path, folder: &str) -> String {
    let title = || {
        let manifest = config_dir.join(folder).join(MANIFEST);
        let text = crate::chat::at_rest::read_to_string(manifest).ok()?;
        let manifest: serde_json::Value = serde_json::from_str(&text).ok()?;
        Some(manifest.get("title")?.as_str()?.trim().to_string())
    };
    title()
        .filter(|title| !title.is_empty())
        .unwrap_or_else(|| folder.into())
}

/// The folder of the artifact whose manifest is at `path`, when `bytes` are only what is left of it:
/// that is no change to send over the whole one of another device.
pub(super) fn damaged<'a>(path: &'a str, bytes: &[u8]) -> Option<&'a str> {
    let folder = path.strip_suffix(MANIFEST)?.strip_suffix('/')?;
    let in_years = folder.strip_prefix(STORE)?.strip_prefix("artifacts/")?;
    let is_manifest = in_years.split('/').count() == 2;
    (is_manifest && !is_json(bytes)).then_some(folder)
}

/// Whether `bytes` are a whole JSON list or object. Not which fields it has: a newer Cortex may write
/// others, and its file is not damaged.
fn is_json(bytes: &[u8]) -> bool {
    let starts = bytes.trim_ascii_start().first();
    let text = std::str::from_utf8(bytes).ok();
    matches!(starts, Some(b'{' | b'['))
        && text.is_some_and(|t| serde_json::from_str::<serde::de::IgnoredAny>(t).is_ok())
}

/// Whether `bytes` cannot be what the file at `path` is to hold. A text that was cut short and the
/// other files of a skill may be anything, so they never are.
pub(super) fn is_damaged(path: &str, bytes: &[u8]) -> bool {
    let is_text = || !bytes.contains(&0) && std::str::from_utf8(bytes).is_ok();
    if is_blob(path) {
        let name = path.rsplit('/').next().unwrap_or_default();
        return bytes.is_empty() || name.len() == 64 && !is_whole_blob(name, bytes);
    }
    if path.starts_with("skills/") {
        let is_main = path.ends_with("/SKILL.md") && path.matches('/').count() == 2;
        return is_main && (bytes.trim_ascii().is_empty() || !is_text());
    }
    // What is beside a manifest is the person's own, as they made it.
    if path.starts_with("chat/artifact-store/artifacts/") {
        return damaged(path, bytes).is_some();
    }
    match path.ends_with(".json") {
        true => !is_json(bytes),
        // An agent can empty its notebook.
        false => path.ends_with(".md") && !is_text(),
    }
}

/// Whether `path` is a file in an artifact's folder that the manifest there names, or may name
/// when it cannot be read. Manifests sort before the files beside them, so it is settled by then.
pub(super) fn is_named(config_dir: &Path, path: &str) -> bool {
    let Some(rest) = path
        .strip_prefix(STORE)
        .and_then(|rest| rest.strip_prefix("artifacts/"))
    else {
        return false;
    };
    let mut parts = rest.splitn(3, '/');
    let (Some(year), Some(id), Some(file)) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    let store = ArtifactStore::local(config_dir);
    let folder = store.root().join("artifacts").join(year).join(id);
    let manifest = folder.join(MANIFEST);
    if file == MANIFEST || !manifest.exists() {
        return false;
    }
    let names = |envelope: Envelope| {
        let mut assets = envelope.assets.iter().flatten();
        let mut exports = envelope.exports.iter().flatten();
        envelope.source.path.as_str() == file
            || assets.any(|asset| asset.path.as_str() == file)
            || exports.any(|export| export.path.as_str() == file)
    };
    store.envelope_at(&manifest).map_or(true, names)
}

/// The folder of the skill that `path` is a file of, with the `/` at its end.
pub(super) fn skill_of(path: &str) -> Option<&str> {
    const SKILLS: &str = "skills/";
    let name = path.strip_prefix(SKILLS)?.find('/')?;
    Some(&path[..=SKILLS.len() + name])
}

/// The skills that were deleted on one side while a file of them changed on the other: they stay,
/// with all their files.
pub(super) fn skills_that_stay(
    local: &BTreeSet<String>,
    snapshots: &BTreeMap<String, Snapshot>,
    remote: &BTreeMap<String, Item>,
    state: &State,
) -> BTreeSet<String> {
    let known = |path: &str| state.files.get(path).cloned().unwrap_or_default();
    let main = |skill: &str| format!("{skill}SKILL.md");
    let kept_here = snapshots.iter().filter_map(|(path, file)| {
        let skill = skill_of(path)?;
        let deleted_there = remote.get(&main(skill)).is_some_and(|item| item.deleted);
        let changed = known(path).hash.as_ref() != Some(&file.hash);
        (deleted_there && changed).then(|| skill.to_string())
    });
    let kept_there = remote.iter().filter_map(|(path, item)| {
        let skill = skill_of(path)?;
        let main = main(skill);
        let deleted_here = !local.contains(&main) && known(&main).hash.is_some();
        let step = step(&known(path), None, Some(&Version::of(item)));
        let changed = !item.deleted && matches!(step, Step::Take | Step::Both);
        (deleted_here && changed).then(|| skill.to_string())
    });
    kept_here.chain(kept_there).collect()
}
