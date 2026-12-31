//! Reconcile each local snapshot with the remote item and the last synced version.

use super::kept::{joined, keep};
use super::versions::{step, Step, Version};
use super::{
    allowed, contents, device_name, item_name, item_path, modified_ms, now_ms, read_local,
    remove_local_file, seal, sha256, write_item, Counts, Item, Place, Report, Snapshot, State,
    StoreError,
};
use crate::support::folder::is_link;
use base64::Engine as _;
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::Path;

pub(super) fn apply(
    config_dir: &Path,
    remote: &Path,
    key: &[u8; 32],
    remote_items: &BTreeMap<String, Item>,
    state: &mut State,
    report: &mut Report,
) {
    let places = Place::open(config_dir).and_then(|here| Ok((here, Place::open(remote)?)));
    let (here, shared) = match places {
        Ok(places) => places,
        Err(e) => return report.errors.push(format!("the sync folder: {e}")),
    };
    let (local, snapshots) = read_local(config_dir, &here, report);
    let files = Files {
        config_dir,
        here,
        shared,
        key,
        device: device_name(),
        id: state.device.clone(),
        local,
        snapshots,
    };
    let paths: BTreeSet<String> = files
        .snapshots
        .keys()
        .chain(remote_items.keys())
        .chain(state.files.keys())
        .cloned()
        .collect();
    for path in paths {
        // A locked file is still present. A failed read must not turn into a
        // remote tombstone or a download over the unreadable local version.
        if !files.snapshots.contains_key(&path) {
            if files.local.contains(&path) || !allowed(&path) {
                continue;
            }
            // Enumeration also skips oversized, temporary or inaccessible files.
            match files.here.folder().hold(Path::new(&path)) {
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Ok(_) => continue,
                // What a link leads to is not this folder's: neither gone nor to be replaced.
                Err(e) if is_link(&e) => {
                    report.leave_link(&path);
                    continue;
                }
                Err(e) => {
                    report.errors.push(format!("{path}: {e}"));
                    continue;
                }
            }
        }
        let known = state.files.get(&path).cloned().unwrap_or_default();
        match files.reconcile(&path, remote_items.get(&path), &known, report) {
            Ok(Some(version)) => {
                state.files.insert(path, version);
            }
            Ok(None) => {}
            Err(e) => report.errors.push(format!("{path}: {e}")),
        }
    }
}

struct Files<'a> {
    config_dir: &'a Path,
    here: Place,
    shared: Place,
    key: &'a [u8; 32],
    device: String,
    /// This device in the counts.
    id: String,
    local: BTreeSet<String>,
    snapshots: BTreeMap<String, Snapshot>,
}

impl Files<'_> {
    fn put(&self, item: &Item) -> Result<(), StoreError> {
        let name = item_path(&item_name(self.key, &item.path));
        let path = self.shared.folder().path_of(Path::new(&name));
        let plain = serde_json::to_vec(item).map_err(|source| StoreError::Encode {
            path: path.clone(),
            source,
        })?;
        let sealed = seal(self.key, &plain)?;
        // Check the source policy again at publication. In particular a
        // missing artifact key must never authorize a remote tombstone. The
        // shared item already has its sync envelope; never wrap it locally.
        let source = self.config_dir.join(&item.path);
        crate::chat::at_rest::with_stored_bytes(&source, &[], |_| {
            let snapshot = self.snapshots.get(&item.path);
            self.here
                .check(&item.path, snapshot.map(|s| s.stored_hash.as_str()))?;
            self.shared.replace(&name, &sealed)
        })
        .map_err(|e| StoreError::write(&path, e))
    }

    /// Publishes this device's version of `path`, or that it was deleted.
    fn send(&self, path: &str, counts: Counts, report: &mut Report) -> Result<Version, StoreError> {
        let local = self.snapshots.get(path);
        let hash = local.map(|l| l.hash.clone());
        self.put(&Item {
            path: path.into(),
            hash: hash.clone().unwrap_or_default(),
            modified: match local {
                Some(_) => modified_ms(&self.config_dir.join(path)),
                None => now_ms(),
            },
            device: self.device.clone(),
            deleted: local.is_none(),
            counts: counts.clone(),
            content: local.map_or_else(String::new, |l| {
                base64::engine::general_purpose::STANDARD.encode(&l.bytes)
            }),
        })?;
        match local {
            Some(_) => report.sent += 1,
            None => report.deleted += 1,
        }
        Ok(Version { hash, counts })
    }

    /// Gives this device the version in `item`, or its deletion.
    fn take(&self, item: &Item, report: &mut Report) -> Result<(), StoreError> {
        let expected = self.snapshots.get(&item.path).map(|s| &*s.stored_hash);
        if !item.deleted {
            write_item(self.config_dir, item, expected)?;
            report.received += 1;
        } else if let Some(expected) = expected {
            remove_local_file(self.config_dir, &item.path, expected)?;
            report.deleted += 1;
        }
        Ok(())
    }

    /// Does the step that [`versions::step`](super::versions::step) says, and returns the version
    /// that is then the last synced one, only after the step succeeded.
    fn reconcile(
        &self,
        path: &str,
        remote: Option<&Item>,
        known: &Version,
        report: &mut Report,
    ) -> Result<Option<Version>, StoreError> {
        let local = self.snapshots.get(path);
        let there = remote.map(|item| Version {
            hash: (!item.deleted).then(|| item.hash.clone()),
            counts: item.counts.clone(),
        });
        let step = step(known, local.map(|l| &*l.hash), there.as_ref());
        let Some((item, there)) = remote.zip(there) else {
            let changed = local.map(|l| &l.hash) != known.hash.as_ref();
            let counts = match changed {
                true => known.counts.clone().next(&self.id),
                false => known.counts.clone(),
            };
            return match step {
                Step::Nothing => Ok(None),
                _ => self.send(path, counts, report).map(Some),
            };
        };
        let all = known.counts.with(&there.counts);
        let taken = |hash| {
            Some(Version {
                hash,
                counts: all.clone(),
            })
        };
        match (step, local) {
            (Step::Nothing, _) => Ok(None),
            (Step::Same, None) => Ok(taken(None).filter(|v| !v.counts.is_empty())),
            // The others learn that these changes have become one.
            (Step::Same, Some(_)) if all.is_empty() || all != there.counts => {
                let counts = match all.is_empty() {
                    true => all.next(&self.id),
                    false => all,
                };
                let mut quiet = Report::default();
                self.send(path, counts, &mut quiet).map(Some)
            }
            (Step::Same, Some(_)) => Ok(taken(there.hash)),
            // An older copy took the place of ours: ours goes back as it is.
            (Step::Send, _) if local.map(|l| &l.hash) == known.hash.as_ref() => {
                self.send(path, all, report).map(Some)
            }
            (Step::Send, _) => self.send(path, all.next(&self.id), report).map(Some),
            (Step::Take, _) => {
                self.take(item, report)?;
                Ok(taken(there.hash))
            }
            // Deleted here and changed there, or the other way round: the file stays.
            (Step::Both, None) => {
                self.take(item, report)?;
                Ok(taken(there.hash))
            }
            (Step::Both, Some(_)) if item.deleted => {
                self.send(path, all.next(&self.id), report).map(Some)
            }
            (Step::Both, Some(local)) => {
                let date = (modified_ms(&self.config_dir.join(path)), &local.hash);
                let theirs = (item.modified, &item.hash) > date;
                let remote = contents(item)?;
                if let Some(bytes) = joined(path, &local.bytes, &remote) {
                    // Sent by the next sync, as a change made here to what is there.
                    let one = Item {
                        hash: sha256(&bytes),
                        content: base64::engine::general_purpose::STANDARD.encode(&bytes),
                        ..item.clone()
                    };
                    self.take(&one, report)?;
                    return Ok(taken(there.hash));
                }
                let (stays, other) = match theirs {
                    true => (&remote, &local.bytes),
                    false => (&local.bytes, &remote),
                };
                // Before anything takes its place.
                let kept = keep(self.config_dir, &self.here, path, other, stays)?;
                report.conflicts.push(path.into());
                report.kept.push(kept);
                if theirs {
                    self.take(item, report)?;
                    return Ok(taken(there.hash));
                }
                self.send(path, all.next(&self.id), report).map(Some)
            }
        }
    }
}
