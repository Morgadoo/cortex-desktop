//! Encryption at rest: when turned on (Settings → Profile → Encrypt data on this computer), every
//! file Cortex writes in its settings folder (conversations, the search index, knowledge, memories,
//! agents, tasks, canvases, libraries, backups) is sealed with XChaCha20-Poly1305 under a random
//! key kept in the OS keychain. Someone who copies the folder, or reads a backup of the disk,
//! sees only ciphertext.
//!
//! All of the app's code reads and writes through [`read`], [`read_to_string`] and [`write`]:
//! a sealed file (it starts with [`MAGIC`]) is opened with the key, a plain one is returned as it
//! is, so a half-converted folder still works. Folders that other programs read are left plain:
//! code sandboxes and agent-run folders (Python, Node and agent CLIs open those files), and
//! skills (their scripts run from disk). Files outside the settings folder are never sealed.
//!
//! The artifact store (`chat/artifact-store`) is sealed whatever the switch says (decision B5:
//! artifacts are encrypted by default), and so is the activity log (`chat/audit`, R6.11). The app holds the same key with the switch off
//! ([`hold`]), and then only the folders in [`ALWAYS_SEALED`] are sealed.

use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::sync::RwLock;

use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use serde::{Deserialize, Serialize};

pub const MAGIC: &[u8] = b"CRTXREST1\0";
/// The keychain entry the key is kept under.
pub const KEY_NAME: &str = "at-rest-key";
/// Under the settings folder, never sealed.
const PLAIN: &[&str] = &[
    "chat/sandbox",
    "chat/agent-runs",
    "chat/encryption.json",
    // Activity history writers take an OS lock on this inode before saving.
    // Replacing it during conversion would split their lock across two files.
    "chat/activity-days.lock",
    "skills",
];

/// Under the settings folder, sealed while the key is held even with the switch off.
/// The activity log (R6.11) is one of them: what the AI did is kept sealed whatever the switch
/// says.
pub const ALWAYS_SEALED: &[&str] = &["chat/artifact-store", "chat/audit"];

/// Under the settings folder, sealed as the switch says when written, but skipped when the
/// folder is converted: the live-run registry seals each line of its logs on its own
/// ([`seal_line`]), which a whole-file rewrite would break, and its runs last a day at most.
const NOT_CONVERTED: &[&str] = &["chat/live-runs"];

const MODE_LOCK: &str = ".at-rest-mode.lock";

/// Why the key could not be read, as far as the person can fix it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LockReason {
    /// The keychain answers but has no default collection to keep a key in.
    DefaultMissing,
    /// The keychain is locked, not running, or did not give this profile's key.
    Unavailable,
}

/// Where encryption stands for the settings folder.
struct Keys {
    /// Cache only key ownership. Another process can change the switch at any time.
    open: Option<(PathBuf, [u8; 32])>,
    /// Profiles without a key. The flag blocks all writes if startup failed.
    locked: Vec<(PathBuf, bool)>,
    /// Only a failed unlock can be retried, never a released or displaced key.
    retry: Option<(PathBuf, LockReason)>,
}

// Process-wide: every read and write of the settings folder, from any part of the app or the CLI,
// goes through this module with only a path, and all of them must seal with the same key (or
// refuse to write while it is locked).
static KEYS: RwLock<Keys> = RwLock::new(Keys {
    open: None,
    locked: Vec::new(),
    retry: None,
});

impl Keys {
    fn lock(&mut self, root: &Path, all: bool) {
        if self.open.as_ref().is_some_and(|(dir, _)| dir == root) {
            self.open = None;
        }
        self.locked.retain(|(dir, _)| dir != root);
        self.locked.push((root.to_path_buf(), all));
    }

    fn install(&mut self, root: &Path, key: [u8; 32]) {
        if let Some((previous, _)) = self.open.take() {
            if previous != root {
                self.lock(&previous, false);
            }
        }
        self.open = Some((root.to_path_buf(), key));
        self.retry = None;
        self.locked.retain(|(dir, _)| dir != root);
    }

    fn profile(&self, path: &Path) -> Option<&Path> {
        self.open
            .iter()
            .map(|(root, _)| root)
            .chain(self.locked.iter().map(|(root, _)| root))
            .map(PathBuf::as_path)
            .filter(|root| path.starts_with(root))
            .max_by_key(|root| root.components().count())
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Marker {
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub enabled: bool,
    /// Ordinary writes are blocked because the profile could not be unlocked.
    pub locked: bool,
    pub sealed: usize,
    pub plain: usize,
}

fn marker_path(config_dir: &Path) -> PathBuf {
    config_dir.join("chat").join("encryption.json")
}

pub fn marker(config_dir: &Path) -> Marker {
    match read_marker(config_dir) {
        Ok(Some(marker)) => marker,
        Ok(None) => Marker {
            enabled: has_sealed_data(config_dir, Evidence::Mode).unwrap_or(true),
        },
        Err(_) => Marker { enabled: true },
    }
}

fn read_marker(config_dir: &Path) -> io::Result<Option<Marker>> {
    match std::fs::read(marker_path(config_dir)) {
        Ok(bytes) => Ok(Some(serde_json::from_slice(&bytes)?)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// Separate from the app's keychain lock: no async work while this lock is held.
/// Never wait for the file with KEYS held. Conversion writes directly under this
/// lock, without calling back into the ordinary write path.
fn mode_lock(root: &Path) -> io::Result<std::fs::File> {
    std::fs::create_dir_all(root)?;
    let file = std::fs::File::options()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(root.join(MODE_LOCK))?;
    file.lock()?;
    Ok(file)
}

/// A client that hasn't opened the profile yet has no key. Recognise an
/// existing profile's chat tree before treating the path as an external file.
fn write_root(path: &Path) -> io::Result<Option<PathBuf>> {
    if let Some(root) = KEYS.read().unwrap().profile(path) {
        return Ok(Some(root.to_owned()));
    }
    for chat in path.ancestors().filter(|p| p.ends_with("chat")) {
        if let Some(root) = chat.parent() {
            // Older profiles have a marker but no lock until the first coordinated write.
            if root.join(MODE_LOCK).try_exists()? || marker_path(root).try_exists()? {
                return Ok(Some(root.to_owned()));
            }
        }
    }
    Ok(None)
}

/// Whether a file at `path` is sealed when written: everything but [`PLAIN`] with the switch on
/// (`all`), only [`ALWAYS_SEALED`] with it off.
fn sealed_path(root: &Path, path: &Path, all: bool) -> bool {
    match path.strip_prefix(root) {
        Ok(rel) if all => !PLAIN.iter().any(|p| rel.starts_with(p)),
        Ok(rel) => ALWAYS_SEALED.iter().any(|p| rel.starts_with(p)),
        Err(_) => false,
    }
}

fn seal(key: &[u8; 32], plain: &[u8]) -> io::Result<Vec<u8>> {
    let mut nonce = [0u8; 24];
    rand::fill(&mut nonce);
    let sealed = XChaCha20Poly1305::new(key.into())
        .encrypt(XNonce::from_slice(&nonce), plain)
        .map_err(|_| io::Error::other("could not encrypt"))?;
    Ok([MAGIC, &nonce[..], &sealed].concat())
}

fn open(key: &[u8; 32], data: &[u8]) -> io::Result<Vec<u8>> {
    let rest = &data[MAGIC.len()..];
    if rest.len() < 24 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "an encrypted file is cut short",
        ));
    }
    let (nonce, sealed) = rest.split_at(24);
    XChaCha20Poly1305::new(key.into())
        .decrypt(XNonce::from_slice(nonce), sealed)
        .map_err(|_| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "an encrypted file could not be opened (wrong key, or damaged)",
            )
        })
}

/// Reads a file, opening it when it is sealed.
pub fn read<P: AsRef<Path>>(path: P) -> io::Result<Vec<u8>> {
    let path = path.as_ref();
    crate::io_stats::add_read(path);
    let data = std::fs::read(path)?;
    if !data.starts_with(MAGIC) {
        return Ok(data);
    }
    match &KEYS.read().unwrap().open {
        Some((root, key)) if path.starts_with(root) => open(key, &data),
        _ => Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "this file is encrypted and the key is not available",
        )),
    }
}

pub fn read_to_string<P: AsRef<Path>>(path: P) -> io::Result<String> {
    String::from_utf8(read(path)?).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

/// A file's bytes as read from disk, opened when sealed: for code that reads the file itself.
pub fn open_bytes(data: Vec<u8>) -> io::Result<Vec<u8>> {
    if !data.starts_with(MAGIC) {
        return Ok(data);
    }
    match &KEYS.read().unwrap().open {
        Some((_, key)) => open(key, &data),
        None => Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "this file is encrypted and the key is not available",
        )),
    }
}

/// Keep the profile mode stable through publication, including a temporary file's
/// final rename. `commit` must do only the file I/O, never re-enter this module.
pub fn with_stored_bytes<T>(
    path: &Path,
    contents: &[u8],
    commit: impl FnOnce(&[u8]) -> io::Result<T>,
) -> io::Result<T> {
    let Some(root) = write_root(path)? else {
        return commit(contents);
    };
    let _mode = mode_lock(&root)?;
    let locked = || {
        io::Error::new(io::ErrorKind::PermissionDenied, "Cortex's data is encrypted and locked (the keychain did not give the key); nothing is saved until it is unlocked")
    };
    if writes_blocked(&root) {
        return Err(locked());
    }
    // Startup establishes an explicit marker even for a new, unencrypted
    // profile. If it disappears mid-session, only unlock may infer the mode.
    let mode = read_marker(&root)?.ok_or_else(locked)?;
    let key = held_key_for(&root);
    if key.is_none() && (mode.enabled || (not_converted(&root, path) && live_file_needs_key(path)?))
    {
        return Err(locked());
    }
    if sealed_path(&root, path, mode.enabled) {
        commit(&seal(&key.ok_or_else(locked)?, contents)?)
    } else {
        commit(contents)
    }
}

/// Deleting a managed file requires the same permission and mode lock as replacing it.
pub(crate) fn remove_file(path: &Path) -> io::Result<()> {
    with_stored_bytes(path, &[], |_| std::fs::remove_file(path))
}

/// A snapshot for callers such as the always-sealed audit log. For a file whose
/// mode can change, publish it inside [`with_stored_bytes`].
pub fn seal_for(path: &Path, contents: &[u8]) -> io::Result<Vec<u8>> {
    with_stored_bytes(path, contents, |bytes| Ok(bytes.to_vec()))
}

/// One line of an append-only log at `path`, as [`seal_for`] would store it: the JSON itself, or,
/// sealed, the sealed bytes in base64 (which never starts with `{`). The line has no newline.
pub fn seal_line(path: &Path, json: &str) -> io::Result<String> {
    with_sealed_line(path, json, Ok)
}

/// Append a line under the same lock as its mode check. `commit` must only do I/O.
pub fn with_sealed_line<T>(
    path: &Path,
    json: &str,
    commit: impl FnOnce(String) -> io::Result<T>,
) -> io::Result<T> {
    use base64::Engine as _;
    with_stored_bytes(path, json.as_bytes(), |bytes| {
        if bytes.starts_with(MAGIC) {
            commit(base64::engine::general_purpose::STANDARD.encode(bytes))
        } else {
            commit(json.to_string())
        }
    })
}

/// A line written by [`seal_line`], opened: plain JSON as it is, a sealed line with the key.
pub fn open_line(line: &str) -> io::Result<String> {
    use base64::Engine as _;
    let line = line.trim_end_matches(['\r', '\n']);
    if line.starts_with('{') {
        return Ok(line.to_string());
    }
    let data = base64::engine::general_purpose::STANDARD
        .decode(line)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    if !data.starts_with(MAGIC) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "a log line is neither JSON nor sealed",
        ));
    }
    String::from_utf8(open_bytes(data)?).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

/// Writes a file, sealing it when encryption is on and it is in the settings folder.
pub fn write<P: AsRef<Path>, C: AsRef<[u8]>>(path: P, contents: C) -> io::Result<()> {
    let path = path.as_ref();
    with_stored_bytes(path, contents.as_ref(), |bytes| std::fs::write(path, bytes))
}

/// The files under the settings folder that encryption covers: with the switch on (`all`), or
/// with it off.
fn covered(config_dir: &Path, all: bool) -> io::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    let audit = config_dir.join("chat/audit");
    for entry in walkdir::WalkDir::new(config_dir.join("chat"))
        .follow_root_links(false)
        .into_iter()
        .filter_entry(|e| {
            e.depth() == 0
                || !not_converted(config_dir, e.path()) && sealed_path(config_dir, e.path(), all)
        })
    {
        let entry = entry?;
        if entry.depth() == 0 && !entry.file_type().is_dir() {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        // The audit writer owns the temporary file until it persists the sealed
        // bytes. Replacing the empty file here would detach its open handle.
        if entry.file_type().is_file()
            && !(entry.path().starts_with(&audit)
                && entry.file_name().to_string_lossy().starts_with(".tmp"))
        {
            files.push(entry.into_path());
        }
    }
    Ok(files)
}

fn sealed_header(path: &Path) -> io::Result<bool> {
    use std::io::Read as _;
    let mut head = [0u8; MAGIC.len()];
    match std::fs::File::open(path)?.read_exact(&mut head) {
        Ok(()) => Ok(head == MAGIC),
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => Ok(false),
        Err(e) => Err(e),
    }
}

fn is_sealed(path: &Path) -> bool {
    sealed_header(path).unwrap_or(false)
}

/// A missing keychain entry is only a first start if no data needs the original key.
/// Unlike the status counts, this check must propagate unreadable files and directories.
pub fn can_create_key(config_dir: &Path) -> io::Result<bool> {
    let _mode = mode_lock(config_dir)?;
    Ok(!read_marker(config_dir)?.is_some_and(|m| m.enabled)
        && !has_sealed_data(config_dir, Evidence::KeyNeeded)?)
}

fn not_converted(root: &Path, path: &Path) -> bool {
    path.strip_prefix(root)
        .is_ok_and(|rel| NOT_CONVERTED.iter().any(|p| rel.starts_with(p)))
}

enum Evidence<'a> {
    Mode,
    KeyNeeded,
    Verify(&'a [u8; 32]),
}

// Live logs can contain both plain and sealed lines across a switch change.
fn live_file_needs_key(path: &Path) -> io::Result<bool> {
    match sealed_file(path, true, &Evidence::KeyNeeded) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        result => result,
    }
}

fn sealed_file(path: &Path, live: bool, evidence: &Evidence<'_>) -> io::Result<bool> {
    use base64::Engine as _;
    use std::io::BufRead as _;
    if sealed_header(path)? {
        if let Evidence::Verify(key) = evidence {
            let bytes = std::fs::read(path)?;
            if !bytes.starts_with(MAGIC) {
                return Err(io::ErrorKind::InvalidData.into());
            }
            open(key, &bytes)?;
        }
        return Ok(true);
    }
    if live && path.extension().is_some_and(|ext| ext == "jsonl") {
        let mut found = false;
        for line in io::BufReader::new(std::fs::File::open(path)?).lines() {
            let line = line?;
            if line.is_empty() || line.starts_with('{') {
                continue;
            }
            if let Evidence::Verify(key) = evidence {
                let bytes = base64::engine::general_purpose::STANDARD
                    .decode(line)
                    .map_err(|_| io::ErrorKind::InvalidData)?;
                if !bytes.starts_with(MAGIC) {
                    return Err(io::ErrorKind::InvalidData.into());
                }
                open(key, &bytes)?;
                found = true;
            } else {
                return Ok(true);
            }
        }
        return Ok(found);
    }
    Ok(false)
}

fn has_sealed_data(config_dir: &Path, evidence: Evidence<'_>) -> io::Result<bool> {
    let chat = config_dir.join("chat");
    if !chat.try_exists()? {
        return Ok(false);
    }
    // Live runs and always-sealed files can identify a key, but neither tells
    // us whether conversion of ordinary files was enabled.
    let audit = chat.join("audit");
    let mut found = false;
    for entry in walkdir::WalkDir::new(chat)
        .follow_root_links(false)
        .into_iter()
        .filter_entry(|e| {
            sealed_path(config_dir, e.path(), true)
                && (!matches!(evidence, Evidence::Mode)
                    || (!sealed_path(config_dir, e.path(), false)
                        && !not_converted(config_dir, e.path())))
        })
    {
        let entry = entry?;
        if entry.file_type().is_symlink() {
            return if matches!(evidence, Evidence::Verify(_)) {
                Err(io::ErrorKind::InvalidInput.into())
            } else {
                Ok(true)
            };
        }
        // The audit writer stages in a private temporary file and may rename
        // it during this walk. Only published files can identify the key.
        if matches!(evidence, Evidence::Verify(_))
            && entry.path().starts_with(&audit)
            && entry.file_name().to_string_lossy().starts_with(".tmp")
        {
            continue;
        }
        if entry.file_type().is_file()
            && sealed_file(
                entry.path(),
                not_converted(config_dir, entry.path()),
                &evidence,
            )?
        {
            if !matches!(evidence, Evidence::Verify(_)) {
                return Ok(true);
            }
            found = true;
        }
    }
    Ok(found)
}

// Under the mode lock, check every published envelope before changing the profile.
// A valid first file or log line does not rule out an interrupted, mixed-key restore.
fn verify_candidate(root: &Path, key: &[u8; 32]) -> Result<(), String> {
    if has_sealed_data(root, Evidence::Verify(key)).is_err() {
        KEYS.write().unwrap().lock(root, true);
        return Err("The profile key could not be verified; writes are blocked.".into());
    }
    Ok(())
}

fn writes_blocked(root: &Path) -> bool {
    KEYS.read()
        .unwrap()
        .locked
        .iter()
        .any(|(dir, all)| *all && dir == root)
}

pub fn status(config_dir: &Path) -> Status {
    let enabled = marker(config_dir).enabled;
    let locked = writes_blocked(config_dir) || (enabled && !is_unlocked_for(config_dir));
    let files = covered(config_dir, enabled).unwrap_or_default();
    let sealed = files.iter().filter(|p| is_sealed(p)).count();
    Status {
        enabled,
        locked,
        sealed,
        plain: files.len() - sealed,
    }
}

/// A unique sibling avoids overwriting a real file that happens to have the
/// temporary extension. Use the same atomic replacement for the mode marker.
fn replace(path: &Path, data: &[u8]) -> io::Result<()> {
    let tmp = path.with_file_name(format!(".rest-{:016x}.tmp", rand::random::<u64>()));
    let mut options = std::fs::File::options();
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.mode(0o600);
    }
    let mut file = options.write(true).create_new(true).open(&tmp)?;
    let result = file.write_all(data);
    drop(file);
    result
        .and_then(|()| std::fs::rename(&tmp, path))
        .inspect_err(|_| {
            let _ = std::fs::remove_file(&tmp);
        })
}

/// With the mode lock held, seal just the files left in the clear. In
/// particular, never rewrite a snapshot of an already sealed audit segment.
fn seal_plain_files(config_dir: &Path, key: &[u8; 32], all: bool) -> Result<usize, String> {
    let mut n = 0;
    for path in covered(config_dir, all).map_err(|e| e.to_string())? {
        match sealed_header(&path) {
            Ok(true) => continue,
            // An audit pending head can be promoted after enumeration.
            Err(e)
                if e.kind() == io::ErrorKind::NotFound && sealed_path(config_dir, &path, false) =>
            {
                continue
            }
            Err(e) => return Err(format!("{}: {e}", path.display())),
            Ok(false) => {}
        }
        let data = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        if data.starts_with(MAGIC) {
            continue;
        }
        seal(key, &data)
            .and_then(|bytes| replace(&path, &bytes))
            .map_err(|e| format!("{}: {e}", path.display()))?;
        n += 1;
    }
    Ok(n)
}

fn save_marker(config_dir: &Path, enabled: bool) -> io::Result<()> {
    let p = marker_path(config_dir);
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir)?;
    }
    replace(&p, &serde_json::to_vec(&Marker { enabled })?)
}

/// Turns encryption on with the profile's key and seals what is there.
pub fn enable_with(config_dir: &Path, key: [u8; 32]) -> Result<usize, String> {
    let _mode = mode_lock(config_dir).map_err(|e| e.to_string())?;
    verify_candidate(config_dir, &key)?;
    save_marker(config_dir, true).map_err(|e| e.to_string())?;
    KEYS.write().unwrap().install(config_dir, key);
    seal_plain_files(config_dir, &key, true)
}

/// Turn encryption off for ordinary files and release the key.
pub fn disable_files(config_dir: &Path) -> Result<usize, String> {
    disable_mode(config_dir, false)
}

/// Keep the key available to the audit and artifact writers throughout the change.
pub fn disable_and_hold(config_dir: &Path) -> Result<usize, String> {
    disable_mode(config_dir, true)
}

fn disable_mode(config_dir: &Path, keep_key: bool) -> Result<usize, String> {
    let _mode = mode_lock(config_dir).map_err(|e| e.to_string())?;
    // Open with the key, then write plain.
    let key = held_key_for(config_dir)
        .ok_or("The key is not available, so the files cannot be decrypted.")?;
    verify_candidate(config_dir, &key)?;
    if keep_key {
        seal_plain_files(config_dir, &key, false)?;
    }
    let mut n = 0;
    for path in covered(config_dir, true).map_err(|e| e.to_string())? {
        if path
            .strip_prefix(config_dir)
            .is_ok_and(|rel| ALWAYS_SEALED.iter().any(|p| rel.starts_with(p)))
        {
            continue;
        }
        let data = std::fs::read(&path).map_err(|e| e.to_string())?;
        if !data.starts_with(MAGIC) {
            continue;
        }
        let plain = open(&key, &data).map_err(|e| format!("{}: {e}", path.display()))?;
        replace(&path, &plain).map_err(|e| e.to_string())?;
        n += 1;
    }
    save_marker(config_dir, false).map_err(|e| e.to_string())?;
    if !keep_key {
        KEYS.write().unwrap().lock(config_dir, false);
    }
    Ok(n)
}

/// Whether the store is unlocked: encryption is on and its key is in hand.
pub fn is_unlocked() -> bool {
    let root = KEYS
        .read()
        .unwrap()
        .open
        .as_ref()
        .map(|(root, _)| root.clone());
    root.is_some_and(|root| is_unlocked_for(&root))
}

/// Whether full encryption is active for this specific profile.
pub fn is_unlocked_for(config_dir: &Path) -> bool {
    held_key_for(config_dir).is_some()
        && matches!(read_marker(config_dir), Ok(Some(Marker { enabled: true })))
}

/// The key in hand, with the switch on or off: the one to turn encryption on with.
pub fn held_key() -> Option<[u8; 32]> {
    KEYS.read().unwrap().open.as_ref().map(|(_, k)| *k)
}

/// Never use another profile's cached key when changing this profile's settings.
pub fn held_key_for(config_dir: &Path) -> Option<[u8; 32]> {
    KEYS.read()
        .unwrap()
        .open
        .as_ref()
        .filter(|(root, _)| root == config_dir)
        .map(|(_, key)| *key)
}

/// Why a failed unlock can be retried; `None` when there is nothing to retry. Artifacts and
/// receipts are locked then even if ordinary writes are allowed.
pub fn lock_reason(config_dir: &Path) -> Option<LockReason> {
    let keys = KEYS.read().unwrap();
    let (root, reason) = keys.retry.as_ref()?;
    (keys.open.is_none() && root == config_dir).then_some(*reason)
}

/// The app reads the keychain, so it says what went wrong after [`unlock`] without a key.
pub fn set_lock_reason(config_dir: &Path, reason: LockReason) {
    if let Some((root, current)) = &mut KEYS.write().unwrap().retry {
        if root == config_dir {
            *current = reason;
        }
    }
}

/// Hold the key even with the switch off. Another client may already have turned it on.
pub fn hold(config_dir: &Path, key: [u8; 32]) {
    unlock(config_dir.to_path_buf(), Some(key));
}

/// A new random key.
pub fn new_key() -> [u8; 32] {
    let mut key = [0u8; 32];
    rand::fill(&mut key);
    key
}

/// The key as the keychain keeps it: 64 hex digits.
pub fn key_hex(key: &[u8; 32]) -> String {
    key.iter().map(|b| format!("{b:02x}")).collect()
}

/// A key read back from the keychain; `None` when it is not 64 hex digits.
pub fn parse_key(hex: &str) -> Option<[u8; 32]> {
    if hex.len() != 64 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let bytes = (0..32)
        .map(|i| u8::from_str_radix(hex.get(i * 2..i * 2 + 2)?, 16).ok())
        .collect::<Option<Vec<u8>>>()?;
    <[u8; 32]>::try_from(bytes).ok()
}

/// At start, with the key the app read from the keychain: unlocks the folder, sealing anything
/// left in the clear, or, without a key, locks it so nothing plain replaces sealed data. With
/// the switch off, the same holds for the artifact store and activity log.
pub fn unlock(config_dir: PathBuf, key: Option<[u8; 32]>) {
    let block = || KEYS.write().unwrap().lock(&config_dir, true);
    let mode = mode_lock(&config_dir);
    // Fail closed until the mode is known, including if reading or repairing
    // the marker fails. A missing marker is not evidence that the switch is off.
    // A retry runs beside other chats: keep the ordinary writes the first attempt allowed.
    {
        let mut keys = KEYS.write().unwrap();
        let allowed = keys
            .locked
            .iter()
            .any(|(dir, all)| dir == &config_dir && !all)
            && keys
                .retry
                .as_ref()
                .is_some_and(|(dir, _)| dir == &config_dir);
        keys.lock(&config_dir, !allowed);
        keys.retry = Some((config_dir.clone(), LockReason::Unavailable));
    }
    let Ok(_mode) = mode else {
        block();
        eprintln!("cortex: the encryption settings could not be locked; writes are blocked");
        return;
    };
    if let Some(key) = &key {
        if let Err(e) = verify_candidate(&config_dir, key) {
            block();
            eprintln!("cortex: {e}");
            return;
        }
    }
    let Ok(enabled) = startup_mode(&config_dir) else {
        block();
        eprintln!("cortex: the encryption settings could not be read; writes are blocked");
        return;
    };
    if let Some(key) = key {
        KEYS.write().unwrap().install(&config_dir, key);
        if let Err(e) = seal_plain_files(&config_dir, &key, enabled) {
            eprintln!("cortex: could not finish encrypting: {e}");
        }
    } else {
        let plain = !enabled && matches!(has_sealed_data(&config_dir, Evidence::Mode), Ok(false));
        KEYS.write().unwrap().lock(&config_dir, !plain);
        eprintln!(
            "cortex: the encryption key is unavailable; writes to encrypted data are blocked"
        );
    }
}

fn startup_mode(root: &Path) -> io::Result<bool> {
    if let Some(marker) = read_marker(root)? {
        return Ok(marker.enabled);
    }
    // The audit log and artifacts alone are expected in an off profile. Persist
    // the decision once so ordinary writes never need to walk the profile.
    let enabled = has_sealed_data(root, Evidence::Mode)?;
    save_marker(root, enabled)?;
    Ok(enabled)
}

#[cfg(test)]
mod process_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_are_sealed_and_opened_and_the_folder_goes_back() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_path_buf();
        let conv = root.join("chat/conversations/c1.json");
        std::fs::create_dir_all(conv.parent().unwrap()).unwrap();
        std::fs::write(&conv, r#"{"title":"My secret plan"}"#).unwrap();
        let sandbox = root.join("chat/sandbox/c1/data.csv");
        std::fs::create_dir_all(sandbox.parent().unwrap()).unwrap();
        std::fs::write(&sandbox, "a,b").unwrap();
        let outside = tempfile::tempdir().unwrap();

        assert_eq!(
            enable_with(&root, [7u8; 32]).unwrap(),
            1,
            "only the conversation is covered"
        );
        let raw = std::fs::read(&conv).unwrap();
        assert!(raw.starts_with(MAGIC) && !String::from_utf8_lossy(&raw).contains("secret"));
        assert_eq!(
            read_to_string(&conv).unwrap(),
            r#"{"title":"My secret plan"}"#
        );
        assert_eq!(
            std::fs::read_to_string(&sandbox).unwrap(),
            "a,b",
            "sandboxes stay plain"
        );

        // New writes in the folder are sealed; outside it, never.
        let page = root.join("chat/knowledge.json");
        write(&page, "notes").unwrap();
        assert!(std::fs::read(&page).unwrap().starts_with(MAGIC));
        let export = outside.path().join("export.md");
        write(&export, "plain").unwrap();
        assert_eq!(std::fs::read_to_string(&export).unwrap(), "plain");
        let s = status(&root);
        assert!(
            s.enabled && !s.locked && s.sealed == 2 && s.plain == 0,
            "{s:?}"
        );

        // A live run's log: each line sealed on its own, opened back, and left out of the
        // folder's conversion (which would seal the whole file).
        let log = root.join("chat/live-runs/r1/events.jsonl");
        std::fs::create_dir_all(log.parent().unwrap()).unwrap();
        let line = seal_line(&log, r#"{"text":"secret step"}"#).unwrap();
        assert!(!line.starts_with('{') && !line.contains("secret") && !line.contains('\n'));
        assert_eq!(open_line(&line).unwrap(), r#"{"text":"secret step"}"#);
        assert_eq!(open_line(r#"{"plain":1}"#).unwrap(), r#"{"plain":1}"#);
        std::fs::write(&log, format!("{line}\n")).unwrap();
        assert!(covered(&root, true)
            .unwrap()
            .iter()
            .all(|p| !p.starts_with(log.parent().unwrap())));
        assert_eq!(
            seal_line(&export, "{}").unwrap(),
            "{}",
            "outside the folder, plain"
        );

        assert_eq!(disable_files(&root).unwrap(), 2);
        assert_eq!(
            std::fs::read_to_string(&conv).unwrap(),
            r#"{"title":"My secret plan"}"#
        );
        assert!(!marker(&root).enabled);
        // Without the key, a sealed file is refused rather than read as garbage.
        std::fs::write(&page, [MAGIC, &[0u8; 40][..]].concat()).unwrap();
        assert_eq!(
            read(&page).unwrap_err().kind(),
            io::ErrorKind::PermissionDenied
        );

        // Locked: writes into the folder are refused, so nothing replaces sealed data.
        KEYS.write().unwrap().lock(&root, true);
        assert_eq!(
            write(&page, "{}").unwrap_err().kind(),
            io::ErrorKind::PermissionDenied
        );
        write(&export, "still fine").unwrap();
        assert_eq!(
            seal_line(&log, "{}").unwrap_err().kind(),
            io::ErrorKind::PermissionDenied
        );
        KEYS.write().unwrap().locked.clear();
    }
}
