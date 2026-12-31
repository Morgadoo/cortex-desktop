//! What is kept as one file and others that it needs: an artifact (its manifest, the files beside
//! it and its blobs) and a skill (`SKILL.md` and its files). Sync decides file by file, so this
//! says which files are not to be deleted because the whole stays.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use cortex_artifacts::{BlobKey, ContentHash, Envelope};
use cortex_store::artifacts::ArtifactStore;

use super::versions::{step, State, Step, Version};
use super::{Item, Snapshot};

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
