//! The data folder and the shared one, as sync reaches them: held open, each file from there and
//! never through a link (`support/folder.rs`).

use std::collections::BTreeSet;
use std::io::{self, Read as _, Write as _};
use std::path::Path;

use super::{is_item_name, sha256, Report};
use crate::support::folder::{is_link, Entry, Folder};

/// Larger files are left out (attachments live inside conversations already).
pub(super) const MAX_FILE: u64 = 25 * 1024 * 1024;
/// The largest item: such a file in base64, and room for what the item says of it.
pub(super) const MAX_ITEM: u64 = MAX_FILE / 3 * 4 + 1024 * 1024;
/// All the items together, which a sync holds in memory.
pub(super) const MAX_ITEMS: u64 = 4 * 1024 * 1024 * 1024;
/// Said in Settings, which lists both (`SYNC_LIMITS` in `settings/profile.ts`).
pub(super) const TOO_LARGE: &str = "This file in the sync folder is too large, so nothing was synced. Nothing was changed or deleted. It may be damaged: your sync service may have an earlier version.";
pub(super) const TOO_MUCH: &str = "The sync folder holds more than 4 GB, which is more than Cortex can sync. Nothing was changed or deleted. To go on, remove what you no longer need on each computer and choose an empty sync folder.";

/// Whether the items among `entries` are more than a sync takes, by their sizes.
pub(super) fn too_much(entries: &[io::Result<std::fs::DirEntry>]) -> bool {
    let items = (entries.iter().flatten())
        .filter(|entry| is_item_name(&entry.file_name().to_string_lossy()));
    let sizes = items.filter_map(|entry| entry.metadata().ok().map(|m| m.len()));
    sizes.sum::<u64>() > MAX_ITEMS
}

pub(super) struct Place(Folder);

impl Place {
    /// `dir` itself may be reached by a link: the person chose it.
    pub(super) fn open(dir: &Path) -> io::Result<Self> {
        Ok(Self(Folder::open(&dir.canonicalize()?)?))
    }

    pub(super) fn folder(&self) -> &Folder {
        &self.0
    }

    /// What the file at `path` holds; `FileTooLarge` when that is more than `most`.
    pub(super) fn read(&self, path: &str, most: u64) -> io::Result<Vec<u8>> {
        let held = self.0.hold(Path::new(path))?;
        if !held.is_file() {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let mut bytes = Vec::new();
        held.read()?.take(most + 1).read_to_end(&mut bytes)?;
        match bytes.len() as u64 > most {
            true => Err(io::ErrorKind::FileTooLarge.into()),
            false => Ok(bytes),
        }
    }

    /// Fails unless the file at `path` still holds what has the hash `expected`, or is still not
    /// there with `None`.
    pub(super) fn check(&self, path: &str, expected: Option<&str>) -> io::Result<()> {
        let changed = || io::Error::other("The local file changed during sync.");
        match (self.0.hold(Path::new(path)), expected) {
            (Err(e), None) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            (Err(e), _) => Err(e),
            (Ok(held), Some(hash))
                if held.metadata()?.len() <= MAX_FILE
                    && sha256(&self.read(path, MAX_FILE)?) == hash =>
            {
                Ok(())
            }
            _ => Err(changed()),
        }
    }

    /// Puts `bytes` at `path` in one step, in place of what is there.
    pub(super) fn replace(&self, path: &str, bytes: &[u8]) -> io::Result<()> {
        let path = Path::new(path);
        let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
            return Err(io::ErrorKind::InvalidInput.into());
        };
        let parent = self.0.make_folders(parent)?;
        let tmp = format!(".sync-{:016x}.tmp", rand::random::<u64>());
        let mut file = parent.make_file(tmp.as_ref())?;
        let written = (|| {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt as _;
                file.set_permissions(std::fs::Permissions::from_mode(0o600))?;
            }
            file.write_all(bytes)
        })();
        drop(file);
        written
            .and_then(|()| parent.give_over(tmp.as_ref(), &parent, name))
            .inspect_err(|_| {
                let _ = parent.remove(tmp.as_ref());
            })
    }

    /// Removes the file at `path`.
    pub(super) fn remove(&self, path: &str) -> io::Result<()> {
        let path = Path::new(path);
        let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
            return Err(io::ErrorKind::InvalidInput.into());
        };
        self.0.hold(parent)?.remove(name)
    }
}

/// `path`, from the folder, as the items name it.
pub(super) fn named(path: &Path) -> String {
    let parts: Vec<_> = path
        .components()
        .map(|part| part.as_os_str().to_string_lossy())
        .collect();
    parts.join("/")
}

/// Paths (relative to the config folder, with `/`) of the files that sync. A link is no file of
/// the folder: it is left out and named in the report.
pub(super) fn local_files(place: &Place, report: &mut Report) -> BTreeSet<String> {
    let folder = place.folder();
    let mut out = BTreeSet::new();
    let mut add = |path: &Path, report: &mut Report| {
        let rel = named(path);
        // What a mini app stored stays on this computer (change `app-storage`).
        if rel.ends_with(cortex_store::artifacts::APP_DATA) {
            return;
        }
        match folder.hold(path).and_then(|held| held.metadata()) {
            Ok(m) if m.is_file() && m.len() <= MAX_FILE => {
                out.insert(rel);
            }
            Err(e) if is_link(&e) => report.leave_link(&rel),
            _ => {}
        }
    };
    for file in [
        "agents.json",
        "memories.json",
        "knowledge.json",
        "projects.json",
        "instructions.json",
    ] {
        add(&Path::new("chat").join(file), report);
    }
    let conversations = Path::new("chat/conversations");
    match folder.list(conversations, usize::MAX) {
        Ok(entries) => {
            for entry in entries {
                if entry.relative.extension().is_some_and(|x| x == "json") {
                    add(&entry.relative, report);
                }
            }
        }
        Err(e) if is_link(&e) => report.leave_link(&named(conversations)),
        Err(_) => {}
    }
    // `chat/canvases` holds canvases from before the artifact store, no longer read; it stays
    // listed so they are not taken for deletions and removed on the other devices.
    for dir in [
        "chat/agents",
        "chat/artifact-store",
        "chat/canvases",
        "skills",
    ] {
        if folder.hold(Path::new(dir)).is_err_and(|e| is_link(&e)) {
            report.leave_link(dir);
        }
        let ours = |entry: &Entry| {
            let name = entry.relative.file_name().unwrap_or_default();
            let name = name.to_string_lossy();
            entry.depth == 0 || !(name.starts_with('.') || name.ends_with(".tmp"))
        };
        for entry in folder.walk(Path::new(dir), ours) {
            if entry.kind.is_symlink() {
                report.leave_link(&named(&entry.relative));
            } else if !entry.kind.is_dir() {
                add(&entry.relative, report);
            }
        }
    }
    out
}
