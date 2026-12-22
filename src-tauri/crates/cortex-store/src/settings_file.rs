//! JSON settings files: one way to find, read and save them.
//!
//! A module declares its file once,
//!
//! ```ignore
//! const FILE: SettingsFile<Settings> = SettingsFile::sealed("chat/slack.json");
//! ```
//!
//! and calls `FILE.load(config_dir)` and `FILE.save(config_dir, &settings)`. Saving writes a
//! temporary file and renames it over the old one, so a crash never leaves half a file. Loading
//! returns the default when the file is absent, and also when it cannot be read, after logging
//! why: a damaged settings file must not stop the app, but it must not pass silently either.
//!
//! Whether a file is sealed is part of its format. `sealed` files go through encryption at rest
//! ([`crate::at_rest`]), which seals any file under the config folder when it is turned on;
//! `plain` files are read and written as they are, because code outside the chat engine, or
//! another program, reads them with plain file I/O. Moving a file from one kind to the other
//! is a data migration, not a refactor.

use std::borrow::Borrow;
use std::io::{self, Write as _};
use std::marker::PhantomData;
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use serde::Serialize;

use crate::error::StoreError;

/// How a settings file is stored on disk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Storage {
    /// Sealed by encryption at rest when it is on.
    Sealed,
    /// Always plain JSON.
    Plain,
}

/// A JSON settings file at a fixed place under the config folder.
pub struct SettingsFile<T> {
    relative: &'static str,
    storage: Storage,
    _value: PhantomData<fn() -> T>,
}

impl<T> SettingsFile<T> {
    /// A file under the config folder that encryption at rest covers.
    pub const fn sealed(relative: &'static str) -> Self {
        Self {
            relative,
            storage: Storage::Sealed,
            _value: PhantomData,
        }
    }

    /// A file that stays plain JSON.
    pub const fn plain(relative: &'static str) -> Self {
        Self {
            relative,
            storage: Storage::Plain,
            _value: PhantomData,
        }
    }

    pub fn path(&self, config_dir: &Path) -> PathBuf {
        config_dir.join(self.relative)
    }
}

impl<T: Serialize + DeserializeOwned + Default> SettingsFile<T> {
    /// The saved value; the default when there is none, or (logged) when it cannot be read.
    pub fn load(&self, config_dir: &Path) -> T {
        self.try_load(config_dir).unwrap_or_else(|e| {
            log::warn!("{e}; using the defaults");
            T::default()
        })
    }

    /// The saved value, the default when there is none, or why it could not be read.
    pub fn try_load(&self, config_dir: &Path) -> Result<T, StoreError> {
        Ok(read_json(&self.path(config_dir), self.storage)?.unwrap_or_default())
    }

    /// Saves `value`: the file's type itself, or what it borrows as (a `&[T]` for a `Vec<T>`).
    pub fn save<V>(&self, config_dir: &Path, value: &V) -> Result<(), StoreError>
    where
        T: Borrow<V>,
        V: Serialize + ?Sized,
    {
        write_json(&self.path(config_dir), self.storage, value)
    }
}

/// Reads a JSON file: `None` when it does not exist.
pub fn read_json<T: DeserializeOwned>(
    path: &Path,
    storage: Storage,
) -> Result<Option<T>, StoreError> {
    let text = match storage {
        Storage::Sealed => crate::at_rest::read_to_string(path),
        Storage::Plain => {
            crate::io_stats::add_read(path);
            std::fs::read_to_string(path)
        }
    };
    let text = match text {
        Ok(text) => text,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(StoreError::read(path, e)),
    };
    serde_json::from_str(&text)
        .map(Some)
        .map_err(|source| StoreError::Parse {
            path: path.to_path_buf(),
            source,
        })
}

/// Writes a JSON file through a temporary file, so a crash never leaves half of it.
pub fn write_json<T: Serialize + ?Sized>(
    path: &Path,
    storage: Storage,
    value: &T,
) -> Result<(), StoreError> {
    let text = serde_json::to_string_pretty(value).map_err(|source| StoreError::Encode {
        path: path.to_path_buf(),
        source,
    })?;
    write_atomically(
        path,
        &path.with_extension("json.tmp"),
        storage,
        text.as_bytes(),
    )
}

/// Choose the representation for the final path and keep it valid through the rename.
pub(crate) fn write_atomically(
    path: &Path,
    tmp: &Path,
    storage: Storage,
    bytes: &[u8],
) -> Result<(), StoreError> {
    let publish = |stored: &[u8]| publish_bytes(path, tmp, stored);
    match storage {
        Storage::Sealed => crate::at_rest::with_stored_bytes(path, bytes, publish),
        Storage::Plain => publish(bytes),
    }
    .map_err(|e| StoreError::write(path, e))
}

/// Publish bytes already in their on-disk representation. For managed paths
/// the caller holds the mode lock until this returns.
pub(crate) fn publish_bytes(path: &Path, tmp: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut options = std::fs::File::options();
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.mode(0o600);
    }
    // A previous crash or another writer can leave the conventional sibling
    // occupied. Never truncate or rename a file we didn't create ourselves.
    options.write(true).create_new(true);
    let alternate;
    let (tmp, mut file) = match options.open(tmp) {
        Ok(file) => (tmp, file),
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists && !tmp.is_dir() => {
            alternate = path.with_file_name(format!(".save-{:016x}.tmp", rand::random::<u64>()));
            (alternate.as_path(), options.open(&alternate)?)
        }
        Err(e) => return Err(e),
    };
    let result = file.write_all(bytes);
    drop(file);
    result
        .and_then(|()| std::fs::rename(tmp, path))
        .inspect_err(|_| {
            let _ = std::fs::remove_file(tmp);
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    #[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
    struct Prefs {
        name: String,
        count: u32,
    }

    const SEALED: SettingsFile<Prefs> = SettingsFile::sealed("chat/test-prefs.json");
    const PLAIN: SettingsFile<Prefs> = SettingsFile::plain("accounts/x/test-prefs.json");

    #[test]
    fn atomic_saves_only_replace_or_clean_up_their_own_files() {
        let dir = tempfile::tempdir().unwrap();
        let path = SEALED.path(dir.path());
        let tmp = path.with_extension("json.tmp");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&tmp, b"another save").unwrap();
        SEALED.save(dir.path(), &Prefs::default()).unwrap();
        assert_eq!(std::fs::read(&tmp).unwrap(), b"another save");
        assert_eq!(SEALED.try_load(dir.path()).unwrap(), Prefs::default());

        let blocked = path.with_file_name("directory");
        std::fs::create_dir(&blocked).unwrap();
        assert!(publish_bytes(&blocked, &tmp, b"cannot rename").is_err());
        assert_eq!(std::fs::read(&tmp).unwrap(), b"another save");
        assert_eq!(
            std::fs::read_dir(path.parent().unwrap()).unwrap().count(),
            3
        );
    }

    #[test]
    fn managed_writes_recheck_the_marker_but_explicit_plain_files_stay_plain() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        crate::at_rest::unlock(root.to_owned(), None);
        SEALED.save(root, &Prefs::default()).unwrap();
        let path = SEALED.path(root);
        let original = std::fs::read(&path).unwrap();
        assert_eq!(
            serde_json::from_slice::<Prefs>(&original).unwrap(),
            Prefs::default()
        );
        std::fs::remove_file(root.join("chat/encryption.json")).unwrap();
        let changed = Prefs {
            name: "updated".into(),
            count: 2,
        };
        assert!(SEALED.save(root, &changed).unwrap_err().is_locked());
        assert_eq!(std::fs::read(&path).unwrap(), original);
        assert!(!path.with_extension("json.tmp").exists());
        PLAIN.save(root, &changed).unwrap();
        assert_eq!(PLAIN.load(root), changed);
        // A different process enabled encryption while this client had no key.
        let marker = root.join("chat/encryption.json");
        std::fs::write(&marker, br#"{"enabled":true}"#).unwrap();
        assert!(SEALED.save(root, &changed).unwrap_err().is_locked());
        assert_eq!(std::fs::read(&path).unwrap(), original);
    }

    #[test]
    fn absent_is_the_default_and_saved_comes_back() {
        let dir = tempfile::tempdir().unwrap();
        for file in [&SEALED, &PLAIN] {
            assert_eq!(file.load(dir.path()), Prefs::default());
            let value = Prefs {
                name: "a".into(),
                count: 3,
            };
            file.save(dir.path(), &value).unwrap();
            assert_eq!(file.load(dir.path()), value);
            assert!(!file.path(dir.path()).with_extension("json.tmp").exists());
        }
    }

    #[test]
    fn an_unreadable_file_is_reported_and_loads_as_the_default() {
        let dir = tempfile::tempdir().unwrap();
        let path = PLAIN.path(dir.path());
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "{ not json").unwrap();
        assert!(matches!(
            PLAIN.try_load(dir.path()),
            Err(StoreError::Parse { .. })
        ));
        assert_eq!(PLAIN.load(dir.path()), Prefs::default());
    }

    #[test]
    fn plain_files_are_plain_json() {
        let dir = tempfile::tempdir().unwrap();
        PLAIN
            .save(
                dir.path(),
                &Prefs {
                    name: "b".into(),
                    count: 1,
                },
            )
            .unwrap();
        let text = std::fs::read_to_string(PLAIN.path(dir.path())).unwrap();
        assert!(text.contains("\"name\": \"b\""));
    }
}
