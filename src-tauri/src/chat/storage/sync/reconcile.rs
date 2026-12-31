//! Reconcile each local snapshot with the remote item and the last synced hash.

use super::{
    allowed, device_name, item_name, item_path, modified_ms, now_ms, read_local, remove_local_file,
    seal, write_item, Item, Place, Report, Snapshot, State, StoreError,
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
        local,
        snapshots,
    };
    let paths: BTreeSet<String> = files
        .snapshots
        .keys()
        .chain(remote_items.keys())
        .chain(state.synced.keys())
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
        let previous = state.synced.get(&path).map(String::as_str);
        match files.reconcile(&path, remote_items.get(&path), previous, report) {
            Ok(Some(hash)) => {
                state.synced.insert(path, hash);
            }
            Ok(None) => {
                state.synced.remove(&path);
            }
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

    /// Return the new baseline only after the chosen operation succeeds.
    fn reconcile(
        &self,
        path: &str,
        remote: Option<&Item>,
        previous: Option<&str>,
        report: &mut Report,
    ) -> Result<Option<String>, StoreError> {
        let snapshot = self.snapshots.get(path);
        let upload = |local: &Snapshot, report: &mut Report| {
            self.put(&Item {
                path: path.into(),
                hash: local.hash.clone(),
                modified: modified_ms(&self.config_dir.join(path)),
                device: self.device.clone(),
                deleted: false,
                content: base64::engine::general_purpose::STANDARD.encode(&local.bytes),
            })?;
            report.sent += 1;
            Ok(Some(local.hash.clone()))
        };
        let download = |item: &Item, report: &mut Report| {
            let expected = snapshot.map(|s| s.stored_hash.as_str());
            write_item(self.config_dir, item, expected)?;
            report.received += 1;
            Ok(Some(item.hash.clone()))
        };
        match (snapshot, remote) {
            (Some(local), None) => upload(local, report),
            (None, Some(item)) if !item.deleted => {
                if previous == Some(item.hash.as_str()) {
                    // Synced before and gone here: deleted on this device.
                    self.put(&Item {
                        path: path.into(),
                        hash: String::new(),
                        modified: now_ms(),
                        device: self.device.clone(),
                        deleted: true,
                        content: String::new(),
                    })?;
                    report.deleted += 1;
                    Ok(None)
                } else {
                    download(item, report)
                }
            }
            (None, _) => Ok(None),
            (Some(local), Some(item)) if item.deleted => {
                if previous == Some(local.hash.as_str()) {
                    remove_local_file(self.config_dir, path, &local.stored_hash)?;
                    report.deleted += 1;
                    Ok(None)
                } else {
                    // Changed here after it was deleted elsewhere: it comes back.
                    upload(local, report)
                }
            }
            (Some(local), Some(item)) => {
                if local.hash == item.hash {
                    Ok(Some(local.hash.clone()))
                } else if previous == Some(local.hash.as_str()) {
                    download(item, report)
                } else if previous == Some(item.hash.as_str()) {
                    upload(local, report)
                } else {
                    report.conflicts.push(path.into());
                    if item.modified > modified_ms(&self.config_dir.join(path)) {
                        download(item, report)
                    } else {
                        upload(local, report)
                    }
                }
            }
        }
    }
}
