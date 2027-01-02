//! Encrypted sync between devices (Osaurus's): conversations, agents, knowledge, memories,
//! projects, artifacts (canvases) and skills kept the same on each computer through a folder that
//! a sync service mirrors (Syncthing, Nextcloud, Dropbox, iCloud Drive, OneDrive…).
//!
//! Nothing is written there in the clear. Each file becomes one item, `items/<id>.cortex`, sealed
//! with XChaCha20-Poly1305 under a key derived from the user's passphrase (Argon2id, with a salt
//! kept in the folder's `keycheck.json`, which also tells a wrong passphrase from a right one).
//! The item's name is a keyed hash of its path, so file names and folder layout stay hidden too.
//!
//! Each device remembers the version it last synced of every path (`chat/sync-state.json`, never
//! synced) and counts its own changes ([`versions`]). A copy that came after ours is taken and one
//! that came before is not; when neither did, both are kept ([`kept`]) and the report says so.
//! Deleting leaves a tombstone, so a deletion reaches the other devices instead of the file coming
//! back; a deleted conversation goes to their trash.

use crate::support::error::StoreError;
use crate::support::settings_file::{self, Storage};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

use base64::Engine as _;
use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use log::{info, warn};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

mod answering;
mod kept;
mod place;
mod reconcile;
mod report;
mod versions;
mod whole;

use answering::Answering;
use place::{local_files, named, too_much, Place, MAX_FILE, MAX_ITEM, TOO_LARGE, TOO_MUCH};
pub use report::{Report, Totals};
use versions::{Counts, State};

/// The folder Cortex makes inside the chosen one.
pub const DIR_NAME: &str = "Cortex Sync";
/// In it, the folder of the items.
const ITEMS: &str = "items";
const MAGIC: &[u8] = b"CRTXSYNC1";
const CHECK_TEXT: &[u8] = b"cortex-sync-check";
const PASSPHRASE: &str = "sync:passphrase";

/// Device settings (not synced).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// The folder the sync service mirrors; Cortex works in `<folder>/Cortex Sync`.
    pub folder: Option<String>,
    /// Minutes between automatic syncs; 0 syncs only when asked.
    pub every_minutes: u32,
    pub last_sync: Option<chrono::DateTime<chrono::Utc>>,
    /// How much the last sync did; `None` also after a Cortex that kept it as a sentence.
    pub last_totals: Option<Totals>,
    /// What the last sync left out because it is a link, for the card in Settings.
    pub last_links: Vec<String>,
    /// What was kept of the files that two devices changed, the last time there were any.
    pub last_kept: Vec<String>,
    /// Files in the sync folder that are not Cortex's: left alone.
    pub last_extra: Vec<String>,
    /// Folders of the artifacts that could not be read whole, when deletions wait for them.
    pub last_unread: Vec<String>,
    /// Damaged files here that the last sync left as they are and did not send.
    pub last_damaged: Vec<String>,
    /// Where damaged files were set aside, the last time a good copy took the place of any.
    pub last_mended: Vec<String>,
    /// Why something did not sync the last time.
    pub last_errors: Vec<String>,
}

/// One synced file, as sealed in its item.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
struct Item {
    path: String,
    hash: String,
    /// Milliseconds since the epoch, of the edit (or deletion) this item carries.
    modified: i64,
    device: String,
    deleted: bool,
    /// The changes it is based on, its own included; none from an earlier Cortex.
    #[serde(default)]
    counts: Counts,
    /// Base64 of the file; empty for a deletion.
    content: String,
}

impl Item {
    /// The same item with other contents.
    fn holding(&self, bytes: &[u8]) -> Self {
        Self {
            hash: sha256(bytes),
            content: base64::engine::general_purpose::STANDARD.encode(bytes),
            ..self.clone()
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct KeyCheck {
    version: u32,
    salt: String,
    check: String,
}

fn settings_path(config_dir: &Path) -> PathBuf {
    config_dir.join("chat").join("sync.json")
}

fn state_path(config_dir: &Path) -> PathBuf {
    config_dir.join("chat").join("sync-state.json")
}

/// Where the versions that sync set aside are.
pub(in crate::chat) fn kept_folder(config_dir: &Path) -> PathBuf {
    config_dir.join(kept::FOLDER)
}

pub fn settings(config_dir: &Path) -> Settings {
    read(&settings_path(config_dir)).unwrap_or_default()
}

/// The settings for the window, with the titles of the artifacts that they name.
pub(in crate::chat) fn shown_settings(config_dir: &Path) -> Settings {
    let mut s = settings(config_dir);
    for artifact in &mut s.last_unread {
        *artifact = whole::title_of(config_dir, artifact);
    }
    s
}

pub(in crate::chat) fn save_settings(config_dir: &Path, s: &Settings) -> Result<(), StoreError> {
    crate::chat::store::write_json(&settings_path(config_dir), s)
}

fn read<T: for<'de> Deserialize<'de>>(path: &Path) -> Option<T> {
    serde_json::from_str(&crate::chat::at_rest::read_to_string(path).ok()?).ok()
}

/// Stage exactly the supplied bytes beside the destination, ready for rename.
fn stage(path: &Path, bytes: &[u8]) -> io::Result<tempfile::NamedTempFile> {
    let parent = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
    std::fs::create_dir_all(parent)?;
    let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
    tmp.write_all(bytes)?;
    Ok(tmp)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn sha256(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

// ---- keys ----------------------------------------------------------------------------------

/// The key from the passphrase and salt (Argon2id). Slow on purpose, and done once a sync, on a
/// thread of its own.
fn derive(passphrase: &str, salt: &[u8]) -> Result<[u8; 32], StoreError> {
    let mut key = [0u8; 32];
    argon2::Argon2::default()
        .hash_password_into(passphrase.as_bytes(), salt, &mut key)
        .map_err(|e| StoreError::Invalid(format!("could not derive the sync key: {e}")))?;
    Ok(key)
}

fn seal(key: &[u8; 32], plain: &[u8]) -> Result<Vec<u8>, StoreError> {
    let cipher = XChaCha20Poly1305::new(key.into());
    let mut nonce = [0u8; 24];
    rand::fill(&mut nonce);
    let sealed = cipher
        .encrypt(XNonce::from_slice(&nonce), plain)
        .map_err(|_| StoreError::Invalid("could not encrypt".into()))?;
    Ok([MAGIC, &nonce[..], &sealed].concat())
}

fn open(key: &[u8; 32], data: &[u8]) -> Result<Vec<u8>, StoreError> {
    let rest = data
        .strip_prefix(MAGIC)
        .ok_or_else(|| StoreError::Invalid("not a Cortex sync file".into()))?;
    if rest.len() < 24 {
        return Err(StoreError::Invalid("a sync file is cut short".into()));
    }
    let (nonce, sealed) = rest.split_at(24);
    XChaCha20Poly1305::new(key.into())
        .decrypt(XNonce::from_slice(nonce), sealed)
        .map_err(|_| StoreError::Invalid("wrong passphrase, or a damaged sync file".into()))
}

/// The item's file name: a keyed hash of the path, so the folder shows no names.
fn item_name(key: &[u8; 32], path: &str) -> String {
    let mut h = Sha256::new();
    h.update(key);
    h.update(path.as_bytes());
    format!("{}.cortex", &hex(&h.finalize())[..40])
}

/// Whether Cortex names items like this. A sync service gives another name to the copy it sets
/// aside when two devices wrote one item: that version is still on the device that wrote it.
fn is_item_name(name: &str) -> bool {
    name.strip_suffix(".cortex")
        .is_some_and(|id| id.len() == 40 && id.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// Where the item with that file name is in the shared folder.
fn item_path(name: &str) -> String {
    format!("{ITEMS}/{name}")
}

/// A later local conversion could wrap the sync envelope a second time. Check
/// the actual directory too, since the chosen folder or `items` may be a link.
fn check_sync_dir(dir: &Path) -> Result<(), StoreError> {
    let resolved = dir.canonicalize().map_err(|e| StoreError::read(dir, e))?;
    for chat in resolved.ancestors().filter(|p| p.ends_with("chat")) {
        // The mode lock still identifies a profile whose marker was lost.
        let Some(root) = chat.parent() else { continue };
        for marker in [
            chat.join("encryption.json"),
            root.join(".at-rest-mode.lock"),
        ] {
            if marker
                .try_exists()
                .map_err(|e| StoreError::read(&marker, e))?
            {
                return Err(StoreError::Invalid(
                    "Choose a sync folder outside the chat data folder.".into(),
                ));
            }
        }
    }
    Ok(())
}

fn prepare_items(remote: &Path) -> Result<PathBuf, StoreError> {
    // Reject a new store under a managed tree before creating anything there.
    if let Some(parent) = remote.ancestors().find(|p| p.exists()) {
        check_sync_dir(parent)?;
    }
    let items = remote.join(ITEMS);
    std::fs::create_dir_all(&items).map_err(|e| StoreError::write(&items, e))?;
    check_sync_dir(remote)?;
    check_sync_dir(&items)?;
    let kind = items.symlink_metadata();
    if kind.is_ok_and(|m| m.file_type().is_symlink()) {
        return Err(StoreError::Invalid(
            "The folder “items” in the sync folder is a link. Choose another sync folder.".into(),
        ));
    }
    Ok(items)
}

/// Opens the sync folder with `passphrase`: the first device sets it up, the others must give
/// the same passphrase.
pub(crate) fn unlock(remote: &Path, passphrase: &str) -> Result<[u8; 32], StoreError> {
    if passphrase.chars().count() < 8 {
        return Err(StoreError::Invalid(
            "Use a passphrase of at least 8 characters.".into(),
        ));
    }
    let check_path = remote.join("keycheck.json");
    let items = prepare_items(remote)?;
    let b64 = base64::engine::general_purpose::STANDARD;
    // Older versions could wrap a check inside the local profile. Keep reading
    // it, and never replace an unreadable check as though this were a new store.
    if let Some(check) = settings_file::read_json::<KeyCheck>(&check_path, Storage::Sealed)? {
        let salt = b64.decode(&check.salt).map_err(|e| {
            StoreError::Invalid(format!("the sync folder's key check is damaged: {e}"))
        })?;
        let key = derive(passphrase, &salt)?;
        let sealed = b64.decode(&check.check).map_err(|e| {
            StoreError::Invalid(format!("the sync folder's key check is damaged: {e}"))
        })?;
        return match open(&key, &sealed) {
            Ok(text) if text == CHECK_TEXT => Ok(key),
            _ => Err(StoreError::Invalid(
                "That passphrase does not open this sync folder. Use the one set on your other device."
                    .into(),
            )),
        };
    }
    // A missing check in a populated store may just be a delayed sync. A new
    // salt here would strand the existing items under the old key.
    for entry in std::fs::read_dir(&items).map_err(|e| StoreError::read(&items, e))? {
        let entry = entry.map_err(|e| StoreError::read(&items, e))?;
        if entry.path().extension().is_some_and(|ext| ext == "cortex") {
            return Err(StoreError::Invalid(
                "The sync folder's key check is missing.".into(),
            ));
        }
    }
    let mut salt = [0u8; 16];
    rand::fill(&mut salt);
    let key = derive(passphrase, &salt)?;
    let check = KeyCheck {
        version: 1,
        salt: b64.encode(salt),
        check: b64.encode(seal(&key, CHECK_TEXT)?),
    };
    // Two clients can both see an empty folder while deriving their keys.
    // Only the first may publish its check, always as portable JSON.
    let bytes = serde_json::to_vec_pretty(&check).map_err(|source| StoreError::Encode {
        path: check_path.clone(),
        source,
    })?;
    stage(&check_path, &bytes)
        .map_err(|e| StoreError::write(&check_path, e))?
        .persist_noclobber(&check_path)
        .map_err(|e| StoreError::write(&check_path, e.error))?;
    Ok(key)
}

// ---- what syncs ----------------------------------------------------------------------------

/// Whether a path from the sync folder may be written here: only the kinds of files that sync,
/// and never outside the config folder.
fn allowed(path: &str) -> bool {
    let safe = !path
        .split('/')
        .any(|p| p.is_empty() || p == "." || p == ".." || p.contains('\\'))
        && !path.contains(':');
    safe && !path.ends_with(cortex_store::artifacts::APP_DATA)
        && (matches!(
            path,
            "chat/agents.json"
                | "chat/memories.json"
                | "chat/knowledge.json"
                | "chat/projects.json"
                | "chat/instructions.json"
        ) || (path.starts_with("chat/conversations/")
            && path.ends_with(".json")
            && path.matches('/').count() == 2)
            || path.starts_with("chat/agents/")
            || path.starts_with("chat/artifact-store/")
            || path.starts_with("chat/canvases/")
            || path.starts_with("skills/"))
}

// ---- the sync itself -----------------------------------------------------------------------

fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

fn modified_ms(path: &Path) -> i64 {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .map(|t| chrono::DateTime::<chrono::Utc>::from(t).timestamp_millis())
        .unwrap_or_else(now_ms)
}

fn device_name() -> String {
    hostname().unwrap_or_else(|| std::env::consts::OS.to_string())
}

fn hostname() -> Option<String> {
    std::env::var("HOSTNAME")
        .ok()
        .or_else(|| std::env::var("COMPUTERNAME").ok())
        .or_else(|| crate::chat::at_rest::read_to_string("/etc/hostname").ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// [`sync_with`] with nothing answering.
#[cfg(test)]
pub(in crate::chat) fn sync_once(config_dir: &Path, remote: &Path, key: &[u8; 32]) -> Report {
    let answering = Answering {
        here: None,
        elsewhere: &HashSet::new(),
    };
    sync_with(config_dir, remote, key, answering)
}

/// Syncs the config folder with `<folder>/Cortex Sync` under `key`.
fn sync_with(config_dir: &Path, remote: &Path, key: &[u8; 32], answering: Answering<'_>) -> Report {
    let mut report = Report::default();
    // Also protect the local chat tree before a profile has been initialized.
    if remote.starts_with(config_dir.join("chat")) {
        report
            .errors
            .push("Choose a sync folder outside the chat data folder.".into());
        return report;
    }
    // Don't infer deletions or conflicts from an unreadable baseline. A
    // profile may also have become locked since the sync was scheduled.
    let state_file = state_path(config_dir);
    let baseline = crate::chat::at_rest::with_stored_bytes(&state_file, &[], |_| Ok(()))
        .map_err(|e| StoreError::write(&state_file, e))
        .and_then(|()| settings_file::read_json::<State>(&state_file, Storage::Sealed));
    let previous = match baseline {
        Ok(state) => state,
        Err(e) => {
            report.errors.push(format!("the sync state: {e}"));
            return report;
        }
    };
    if let Err(e) = prepare_items(remote) {
        report.errors.push(format!("the sync folder: {e}"));
        return report;
    }
    let store = match settings_file::read_json::<KeyCheck>(
        &remote.join("keycheck.json"),
        Storage::Sealed,
    ) {
        Ok(Some(check)) => check.salt,
        Ok(None) => {
            report
                .errors
                .push("The sync folder's key check is missing.".into());
            return report;
        }
        Err(e) => {
            report.errors.push(format!("the sync folder: {e}"));
            return report;
        }
    };
    let mut state = State::of(previous, store, versions::mark_of(config_dir));

    let remote_items = read_remote(remote, key, &mut report);
    if !report.errors.is_empty() {
        // A failed read would otherwise look like an absent remote version,
        // allowing a local upload to replace the unreadable item.
        return report;
    }

    reconcile::apply(
        config_dir,
        remote,
        key,
        &remote_items,
        answering,
        &mut state,
        &mut report,
    );
    if let Err(e) = crate::chat::store::write_json(&state_file, &state) {
        report.errors.push(format!("the sync state: {e}"));
    }
    report
}

/// What the sync folder holds, by path. Items this key did not write, or that are not where
/// their path puts them, are errors; files with other names are passed over and named.
fn read_remote(remote: &Path, key: &[u8; 32], report: &mut Report) -> BTreeMap<String, Item> {
    let mut remote_items: BTreeMap<String, Item> = BTreeMap::new();
    let opened = Place::open(remote).and_then(|place| {
        let entries = place.folder().hold(Path::new(ITEMS))?.list()?;
        // By name: what is left out or fails is shown, and each disk has an order of its own.
        let mut entries: Vec<_> = entries.collect();
        entries.sort_by_key(|entry| entry.as_ref().ok().map(|e| e.file_name()));
        Ok((place, entries))
    });
    let (place, entries) = match opened {
        Ok(opened) => opened,
        Err(e) => {
            report.errors.push(format!("the sync folder: {e}"));
            return remote_items;
        }
    };
    if too_much(&entries) {
        report.errors.push(TOO_MUCH.into());
        return remote_items;
    }
    for entry in entries {
        let e = match entry {
            Ok(e) => e,
            Err(e) => {
                report.errors.push(format!("the sync folder: {e}"));
                break;
            }
        };
        let name = e.file_name().to_string_lossy().into_owned();
        if !name.ends_with(".cortex") {
            continue;
        }
        if !is_item_name(&name) {
            report.extra.push(name);
            continue;
        }
        let path = e.path();
        let stored = place.read(&item_path(&name), MAX_ITEM);
        if (stored.as_ref()).is_err_and(|e| e.kind() == io::ErrorKind::FileTooLarge) {
            report.errors.push(format!("{name}: {TOO_LARGE}"));
            continue;
        }
        let item = stored
            // An older version could wrap an item with the local key.
            .and_then(crate::chat::at_rest::open_bytes)
            .map_err(|err| StoreError::read(&path, err))
            .and_then(|d| open(key, &d))
            .and_then(|p| {
                serde_json::from_slice::<Item>(&p).map_err(|source| StoreError::Parse {
                    path: path.clone(),
                    source,
                })
            });
        match item {
            Ok(item) if item_name(key, &item.path) == name => match allowed(&item.path) {
                true => {
                    remote_items.insert(item.path.clone(), item);
                }
                // Of a newer Cortex: not one to delete.
                false => info!("sync: {name} is of a kind that this version does not sync"),
            },
            // It is in the place of another item, which must not be taken for a missing one.
            Ok(item) => report
                .errors
                .push(format!("{} is not where it belongs; left alone", item.path)),
            Err(err) => report
                .errors
                .push(format!("an item could not be read ({err})")),
        }
    }
    remote_items
}

struct Snapshot {
    hash: String,
    bytes: Vec<u8>,
    stored_hash: String,
}

impl Snapshot {
    fn read(root: &Path, path: &Path) -> io::Result<Self> {
        use crate::chat::at_rest;
        let rel = path
            .strip_prefix(root)
            .map_err(|_| io::ErrorKind::InvalidInput)?;
        let stored = Place::open(root)?.read(&named(rel), MAX_FILE)?;
        at_rest::check(path)?;
        // Derive both hashes from one read. open_bytes alone doesn't check
        // which profile owns the cached key.
        let sealed = stored.starts_with(at_rest::MAGIC);
        if sealed && at_rest::held_key_for(root).is_none() {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "the profile key is unavailable",
            ));
        }
        let stored_hash = sha256(&stored);
        let bytes = at_rest::open_bytes(stored)?;
        let hash = if sealed {
            sha256(&bytes)
        } else {
            stored_hash.clone()
        };
        Ok(Self {
            hash,
            bytes,
            stored_hash,
        })
    }
}

/// The files that sync on this device, each one's hash and contents, and those that are damaged.
fn read_local(
    config_dir: &Path,
    place: &Place,
    state: &State,
    report: &mut Report,
) -> (
    BTreeSet<String>,
    BTreeMap<String, Snapshot>,
    BTreeMap<String, Snapshot>,
) {
    let local = local_files(place, report);
    let (mut local_hashes, mut damaged) = (BTreeMap::new(), BTreeMap::new());
    for rel in &local {
        match Snapshot::read(config_dir, &config_dir.join(rel)) {
            Ok(snapshot) => {
                // Check the exact version we would upload or move to trash.
                if rel.starts_with("chat/conversations/")
                    && serde_json::from_slice::<serde_json::Value>(&snapshot.bytes)
                        .is_ok_and(|v| v.get("temporary").and_then(|t| t.as_bool()) == Some(true))
                {
                    continue;
                }
                if let Some(folder) = whole::damaged(rel, &snapshot.bytes) {
                    report.unread.push(folder.into());
                    continue;
                }
                // Opening every stored file of the artifacts takes long: only what is new here.
                let known = state.files.get(rel).and_then(|v| v.hash.as_ref());
                let passes = whole::is_blob(rel)
                    && known == Some(&snapshot.hash)
                    && !snapshot.bytes.is_empty();
                if !passes && whole::is_damaged(rel, &snapshot.bytes) {
                    match whole::is_blob(rel) {
                        true => report.errors.push(format!("{rel}: it is damaged")),
                        false => drop(damaged.insert(rel.clone(), snapshot)),
                    }
                    continue;
                }
                local_hashes.insert(rel.clone(), snapshot);
            }
            Err(e) => report.errors.push(format!("{rel}: {e}")),
        }
    }
    (local, local_hashes, damaged)
}

/// What the file in `item` holds, after checking its hash.
fn contents(item: &Item) -> Result<Vec<u8>, StoreError> {
    let b64 = base64::engine::general_purpose::STANDARD;
    let bytes = b64
        .decode(&item.content)
        .map_err(|e| StoreError::Invalid(format!("its contents are not base64: {e}")))?;
    if sha256(&bytes) != item.hash {
        return Err(StoreError::Invalid(
            "its contents do not match its hash".into(),
        ));
    }
    // Sync transports the opened file. A device's at-rest envelope here
    // would be unreadable on another device, even after local decryption.
    if bytes.starts_with(crate::chat::at_rest::MAGIC) {
        return Err(StoreError::Invalid(
            "The sync item contains device-encrypted data.".into(),
        ));
    }
    Ok(bytes)
}

/// Writes an item from the sync folder into the config folder; an overwritten conversation keeps
/// a backup.
fn write_item(config_dir: &Path, item: &Item, expected: Option<&str>) -> Result<(), StoreError> {
    let bytes = contents(item)?;
    let target = config_dir.join(&item.path);
    let place = Place::open(config_dir).map_err(|e| StoreError::write(&target, e))?;
    // An overwritten conversation keeps a backup, as any other change does.
    // What a link leads to is not copied: the write below refuses it.
    if expected.is_some()
        && item.path.starts_with("chat/conversations/")
        && place.folder().hold(Path::new(&item.path)).is_ok()
    {
        crate::chat::backup::before_overwrite(config_dir, &target);
    }
    crate::chat::at_rest::with_stored_bytes(&target, &bytes, |stored| {
        // Compared on disk, without re-entering at_rest under its publication lock.
        place.check(&item.path, expected)?;
        place.replace(&item.path, stored)
    })
    .map_err(|e| StoreError::write(&target, e))
}

/// Removes a file deleted on another device; a conversation goes to the trash.
fn remove_local_file(config_dir: &Path, rel: &str, expected: &str) -> Result<(), StoreError> {
    let path = config_dir.join(rel);
    let place = Place::open(config_dir).map_err(|e| StoreError::write(&path, e))?;
    if let Some(id) = rel
        .strip_prefix("chat/conversations/")
        .and_then(|n| n.strip_suffix(".json"))
    {
        return crate::chat::store::trash_synced_conversation(config_dir, id, |_| {
            // The trash is not to be a link either.
            place.folder().make_folders(Path::new("chat/trash"))?;
            place.check(rel, Some(expected))
        })
        .inspect(|()| crate::chat::traces::clear_reasons(config_dir, Some(id)));
    }
    crate::chat::at_rest::with_stored_bytes(&path, &[], |_| {
        place.check(rel, Some(expected))?;
        place.remove(rel)
    })
    .map_err(|e| StoreError::write(&path, e))
}

// ---- passphrase and running ----------------------------------------------------------------

pub(in crate::chat) async fn passphrase() -> Result<Option<String>, StoreError> {
    crate::chat::secrets::local()?
        .load(PASSPHRASE)
        .await
        .map_err(StoreError::Keychain)
}

pub(in crate::chat) async fn set_passphrase(value: Option<&str>) -> Result<(), StoreError> {
    let store = crate::chat::secrets::local()?;
    match value {
        Some(v) => store.store(PASSPHRASE, v).await,
        None => store.delete(PASSPHRASE).await,
    }
    .map_err(StoreError::Keychain)
}

/// Where Cortex works for a chosen folder: the folder's own `Cortex Sync`, or, when the choice is
/// a `Cortex Sync` folder or inside one (its `items`), that folder, so picking a folder one level
/// too deep never starts a second, separate store.
pub(in crate::chat) fn remote_dir(folder: &str) -> PathBuf {
    let folder = PathBuf::from(folder);
    folder
        .ancestors()
        .find(|a| a.file_name().is_some_and(|n| n == DIR_NAME))
        .map(Path::to_path_buf)
        .unwrap_or_else(|| folder.join(DIR_NAME))
}

/// One sync at a time, however it was started (by hand or on the schedule). Kept in the app's
/// state: `state.part::<Syncing>()`.
#[derive(Default)]
pub struct Syncing(tokio::sync::Mutex<()>);

/// The chats that another process on a data folder is answering (`live_runs::live_conversations`).
pub(crate) type Elsewhere = fn(&Path) -> HashSet<String>;

/// One sync with the saved settings and passphrase; the report is also saved.
pub(crate) async fn run(
    app: &tauri::AppHandle,
    config_dir: &Path,
    elsewhere: Elsewhere,
) -> Result<Report, StoreError> {
    use tauri::Manager as _;
    let syncing = app.state::<crate::chat::ChatState>().part::<Syncing>();
    let _one_at_a_time = syncing.0.lock().await;
    let mut s = settings(config_dir);
    let folder = s
        .folder
        .clone()
        .ok_or_else(|| StoreError::Invalid("Choose a sync folder first.".into()))?;
    let phrase = passphrase()
        .await?
        .ok_or_else(|| StoreError::Invalid("Set the sync passphrase first.".into()))?;
    let dir = config_dir.to_path_buf();
    let app = app.clone();
    let report = tokio::task::spawn_blocking(move || {
        let remote = remote_dir(&folder);
        let state = app.state::<crate::chat::ChatState>();
        let answering = Answering {
            here: Some(&*state),
            elsewhere: &elsewhere(&dir),
        };
        unlock(&remote, &phrase).map(|key| sync_with(&dir, &remote, &key, answering))
    })
    .await
    .map_err(|e| StoreError::Invalid(e.to_string()))??;
    s.last_sync = Some(chrono::Utc::now());
    s.last_totals = Some(report.totals());
    s.last_links = report.links.clone();
    s.last_extra = report.extra.clone();
    s.last_unread = report.unread.clone();
    s.last_errors = report.errors.clone();
    s.last_damaged = report.damaged.clone();
    if !report.mended.is_empty() {
        s.last_mended = report.mended.clone();
    }
    if !report.kept.is_empty() {
        s.last_kept = report.kept.clone();
    }
    save_settings(config_dir, &s)?;
    info!("sync: {}", report.summary());
    for e in &report.errors {
        warn!("sync: {e}");
    }
    for path in report.damaged.iter().chain(&report.mended) {
        warn!("sync: {path} is damaged");
    }
    Ok(report)
}

/// Syncs in the background every few minutes, as set; tells the window when something arrived.
pub(crate) fn start(app: tauri::AppHandle, elsewhere: Elsewhere) {
    use tauri::Emitter;
    tauri::async_runtime::spawn(async move {
        let Ok(config_dir) = crate::settings::get_config_dir(&app) else {
            return;
        };
        // A first sync shortly after start, then on the chosen interval.
        tokio::time::sleep(std::time::Duration::from_secs(20)).await;
        loop {
            let every = settings(&config_dir).every_minutes;
            if every > 0 && settings(&config_dir).folder.is_some() {
                match run(&app, &config_dir, elsewhere).await {
                    Ok(report) => {
                        if report.received + report.deleted + report.kept.len() > 0 {
                            let _ = app.emit("chat://synced", report.totals());
                        }
                        if !report.kept.is_empty() {
                            let _ = app.emit("chat://sync-kept", report.kept.len());
                        }
                    }
                    Err(e) => warn!("sync: {e}"),
                }
            }
            tokio::time::sleep(std::time::Duration::from_secs(60 * u64::from(every.max(1)))).await;
        }
    });
}

#[cfg(test)]
mod damaged_tests;
#[cfg(test)]
mod order_tests;
#[cfg(test)]
mod whole_tests;

#[cfg(test)]
mod tests {
    use super::*;

    pub(super) fn device(files: &[(&str, &str)]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for (rel, text) in files {
            let p = dir.path().join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            crate::chat::at_rest::write(p, text).unwrap();
        }
        dir
    }

    pub(super) fn text(dir: &Path, rel: &str) -> Option<String> {
        crate::chat::at_rest::read_to_string(dir.join(rel)).ok()
    }

    #[test]
    fn a_message_that_sync_moved_is_not_taken_for_the_one_shown() {
        use crate::chat::store;
        use base64::Engine as _;
        use rig_core::completion::message::Message;
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let mut chat = store::Conversation::new("c1".into(), None, None);
        for (i, text) in ["a", "b", "c"].iter().enumerate() {
            chat.messages.push(Message::user(*text));
            chat.messages.push(Message::assistant(*text));
            let at = chrono::Utc::now() + chrono::Duration::seconds(i as i64);
            chat.times.push((2 * i, at));
        }
        store::save_conversation(root, &chat).unwrap();
        // The window shows b, at 2.
        let turn = store::view(&chat).turns.swap_remove(2);
        let shown = store::Shown {
            index: turn.index,
            time: turn.time,
            text: "b".into(),
        };
        // Another device deleted a.
        store::delete_exchange(&mut chat, 0).unwrap();
        let rel = "chat/conversations/c1.json";
        let bytes = serde_json::to_vec(&chat).unwrap();
        let item = Item {
            path: rel.into(),
            hash: sha256(&bytes),
            modified: now_ms(),
            device: "remote".into(),
            deleted: false,
            counts: Counts::default(),
            content: base64::engine::general_purpose::STANDARD.encode(&bytes),
        };
        let here = Snapshot::read(root, &root.join(rel)).unwrap();
        write_item(root, &item, Some(&here.stored_hash)).unwrap();
        let refused: Result<(), StoreError> = store::edit_conversation(root, "c1", |chat| {
            store::check_shown(chat, &[&shown])?;
            store::delete_exchange(chat, 2)
        });
        assert_eq!(refused.unwrap_err().to_string(), store::CHAT_CHANGED);
        let now = store::load_conversation(root, "c1").unwrap();
        assert_eq!(now.messages, chat.messages);
    }

    #[test]
    fn sync_rejects_stale_downloads_and_tombstones() {
        use base64::Engine as _;
        for rel in ["chat/memories.json", "chat/conversations/c1.json"] {
            let dir = device(&[(rel, "[1]")]);
            let root = dir.path();
            let path = root.join(rel);
            let item = Item {
                path: rel.into(),
                hash: sha256(b"[2]"),
                modified: now_ms(),
                device: "remote".into(),
                deleted: false,
                counts: Counts::default(),
                content: base64::engine::general_purpose::STANDARD.encode(b"[2]"),
            };
            let scanned = Snapshot::read(root, &path).unwrap();
            crate::chat::at_rest::write(&path, "[3]").unwrap();
            assert!(write_item(root, &item, Some(&scanned.stored_hash)).is_err());
            assert!(write_item(root, &item, None).is_err());
            assert!(remove_local_file(root, rel, &scanned.stored_hash).is_err());
            assert_eq!(text(root, rel).as_deref(), Some("[3]"));
            assert!(!root.join("chat/trash/c1.json").exists());
            let current = Snapshot::read(root, &path).unwrap();
            let since = chrono::Utc::now() - chrono::Duration::hours(1);
            let reasons = || crate::chat::traces::rating_reasons(root, since).len();
            crate::chat::traces::feedback(root, "c1", 1, -1, None, None);
            crate::chat::traces::feedback_reason(root, "c1", 1, "wrong year");
            assert_eq!(reasons(), 1);
            remove_local_file(root, rel, &current.stored_hash).unwrap();
            if rel.contains("conversations/") {
                assert_eq!(reasons(), 0, "they go with the chat");
                assert_eq!(text(root, "chat/trash/c1.json").as_deref(), Some("[3]"));
            }
            assert!(write_item(root, &item, Some(&current.stored_hash)).is_err());
            assert!(!path.exists());
            write_item(root, &item, None).unwrap();
            assert_eq!(text(root, rel).as_deref(), Some("[2]"));
        }
    }

    #[test]
    fn sync_keeps_remote_ciphertext_independent_of_profile_mode() {
        use crate::chat::at_rest;
        use base64::Engine as _;
        if !crate::chat::audit::isolated("sync_keeps_remote_ciphertext_independent_of_profile_mode")
        {
            return;
        }
        let dir = device(&[("chat/memories.json", "[1]")]);
        let root = dir.path();
        at_rest::enable_with(root, [37; 32]).unwrap();
        // Inside the profile, but outside the converted tree: a mistaken local
        // write here would add the device's envelope to the shared item.
        let remote = root.join(DIR_NAME);
        let key = unlock(&remote, "synthetic sync fixture").unwrap();
        let check = std::fs::read(remote.join("keycheck.json")).unwrap();
        assert!(serde_json::from_slice::<KeyCheck>(&check).is_ok());
        let report = sync_once(root, &remote, &key);
        assert_eq!(report.sent, 1, "{report:?}");
        assert!(report.errors.is_empty(), "{report:?}");
        let rel = "chat/memories.json";
        let item_path = remote.join("items").join(item_name(&key, rel));
        let raw = std::fs::read(&item_path).unwrap();
        assert!(raw.starts_with(MAGIC));
        let item: Item = serde_json::from_slice(&open(&key, &raw).unwrap()).unwrap();
        assert_eq!(item.path, rel);
        let nested = root.join("chat").join(DIR_NAME);
        assert!(!sync_once(root, &nested, &key).errors.is_empty());
        assert!(!nested.exists());
        assert!(unlock(&nested, "synthetic sync fixture").is_err());
        assert!(!nested.exists());
        save_settings(root, &Settings::default()).unwrap();
        for path in [state_path(root), settings_path(root)] {
            assert!(std::fs::read(path).unwrap().starts_with(at_rest::MAGIC));
        }
        let local = root.join(rel);
        let scanned = Snapshot::read(root, &local).unwrap();
        write_item(root, &item, Some(&scanned.stored_hash)).unwrap();
        // Even a re-seal of identical plaintext invalidates the disk snapshot.
        assert!(remove_local_file(root, rel, &scanned.stored_hash).is_err());
        assert!(std::fs::read(&local).unwrap().starts_with(at_rest::MAGIC));
        assert_eq!(at_rest::read(&local).unwrap(), b"[1]");
        let state = std::fs::read(state_path(root)).unwrap();
        let sealed = std::fs::read(&local).unwrap();
        let mut wrapped = item.clone();
        wrapped.content = base64::engine::general_purpose::STANDARD.encode(&sealed);
        wrapped.hash = sha256(&sealed);
        let expected = sha256(&sealed);
        assert!(write_item(root, &wrapped, Some(&expected)).is_err());
        assert_eq!(std::fs::read(&local).unwrap(), sealed);
        at_rest::unlock(root.to_owned(), None);
        assert!(write_item(root, &item, Some(&expected))
            .unwrap_err()
            .is_locked());
        assert!(remove_local_file(root, rel, &expected)
            .unwrap_err()
            .is_locked());
        assert!(save_settings(root, &Settings::default())
            .unwrap_err()
            .is_locked());
        assert!(!sync_once(root, &remote, &key).errors.is_empty());
        assert_eq!(std::fs::read(&local).unwrap(), sealed);
        assert_eq!(std::fs::read(state_path(root)).unwrap(), state);
        assert_eq!(std::fs::read(&item_path).unwrap(), raw);
        at_rest::unlock(root.to_owned(), Some([37; 32]));
        at_rest::disable_and_hold(root).unwrap();
        write_item(root, &item, Some(&item.hash)).unwrap();
        assert_eq!(std::fs::read(&local).unwrap(), b"[1]");
        assert_eq!(std::fs::read(&item_path).unwrap(), raw);

        // Even with ordinary encryption off, the artifact store needs its key.
        // A missing artifact must not propagate as a deletion without it.
        let artifact = "chat/artifact-store/blobs/test";
        let mut blob = item.clone();
        blob.path = artifact.into();
        write_item(root, &blob, None).unwrap();
        assert!(std::fs::read(root.join(artifact))
            .unwrap()
            .starts_with(at_rest::MAGIC));
        assert_eq!(sync_once(root, &remote, &key).sent, 1);
        let shared_blob = remote.join("items").join(item_name(&key, artifact));
        let shared = std::fs::read(&shared_blob).unwrap();
        std::fs::remove_file(root.join(artifact)).unwrap();
        at_rest::unlock(root.to_owned(), None);
        let report = sync_once(root, &remote, &key);
        assert!(!report.errors.is_empty());
        assert_eq!(report.deleted, 0);
        assert_eq!(std::fs::read(&shared_blob).unwrap(), shared);
        at_rest::unlock(root.to_owned(), Some([37; 32]));
        write_item(root, &blob, None).unwrap();

        // A previously synced file that cannot be opened is not a deletion.
        std::fs::write(&local, at_rest::MAGIC).unwrap();
        let report = sync_once(root, &remote, &key);
        assert!(!report.errors.is_empty());
        assert_eq!(report.deleted, 0);
        assert_eq!(std::fs::read(item_path).unwrap(), raw);
        std::fs::remove_file(root.join("chat/encryption.json")).unwrap();
        assert!(write_item(root, &item, Some(&item.hash))
            .unwrap_err()
            .is_locked());
        assert!(remove_local_file(root, rel, &item.hash)
            .unwrap_err()
            .is_locked());
        assert_eq!(std::fs::read(local).unwrap(), at_rest::MAGIC);
    }

    #[test]
    fn sync_preserves_unreadable_remote_items_and_local_state() {
        let dir = device(&[("chat/memories.json", "[1]")]);
        let root = dir.path();
        let remote = root.join(DIR_NAME);
        let key = unlock(&remote, "synthetic sync fixture").unwrap();
        let rel = "chat/memories.json";
        let item = remote.join("items").join(item_name(&key, rel));
        std::fs::write(&item, b"unreadable").unwrap();
        let report = sync_once(root, &remote, &key);
        assert!(!report.errors.is_empty());
        assert_eq!(report.sent, 0);
        assert_eq!(std::fs::read(&item).unwrap(), b"unreadable");
        assert!(!state_path(root).exists());

        std::fs::remove_file(&item).unwrap();
        std::fs::write(state_path(root), crate::chat::at_rest::MAGIC).unwrap();
        assert!(!sync_once(root, &remote, &key).errors.is_empty());
        assert!(!item.exists());
        assert_eq!(
            std::fs::read(state_path(root)).unwrap(),
            crate::chat::at_rest::MAGIC
        );
    }

    #[test]
    fn missing_or_unreadable_key_check_does_not_reinitialize_an_existing_store() {
        let dir = tempfile::tempdir().unwrap();
        let remote = dir.path().join(DIR_NAME);
        let items = prepare_items(&remote).unwrap();
        let check = remote.join("keycheck.json");
        std::fs::write(items.join("a.cortex"), b"existing").unwrap();
        assert!(unlock(&remote, "synthetic sync fixture").is_err());
        assert!(!check.exists());
        std::fs::write(&check, crate::chat::at_rest::MAGIC).unwrap();
        assert!(unlock(&remote, "synthetic sync fixture")
            .unwrap_err()
            .is_locked());
        assert_eq!(std::fs::read(check).unwrap(), crate::chat::at_rest::MAGIC);
    }

    #[cfg(unix)]
    #[test]
    fn sync_rejects_an_items_link_into_a_managed_tree() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        crate::chat::at_rest::unlock(root.to_owned(), None);
        let remote = root.join(DIR_NAME);
        std::fs::create_dir(&remote).unwrap();
        std::os::unix::fs::symlink(root.join("chat"), remote.join("items")).unwrap();
        assert!(unlock(&remote, "synthetic sync fixture").is_err());
        assert!(!remote.join("keycheck.json").exists());
    }

    /// Two devices in step over one shared folder, each with a skill and a chat.
    #[cfg(unix)]
    fn in_step() -> [tempfile::TempDir; 3] {
        let shared = tempfile::tempdir().unwrap();
        let remote = shared.path().join(DIR_NAME);
        let key = unlock(&remote, "synthetic sync fixture").unwrap();
        let a = device(&[
            ("skills/s/SKILL.md", "# Skill"),
            ("chat/conversations/c1.json", r#"{"id":"c1"}"#),
        ]);
        let b = device(&[]);
        for dir in [&a, &b] {
            assert!(sync_once(dir.path(), &remote, &key).errors.is_empty());
        }
        [shared, a, b]
    }

    #[cfg(unix)]
    #[test]
    fn sync_does_not_follow_a_link_in_the_data_folder() {
        use std::os::unix::fs::symlink;
        let [shared, a, b] = in_step();
        let remote = shared.path().join(DIR_NAME);
        let key = unlock(&remote, "synthetic sync fixture").unwrap();
        // On B both folders are links now, to places with files of the same names.
        let outside = tempfile::tempdir().unwrap();
        for (folder, file) in [("skills/s", "SKILL.md"), ("chat/conversations", "c1.json")] {
            let at = outside.path().join(folder);
            std::fs::create_dir_all(&at).unwrap();
            std::fs::copy(b.path().join(folder).join(file), at.join(file)).unwrap();
            std::fs::remove_dir_all(b.path().join(folder)).unwrap();
            symlink(&at, b.path().join(folder)).unwrap();
        }
        let is_untouched = || {
            let file = |rel: &str| std::fs::read_to_string(outside.path().join(rel)).unwrap();
            assert_eq!(file("skills/s/SKILL.md"), "# Skill");
            assert_eq!(file("chat/conversations/c1.json"), r#"{"id":"c1"}"#);
        };
        // A change, then deletions, arrive from A.
        crate::chat::at_rest::write(a.path().join("skills/s/SKILL.md"), "# Changed").unwrap();
        crate::chat::at_rest::write(a.path().join("skills/s/new.md"), "new").unwrap();
        assert_eq!(sync_once(a.path(), &remote, &key).sent, 2);
        let report = sync_once(b.path(), &remote, &key);
        assert_eq!(report.links, ["chat/conversations", "skills/s"]);
        assert_eq!((report.received, report.deleted), (0, 0), "{report:?}");
        is_untouched();
        assert!(!outside.path().join("skills/s/new.md").exists());
        for rel in ["skills/s/SKILL.md", "chat/conversations/c1.json"] {
            std::fs::remove_file(a.path().join(rel)).unwrap();
        }
        assert_eq!(sync_once(a.path(), &remote, &key).deleted, 2);
        let report = sync_once(b.path(), &remote, &key);
        assert_eq!((report.received, report.deleted), (0, 0), "{report:?}");
        is_untouched();
    }

    /// Whatever order the disk gives them in, the person reads the same list.
    #[test]
    fn links_are_named_in_order() {
        for found in [["skills/b", "skills/a/c.md"], ["skills/a/c.md", "skills/b"]] {
            let mut report = Report::default();
            found.iter().for_each(|link| report.leave_link(link));
            assert_eq!(report.links, ["skills/a/c.md", "skills/b"]);
        }
    }

    /// Nothing behind a link is sent, and a link in the place of a synced file is not a deletion.
    #[cfg(unix)]
    #[test]
    fn a_link_is_neither_sent_nor_taken_for_a_deletion() {
        use std::os::unix::fs::symlink;
        let [shared, a, b] = in_step();
        let remote = shared.path().join(DIR_NAME);
        let key = unlock(&remote, "synthetic sync fixture").unwrap();
        let outside = tempfile::tempdir().unwrap();
        std::fs::write(outside.path().join("private.md"), "outside text").unwrap();
        let skill = a.path().join("skills/s/SKILL.md");
        std::fs::remove_file(&skill).unwrap();
        symlink(outside.path().join("private.md"), &skill).unwrap();
        symlink(outside.path(), a.path().join("skills/linked")).unwrap();
        let report = sync_once(a.path(), &remote, &key);
        assert_eq!((report.sent, report.deleted), (0, 0), "{report:?}");
        assert_eq!(report.links, ["skills/linked", "skills/s/SKILL.md"]);
        assert_eq!(sync_once(b.path(), &remote, &key), Report::default());
        assert_eq!(text(b.path(), "skills/s/SKILL.md").unwrap(), "# Skill");
    }

    /// An item of the shared folder that is a link is not read, and a file that takes its place
    /// leaves what it led to as it was.
    #[cfg(unix)]
    #[test]
    fn sync_does_not_follow_a_link_in_the_shared_folder() {
        use std::os::unix::fs::symlink;
        let [shared, a, _b] = in_step();
        let remote = shared.path().join(DIR_NAME);
        let key = unlock(&remote, "synthetic sync fixture").unwrap();
        let item = remote
            .join(ITEMS)
            .join(item_name(&key, "skills/s/SKILL.md"));
        let elsewhere = shared.path().join("elsewhere");
        std::fs::rename(&item, &elsewhere).unwrap();
        symlink(&elsewhere, &item).unwrap();
        let kept = std::fs::read(&elsewhere).unwrap();
        let report = sync_once(a.path(), &remote, &key);
        assert!(!report.errors.is_empty(), "{report:?}");
        assert_eq!(std::fs::read(&elsewhere).unwrap(), kept);
    }

    #[test]
    fn sealing_round_trips_and_needs_the_key() {
        let key = derive("correct horse battery", b"0123456789abcdef").unwrap();
        let sealed = seal(&key, b"hello").unwrap();
        assert!(sealed.starts_with(MAGIC) && !sealed.windows(5).any(|w| w == b"hello"));
        assert_eq!(open(&key, &sealed).unwrap(), b"hello");
        let other = derive("another passphrase", b"0123456789abcdef").unwrap();
        assert!(open(&other, &sealed).is_err());
    }

    #[test]
    fn the_folder_checks_the_passphrase() {
        let folder = tempfile::tempdir().unwrap();
        let remote = folder.path().join(DIR_NAME);
        assert!(unlock(&remote, "short").is_err());
        let key = unlock(&remote, "first passphrase").unwrap();
        assert_eq!(unlock(&remote, "first passphrase").unwrap(), key);
        assert!(unlock(&remote, "wrong passphrase")
            .unwrap_err()
            .to_string()
            .contains("does not open"));
    }

    #[test]
    fn two_devices_converge_and_deletions_travel() {
        let folder = tempfile::tempdir().unwrap();
        let remote = folder.path().join(DIR_NAME);
        let key = unlock(&remote, "shared passphrase").unwrap();
        let a = device(&[
            (
                "chat/conversations/c1.json",
                r#"{"id":"c1","title":"From A"}"#,
            ),
            ("chat/memories.json", "[]"),
            ("skills/s/SKILL.md", "# Skill"),
            ("chat/providers.json", "{\"secret\":1}"),
        ]);
        let b = device(&[
            (
                "chat/conversations/c2.json",
                r#"{"id":"c2","title":"From B"}"#,
            ),
            (
                "chat/conversations/t.json",
                r#"{"id":"t","temporary":true}"#,
            ),
        ]);

        let r = sync_once(a.path(), &remote, &key);
        assert_eq!((r.sent, r.received), (3, 0), "{r:?}");
        // Nothing readable lands in the folder: no names, no text.
        for e in std::fs::read_dir(remote.join("items")).unwrap() {
            let bytes = crate::chat::at_rest::read(e.unwrap().path()).unwrap();
            assert!(!String::from_utf8_lossy(&bytes).contains("From A"));
        }
        let r = sync_once(b.path(), &remote, &key);
        assert_eq!((r.sent, r.received), (1, 3), "{r:?}");
        assert_eq!(
            text(b.path(), "chat/conversations/c1.json").unwrap(),
            r#"{"id":"c1","title":"From A"}"#
        );
        assert_eq!(text(b.path(), "skills/s/SKILL.md").unwrap(), "# Skill");
        assert!(
            text(b.path(), "chat/providers.json").is_none(),
            "device settings and keys stay home"
        );
        sync_once(a.path(), &remote, &key);
        assert!(text(a.path(), "chat/conversations/c2.json").is_some());
        assert!(
            text(a.path(), "chat/conversations/t.json").is_none(),
            "temporary chats stay home"
        );

        // An edit on B reaches A; nothing changes when both are in step.
        crate::chat::at_rest::write(b.path().join("chat/memories.json"), "[\"likes tea\"]")
            .unwrap();
        assert_eq!(sync_once(b.path(), &remote, &key).sent, 1);
        assert_eq!(sync_once(a.path(), &remote, &key).received, 1);
        assert_eq!(
            text(a.path(), "chat/memories.json").unwrap(),
            "[\"likes tea\"]"
        );
        assert_eq!(
            sync_once(a.path(), &remote, &key).summary(),
            "Everything was already in sync."
        );

        // A deletion on A reaches B instead of the file coming back.
        std::fs::remove_file(a.path().join("skills/s/SKILL.md")).unwrap();
        assert_eq!(sync_once(a.path(), &remote, &key).deleted, 1);
        assert_eq!(sync_once(b.path(), &remote, &key).deleted, 1);
        assert!(text(b.path(), "skills/s/SKILL.md").is_none());
        assert_eq!(
            sync_once(a.path(), &remote, &key).summary(),
            "Everything was already in sync."
        );

        // Both edit the same file: one conflict, the newer edit on both.
        crate::chat::at_rest::write(a.path().join("chat/memories.json"), "[\"A\"]").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        crate::chat::at_rest::write(b.path().join("chat/memories.json"), "[\"B newer\"]").unwrap();
        sync_once(a.path(), &remote, &key);
        let r = sync_once(b.path(), &remote, &key);
        assert_eq!(r.conflicts, ["chat/memories.json"]);
        sync_once(a.path(), &remote, &key);
        assert_eq!(
            text(a.path(), "chat/memories.json").unwrap(),
            "[\"B newer\"]"
        );
    }

    #[test]
    fn what_was_synced_with_one_store_does_not_count_for_another() {
        let a = device(&[("chat/memories.json", "[\"edited here\"]")]);
        let first = tempfile::tempdir().unwrap();
        let k1 = unlock(&first.path().join(DIR_NAME), "first store pass").unwrap();
        sync_once(a.path(), &first.path().join(DIR_NAME), &k1);
        // Another store already holds an older version from another device.
        let second = tempfile::tempdir().unwrap();
        let remote = second.path().join(DIR_NAME);
        let k2 = unlock(&remote, "second store pass").unwrap();
        let b = device(&[("chat/memories.json", "[\"old\"]")]);
        sync_once(b.path(), &remote, &k2);
        std::thread::sleep(std::time::Duration::from_millis(20));
        crate::chat::at_rest::write(a.path().join("chat/memories.json"), "[\"edited here\"]")
            .unwrap();
        let r = sync_once(a.path(), &remote, &k2);
        assert_eq!(
            r.conflicts,
            ["chat/memories.json"],
            "a first sync with a store treats differences as conflicts"
        );
        assert_eq!(
            text(a.path(), "chat/memories.json").unwrap(),
            "[\"edited here\"]",
            "the newer local edit is kept"
        );
    }

    #[test]
    fn a_folder_inside_the_store_means_the_store() {
        assert_eq!(
            remote_dir("/x/Dropbox"),
            PathBuf::from("/x/Dropbox/Cortex Sync")
        );
        assert_eq!(
            remote_dir("/x/Dropbox/Cortex Sync"),
            PathBuf::from("/x/Dropbox/Cortex Sync")
        );
        assert_eq!(
            remote_dir("/x/Dropbox/Cortex Sync/items"),
            PathBuf::from("/x/Dropbox/Cortex Sync")
        );
    }

    #[test]
    fn only_known_paths_inside_the_config_folder_are_written() {
        assert!(
            allowed("chat/conversations/abc.json")
                && allowed("skills/x/SKILL.md")
                && allowed("chat/agents.json")
                && allowed("chat/artifact-store/artifacts/2026/x/artifact.json")
                && allowed("chat/artifact-store/blobs/sha256/ab/abcd")
        );
        for bad in [
            "chat/artifact-store/artifacts/2026/x/app-data.json",
            "../x",
            "chat/conversations/../../x.json",
            "chat/providers.json",
            "/etc/passwd",
            "chat/conversations/a/b.json",
            "skills//x",
            "C:/x",
            "chat\\x",
        ] {
            assert!(!allowed(bad), "{bad}");
        }
    }
}
