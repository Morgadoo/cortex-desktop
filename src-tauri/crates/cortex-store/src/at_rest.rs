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

use std::io;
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

/// Where encryption stands for the settings folder.
struct Keys {
    /// The settings folder, its key, and whether the switch is on (everything covered is
    /// sealed) or off (only [`ALWAYS_SEALED`]).
    open: RwLock<Option<(PathBuf, [u8; 32], bool)>>,
    /// The settings folder (or, with the switch off, the [`ALWAYS_SEALED`] folders), while it is
    /// encrypted but its key could not be read: nothing may be written there, or plain files and
    /// empty defaults would replace sealed data.
    locked: RwLock<Vec<PathBuf>>,
}

// Process-wide: every read and write of the settings folder, from any part of the app or the CLI,
// goes through this module with only a path, and all of them must seal with the same key (or
// refuse to write while it is locked).
static KEYS: Keys = Keys {
    open: RwLock::new(None),
    locked: RwLock::new(Vec::new()),
};

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Marker {
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub enabled: bool,
    /// On, but the key could not be read from the keychain.
    pub locked: bool,
    pub sealed: usize,
    pub plain: usize,
}

fn marker_path(config_dir: &Path) -> PathBuf {
    config_dir.join("chat").join("encryption.json")
}

pub fn marker(config_dir: &Path) -> Marker {
    std::fs::read_to_string(marker_path(config_dir))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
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
    crate::io_stats::add_read(path.as_ref());
    let data = std::fs::read(path)?;
    if !data.starts_with(MAGIC) {
        return Ok(data);
    }
    match KEYS.open.read().unwrap().as_ref() {
        Some((_, key, _)) => open(key, &data),
        None => Err(io::Error::new(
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
    match KEYS.open.read().unwrap().as_ref() {
        Some((_, key, _)) => open(key, &data),
        None => Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "this file is encrypted and the key is not available",
        )),
    }
}

/// What to put on disk for `contents` at `path`: sealed when [`write`] would seal it. For code
/// that writes the file itself.
pub fn seal_for(path: &Path, contents: &[u8]) -> io::Result<Vec<u8>> {
    if KEYS
        .locked
        .read()
        .unwrap()
        .iter()
        .any(|root| path.starts_with(root))
    {
        return Err(io::Error::new(io::ErrorKind::PermissionDenied, "Cortex's data is encrypted and locked (the keychain did not give the key); nothing is saved until it is unlocked"));
    }
    match KEYS.open.read().unwrap().as_ref() {
        Some((root, key, all)) if sealed_path(root, path, *all) => seal(key, contents),
        _ => Ok(contents.to_vec()),
    }
}

/// One line of an append-only log at `path`, as [`seal_for`] would store it: the JSON itself, or,
/// sealed, the sealed bytes in base64 (which never starts with `{`). The line has no newline.
pub fn seal_line(path: &Path, json: &str) -> io::Result<String> {
    use base64::Engine as _;
    let bytes = seal_for(path, json.as_bytes())?;
    if bytes.starts_with(MAGIC) {
        Ok(base64::engine::general_purpose::STANDARD.encode(bytes))
    } else {
        Ok(json.to_string())
    }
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
    if KEYS
        .locked
        .read()
        .unwrap()
        .iter()
        .any(|root| path.starts_with(root))
    {
        return Err(io::Error::new(io::ErrorKind::PermissionDenied, "Cortex's data is encrypted and locked (the keychain did not give the key); nothing is saved until it is unlocked"));
    }
    let sealed = match KEYS.open.read().unwrap().as_ref() {
        Some((root, key, all)) if sealed_path(root, path, *all) => {
            Some(seal(key, contents.as_ref())?)
        }
        _ => None,
    };
    match sealed {
        Some(bytes) => std::fs::write(path, bytes),
        None => std::fs::write(path, contents),
    }
}

/// The files under the settings folder that encryption covers: with the switch on (`all`), or
/// with it off.
fn covered(config_dir: &Path, all: bool) -> Vec<PathBuf> {
    walkdir::WalkDir::new(config_dir)
        .into_iter()
        .filter_entry(|e| {
            let converted = e.path().strip_prefix(config_dir).map_or(true, |rel| {
                !NOT_CONVERTED.iter().any(|p| rel.starts_with(p))
            });
            e.depth() == 0
                || converted && sealed_path(config_dir, e.path(), all)
                // With the switch off, the way down to the artifact store.
                || (!all
                    && e.path().strip_prefix(config_dir).is_ok_and(|rel| {
                        ALWAYS_SEALED
                            .iter()
                            .any(|p| Path::new(p).starts_with(rel))
                    }))
        })
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_file())
        // Only the chat data; the app's own settings and accounts stay where they are.
        .filter(|e| {
            e.path()
                .strip_prefix(config_dir)
                .is_ok_and(|r| r.starts_with("chat"))
        })
        .map(|e| e.into_path())
        .collect()
}

fn is_sealed(path: &Path) -> bool {
    use std::io::Read as _;
    let mut head = [0u8; 10];
    std::fs::File::open(path)
        .and_then(|mut f| f.read_exact(&mut head))
        .is_ok()
        && head == MAGIC
}

pub fn status(config_dir: &Path) -> Status {
    let enabled = marker(config_dir).enabled;
    let locked =
        enabled && (KEYS.open.read().unwrap().is_none() || !KEYS.locked.read().unwrap().is_empty());
    let files = covered(config_dir, enabled);
    let sealed = files.iter().filter(|p| is_sealed(p)).count();
    Status {
        enabled,
        locked,
        sealed,
        plain: files.len() - sealed,
    }
}

/// Rewrites every covered file through [`write`] (sealing when on, opening when off).
fn rewrite_all(config_dir: &Path, all: bool) -> Result<usize, String> {
    let mut n = 0;
    for path in covered(config_dir, all) {
        let data = read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let tmp = path.with_extension("rest-tmp");
        write(&tmp, &data).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
        n += 1;
    }
    Ok(n)
}

fn save_marker(config_dir: &Path, enabled: bool) -> Result<(), String> {
    let p = marker_path(config_dir);
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(
        p,
        serde_json::to_string(&Marker { enabled }).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())
}

/// Turns encryption on with `key` (a new one from [`enable`]); seals what is there.
pub fn enable_with(config_dir: &Path, key: [u8; 32]) -> Result<usize, String> {
    *KEYS.open.write().unwrap() = Some((config_dir.to_path_buf(), key, true));
    save_marker(config_dir, true)?;
    rewrite_all(config_dir, true)
}

/// Turns encryption off: every file is written back in the clear, except the artifact store
/// ([`ALWAYS_SEALED`]), and the key is let go. The app then holds it again with [`hold`], so the
/// artifact store stays readable and sealed.
pub fn disable_files(config_dir: &Path) -> Result<usize, String> {
    // Open with the key, then write plain.
    let key = KEYS.open.read().unwrap().as_ref().map(|(_, k, _)| *k);
    let mut n = 0;
    for path in covered(config_dir, true) {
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
        let plain = open(
            &key.ok_or("The key is not available, so the files cannot be decrypted.")?,
            &data,
        )
        .map_err(|e| format!("{}: {e}", path.display()))?;
        let tmp = path.with_extension("rest-tmp");
        std::fs::write(&tmp, plain).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
        n += 1;
    }
    *KEYS.open.write().unwrap() = None;
    save_marker(config_dir, false)?;
    Ok(n)
}

/// Whether the store is unlocked: encryption is on and its key is in hand.
pub fn is_unlocked() -> bool {
    KEYS.open
        .read()
        .unwrap()
        .as_ref()
        .is_some_and(|(_, _, all)| *all)
}

/// The key in hand, with the switch on or off: the one to turn encryption on with.
pub fn held_key() -> Option<[u8; 32]> {
    KEYS.open.read().unwrap().as_ref().map(|(_, k, _)| *k)
}

/// Only release this profile's write blocks after installing its key on retry.
fn release_locks(config_dir: &Path) {
    KEYS.locked
        .write()
        .unwrap()
        .retain(|p| p != config_dir && !ALWAYS_SEALED.iter().any(|d| p == &config_dir.join(d)));
}

/// With the switch off: holds `key` for the artifact store, which is then sealed, and seals what
/// it holds in the clear (written by an earlier version or while no key was in hand).
pub fn hold(config_dir: &Path, key: [u8; 32]) {
    *KEYS.open.write().unwrap() = Some((config_dir.to_path_buf(), key, false));
    release_locks(config_dir);
    for path in covered(config_dir, false)
        .into_iter()
        .filter(|p| !is_sealed(p))
    {
        let sealed = read(&path).and_then(|data| {
            let tmp = path.with_extension("rest-tmp");
            write(&tmp, &data)?;
            std::fs::rename(&tmp, &path)
        });
        if let Err(e) = sealed {
            eprintln!("cortex: could not seal {}: {e}", path.display());
        }
    }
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
    let bytes = (0..32)
        .map(|i| u8::from_str_radix(hex.get(i * 2..i * 2 + 2)?, 16).ok())
        .collect::<Option<Vec<u8>>>()?;
    <[u8; 32]>::try_from(bytes).ok()
}

/// At start, with the key the app read from the keychain: unlocks the folder, sealing anything
/// left in the clear, or, without a key, locks it so nothing plain replaces sealed data. With
/// the switch off, the same holds for the artifact store alone.
pub fn unlock(config_dir: PathBuf, key: Option<[u8; 32]>) {
    if !marker(&config_dir).enabled {
        match key {
            Some(key) => hold(&config_dir, key),
            None => {
                eprintln!("cortex: the key that seals artifacts could not be read from the keychain; no artifact and no activity-log entry will be saved until it can be");
                *KEYS.locked.write().unwrap() =
                    ALWAYS_SEALED.iter().map(|p| config_dir.join(p)).collect();
            }
        }
        return;
    }
    match key {
        Some(key) => {
            *KEYS.open.write().unwrap() = Some((config_dir.clone(), key, true));
            release_locks(&config_dir);
            // Anything left in the clear (written before encryption finished) is sealed now.
            if status(&config_dir).plain > 0 {
                if let Err(e) = rewrite_all(&config_dir, true) {
                    eprintln!("cortex: could not finish encrypting: {e}");
                }
            }
        }
        None => {
            eprintln!("cortex: data on this computer is encrypted, but its key could not be read from the keychain; nothing will be saved until it can be");
            *KEYS.locked.write().unwrap() = vec![config_dir];
        }
    }
}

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
        *KEYS.locked.write().unwrap() = vec![root.clone()];
        assert_eq!(
            write(&page, "{}").unwrap_err().kind(),
            io::ErrorKind::PermissionDenied
        );
        write(&export, "still fine").unwrap();
        assert_eq!(
            seal_line(&log, "{}").unwrap_err().kind(),
            io::ErrorKind::PermissionDenied
        );
        KEYS.locked.write().unwrap().clear();
    }
}
