//! Reconcile each local snapshot with the remote item and the last synced version.

use super::kept::{joined, keep, knowing_reads, stays_here, went_on, with_ours};
use super::versions::{step, Step, Version};
use super::whole;
use super::{
    allowed, contents, device_name, item_name, item_path, modified_ms, now_ms, read_local,
    remove_local_file, seal, write_item, Answering, Counts, Item, Place, Report, Snapshot, State,
    StoreError,
};
use crate::support::folder::is_link;
use base64::Engine as _;
use cortex_store::artifacts::ArtifactStore;
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::Path;

pub(super) fn apply(
    config_dir: &Path,
    remote: &Path,
    key: &[u8; 32],
    remote_items: &BTreeMap<String, Item>,
    answering: Answering<'_>,
    state: &mut State,
    report: &mut Report,
) {
    let places = Place::open(config_dir).and_then(|here| Ok((here, Place::open(remote)?)));
    let (here, shared) = match places {
        Ok(places) => places,
        Err(e) => return report.errors.push(format!("the sync folder: {e}")),
    };
    let (local, snapshots, damaged) = read_local(config_dir, &here, state, report);
    let files = Files {
        config_dir,
        here,
        shared,
        key,
        device: device_name(),
        id: state.device.clone(),
        local,
        snapshots,
        damaged,
    };
    let paths: BTreeSet<String> = files
        .snapshots
        .keys()
        .chain(files.damaged.keys())
        .chain(remote_items.keys())
        .chain(state.files.keys())
        .cloned()
        .collect();
    let skills = whole::skills_that_stay(&files.local, &files.snapshots, remote_items, state);
    let mut blobs = Vec::new();
    for path in paths {
        if let Some(local) = files.damaged.get(&path) {
            let there = remote_items.get(&path);
            answering.unless(&path, || files.mend(&path, local, there, state, report));
            continue;
        }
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
        let remote = remote_items.get(&path);
        let deletes = files.deletes(&path, remote, state);
        // Once every manifest is settled.
        if deletes && whole::is_blob(&path) {
            blobs.push(path);
            continue;
        }
        let stays = deletes
            && (whole::skill_of(&path).is_some_and(|skill| skills.contains(skill))
                || whole::is_named(config_dir, &path));
        // Said nowhere: the next sync does it, with what the reply added.
        let of = path.clone();
        answering.unless(&of, || files.settle(path, stays, remote, state, report));
    }
    let store = ArtifactStore::local(config_dir);
    if let Err(e) = store.complete_index() {
        report
            .errors
            .push(format!("the versions of agents and pages: {e}"));
    }
    if blobs.is_empty() {
        return;
    }
    store.with_blobs(|| {
        // The trees come first: they name the others.
        let first = whole::blob_paths(store.first_needed().blobs);
        let (trees, rest): (Vec<_>, Vec<_>) = blobs.into_iter().partition(|b| first.contains(b));
        for path in trees {
            let remote = remote_items.get(&path);
            files.settle(path, true, remote, state, report);
        }
        let needed = store.needed();
        let named = whole::blob_paths(needed.blobs);
        let (named, rest): (Vec<_>, Vec<_>) = rest.into_iter().partition(|b| named.contains(b));
        for path in named {
            let remote = remote_items.get(&path);
            files.settle(path, true, remote, state, report);
        }
        // These may be of an artifact that cannot be read: their deletion waits.
        if !rest.is_empty() && !needed.unread.is_empty() {
            report.unread = whole::from_here(config_dir, &needed.unread);
            return;
        }
        for path in rest {
            let remote = remote_items.get(&path);
            files.settle(path, false, remote, state, report);
        }
    });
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
    damaged: BTreeMap<String, Snapshot>,
}

impl Files<'_> {
    /// Whether reconciling `path` could delete it, here or in the shared folder.
    fn deletes(&self, path: &str, remote: Option<&Item>, state: &State) -> bool {
        let deleted = remote.is_some_and(|item| item.deleted);
        match self.snapshots.contains_key(path) {
            true => deleted,
            false => !deleted && state.files.get(path).is_some_and(|v| v.hash.is_some()),
        }
    }

    /// Sets the damaged file at `path` aside and takes the shared version, when that can be read. The
    /// damaged one is never sent: without a good version it stays as it is.
    fn mend(
        &self,
        path: &str,
        local: &Snapshot,
        remote: Option<&Item>,
        state: &mut State,
        report: &mut Report,
    ) {
        let good = remote.filter(|item| !item.deleted).and_then(|item| {
            let bytes = contents(item).ok()?;
            (!whole::is_damaged(path, &bytes)).then_some((item, bytes))
        });
        let Some((item, bytes)) = good else {
            return report.damaged.push(path.into());
        };
        let aside = keep(self.config_dir, &self.here, path, &local.bytes, &bytes);
        let done = aside.and_then(|aside| {
            write_item(self.config_dir, item, Some(&local.stored_hash)).map(|()| aside)
        });
        match done {
            Ok(aside) => {
                report.received += 1;
                report.mended.push(aside);
                let known = state.files.entry(path.into()).or_default();
                known.hash = Some(item.hash.clone());
                known.counts = known.counts.with(&item.counts);
            }
            Err(e) => report.errors.push(format!("{path}: {e}")),
        }
    }

    /// Whether `item` has a version that is new to this device and damaged, as an earlier Cortex
    /// sends it.
    fn is_damaged_there(&self, item: &Item, known: &Version) -> bool {
        let here = self.snapshots.get(&item.path).map(|l| &l.hash);
        let is_new = ![here, known.hash.as_ref()].contains(&Some(&item.hash));
        !item.deleted
            && is_new
            && contents(item).is_ok_and(|bytes| whole::is_damaged(&item.path, &bytes))
    }

    /// Reconciles `path` and notes the version that is then the last synced one. What something
    /// here still needs `stays`: no deletion of it is taken or sent.
    fn settle(
        &self,
        path: String,
        stays: bool,
        remote: Option<&Item>,
        state: &mut State,
        report: &mut Report,
    ) {
        let known = state.files.get(&path).cloned().unwrap_or_default();
        let done = match (stays, self.snapshots.contains_key(&path), remote) {
            // Ours takes its place, also on the device that sent it.
            (_, true, Some(item)) if self.is_damaged_there(item, &known) => {
                let all = known.counts.with(&item.counts);
                self.send(&path, all.next(&self.id), report).map(Some)
            }
            (_, false, Some(item)) if self.is_damaged_there(item, &known) => {
                let why = "the copy in the sync folder is damaged, so it was not taken";
                report.errors.push(format!("{path}: {why}"));
                Ok(None)
            }
            (true, true, Some(item)) if item.deleted => {
                let all = known.counts.with(&item.counts);
                self.send(&path, all.next(&self.id), report).map(Some)
            }
            (true, false, Some(item)) if !item.deleted => self.take(item, report).map(|()| {
                Some(Version {
                    hash: Some(item.hash.clone()),
                    counts: known.counts.with(&item.counts),
                })
            }),
            // It is nowhere: that is not for the other devices to repeat.
            (true, false, _) => Ok(None),
            _ => self.reconcile(&path, remote, &known, report),
        };
        match done {
            Ok(Some(version)) => {
                state.files.insert(path, version);
            }
            Ok(None) => {}
            Err(e) => report.errors.push(format!("{path}: {e}")),
        }
    }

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
        let there = remote.map(Version::of);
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
                // A device that never synced this has no say in what the others use.
                let joins = *known == Version::default();
                let theirs =
                    (item.modified, &item.hash) > date || joins && path == "chat/instructions.json";
                let remote = contents(item)?;
                let list = (joins || stays_here(path))
                    .then(|| with_ours(path, &remote, &local.bytes))
                    .flatten();
                if let Some((bytes, differs)) = list {
                    if differs {
                        let kept = keep(self.config_dir, &self.here, path, &local.bytes, &remote)?;
                        report.conflicts.push(path.into());
                        report.kept.push(kept);
                    }
                    self.take(&item.holding(&bytes), report)?;
                    return Ok(taken(there.hash));
                }
                if let Some(bytes) = joined(path, &local.bytes, &remote) {
                    // Sent by the next sync, as a change made here to what is there.
                    self.take(&item.holding(&bytes), report)?;
                    return Ok(taken(there.hash));
                }
                let went_on = went_on(path, &local.bytes, &remote);
                let theirs = match went_on {
                    Some(Ordering::Greater) => false,
                    Some(Ordering::Less) => true,
                    Some(Ordering::Equal) | None => theirs,
                };
                let (stays, other) = match theirs {
                    true => (&remote, &local.bytes),
                    false => (&local.bytes, &remote),
                };
                if went_on.is_none() {
                    // Before anything takes its place.
                    let reads = knowing_reads(path, other, stays);
                    let other = reads.as_ref().unwrap_or(other);
                    let kept = keep(self.config_dir, &self.here, path, other, stays)?;
                    report.conflicts.push(path.into());
                    report.kept.push(kept);
                }
                if let Some(bytes) = knowing_reads(path, stays, other) {
                    // Sent by the next sync, as above.
                    self.take(&item.holding(&bytes), report)?;
                    return Ok(taken(there.hash));
                }
                if theirs {
                    self.take(item, report)?;
                    return Ok(taken(there.hash));
                }
                self.send(path, all.next(&self.id), report).map(Some)
            }
        }
    }
}
