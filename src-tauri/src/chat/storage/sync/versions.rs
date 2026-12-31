//! Which copy of a file came after which. Each device counts the changes it makes to a file; an
//! item says the counts it is based on, and the state of each device keeps the last ones it saw.
//! Dates are not asked: a clock can be wrong, and an old copy put back keeps its own.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

/// Changes to one file, by the device that made them.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub(super) struct Counts(BTreeMap<String, u64>);

impl Counts {
    /// Whether every change in `other` is in these too.
    fn cover(&self, other: &Self) -> bool {
        let has = |(device, n)| self.0.get(device).is_some_and(|mine| mine >= n);
        other.0.iter().all(has)
    }

    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The changes in either.
    pub(super) fn with(&self, other: &Self) -> Self {
        let mut all = self.clone();
        for (device, n) in &other.0 {
            let mine = all.0.entry(device.clone()).or_default();
            *mine = (*mine).max(*n);
        }
        all
    }

    /// One more change, made by `device`.
    pub(super) fn next(mut self, device: &str) -> Self {
        *self.0.entry(device.to_string()).or_default() += 1;
        self
    }
}

/// One version of a file: what it held, `None` when it was deleted.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub(super) struct Version {
    pub hash: Option<String>,
    pub counts: Counts,
}

impl Version {
    pub(super) fn of(item: &super::Item) -> Self {
        Self {
            hash: (!item.deleted).then(|| item.hash.clone()),
            counts: item.counts.clone(),
        }
    }
}

/// What this device last synced (`chat/sync-state.json`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(super) struct State {
    /// Which store this state is for (its salt): another folder starts from nothing.
    #[serde(default)]
    store: String,
    /// This device in the counts. It is made anew with the state: counts that were forgotten are
    /// not to be counted twice.
    #[serde(default)]
    pub device: String,
    /// What tells the data folder from a copy of it ([`mark_of`]). It stays on this computer.
    #[serde(default)]
    folder: Option<String>,
    /// The version last synced, by path; a deleted file keeps its own.
    #[serde(default)]
    pub files: BTreeMap<String, Version>,
    /// What an earlier Cortex last synced: the hash of each file, without counts.
    #[serde(default, skip_serializing)]
    synced: BTreeMap<String, String>,
}

impl State {
    /// What `previous` says about `store`, or a new state, for the data folder marked `folder`. In
    /// a copy of that folder this is another device, which last synced the same.
    pub(super) fn of(previous: Option<Self>, store: String, folder: Option<String>) -> Self {
        let previous = previous.filter(|s| s.store == store);
        let same = |s: &Self| !s.device.is_empty() && s.folder == folder;
        match previous {
            Some(state) if same(&state) => state,
            other => {
                let Self { files, synced, .. } = other.unwrap_or_default();
                let earlier = synced.into_iter().map(|(path, hash)| {
                    let hash = Some(hash);
                    (
                        path,
                        Version {
                            hash,
                            ..Version::default()
                        },
                    )
                });
                Self {
                    store,
                    device: uuid::Uuid::new_v4().simple().to_string(),
                    folder,
                    files: earlier.chain(files).collect(),
                    synced: BTreeMap::new(),
                }
            }
        }
    }
}

/// What a folder keeps for its whole life and a copy of it does not have: when it was made, and
/// its number where that lasts. `None` where the file system does not say.
pub(super) fn mark_of(folder: &Path) -> Option<String> {
    #[cfg(target_os = "linux")]
    {
        let mark = crate::tools::allowed_folder::Mark::of(folder)?;
        serde_json::to_string(&mark).ok()
    }
    #[cfg(not(target_os = "linux"))]
    {
        let made = folder.metadata().ok()?.created().ok()?;
        let made = made.duration_since(std::time::UNIX_EPOCH).ok()?;
        Some(made.as_nanos().to_string())
    }
}

/// What to do with a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Step {
    Nothing,
    /// Both are the same: only the counts are joined.
    Same,
    /// The shared folder gets this device's version, or its deletion.
    Send,
    /// This device gets the shared version, or its deletion.
    Take,
    /// Neither came after the other, or it cannot be told.
    Both,
}

/// `known` is what was last synced, `here` what the file holds now and `there` the shared version.
pub(super) fn step(known: &Version, here: Option<&str>, there: Option<&Version>) -> Step {
    let changed = here != known.hash.as_deref();
    let Some(there) = there else {
        return match here.is_none() && !changed {
            true => Step::Nothing,
            false => Step::Send,
        };
    };
    if here == there.hash.as_deref() {
        return Step::Same;
    }
    // Ours was made from what is there.
    if there.hash == known.hash {
        return Step::Send;
    }
    // An item of an earlier Cortex does not say what it came after.
    if there.counts.is_empty() {
        return match here.is_none() && *known == Version::default() {
            true => Step::Take,
            false => Step::Both,
        };
    }
    if there.counts == known.counts {
        return Step::Both;
    }
    if known.counts.cover(&there.counts) {
        return Step::Send;
    }
    match !changed && there.counts.cover(&known.counts) {
        true => Step::Take,
        false => Step::Both,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn counts(of: &[(&str, u64)]) -> Counts {
        Counts(of.iter().map(|(d, n)| (d.to_string(), *n)).collect())
    }

    fn version(hash: &str, of: &[(&str, u64)]) -> Version {
        Version {
            hash: (hash != "-").then(|| hash.to_string()),
            counts: counts(of),
        }
    }

    #[test]
    fn a_copy_is_taken_only_when_it_came_after_ours() {
        let ours = [("a", 2), ("b", 1)];
        // (last synced, now here, shared version, what is done); `-` is no file.
        let cases = [
            // It came after, as a change or a deletion.
            ("x", "x", version("y", &[("a", 2), ("b", 2)]), Step::Take),
            ("x", "x", version("-", &[("a", 2), ("b", 2)]), Step::Take),
            ("-", "-", version("y", &[("a", 2), ("b", 2)]), Step::Take),
            // It came before.
            ("x", "x", version("y", &[("a", 1), ("b", 1)]), Step::Send),
            ("x", "x", version("-", &[("a", 2)]), Step::Send),
            ("-", "-", version("y", &[("a", 2)]), Step::Send),
            ("x", "z", version("y", &[("a", 1), ("b", 1)]), Step::Send),
            // Ours was made from it.
            ("x", "z", version("x", &ours), Step::Send),
            ("x", "-", version("x", &ours), Step::Send),
            // Both changed.
            ("x", "z", version("y", &[("a", 2), ("b", 2)]), Step::Both),
            ("x", "-", version("y", &[("a", 2), ("b", 2)]), Step::Both),
            ("x", "x", version("y", &[("a", 3)]), Step::Both),
            // It has more of our own changes than we remember, and ours changed.
            ("x", "z", version("y", &[("a", 5), ("b", 1)]), Step::Both),
            // The same counts for something else, and no counts at all.
            ("x", "x", version("y", &ours), Step::Both),
            ("x", "x", version("y", &[]), Step::Both),
            ("x", "x", version("-", &[]), Step::Both),
            ("-", "-", version("y", &[]), Step::Both),
            ("x", "y", version("y", &[]), Step::Same),
        ];
        for (known, here, there, expected) in cases {
            let known = version(known, &ours);
            let here = (here != "-").then_some(here);
            let done = step(&known, here, Some(&there));
            assert_eq!(done, expected, "{known:?} {here:?} {there:?}");
        }
    }

    #[test]
    fn a_device_with_nothing_of_its_own_takes_what_there_is() {
        let none = Version::default();
        for there in [version("y", &[("a", 1)]), version("y", &[])] {
            assert_eq!(step(&none, None, Some(&there)), Step::Take);
            assert_eq!(step(&none, Some("z"), Some(&there)), Step::Both);
        }
        assert_eq!(step(&none, None, None), Step::Nothing);
        assert_eq!(step(&none, Some("z"), None), Step::Send);
    }

    #[test]
    fn another_store_or_a_lost_state_counts_as_another_device() {
        let folder = || Some("folder".to_string());
        let first = State::of(None, "one".into(), folder());
        let again = State::of(Some(first.clone()), "one".into(), folder());
        assert_eq!(again.device, first.device);
        let other = State::of(Some(first), "two".into(), folder());
        assert_ne!(other.device, again.device);
    }
}
