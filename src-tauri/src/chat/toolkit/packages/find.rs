//! The files of a repository that say which packages it uses.

use std::io::{self, Read as _};
use std::path::{Path, PathBuf};

use cortex_packages::lockfile::{LockfileKind, LARGEST};
use cortex_packages::manifest::ManifestKind;
use cortex_packages::Ecosystem;

use crate::support::folder::{Entry, Folder};

/// Folders inside folders. The deepest projects of large repositories are some six down.
const DEEPEST: usize = 12;
/// Files and folders looked at in one repository.
const MOST_ENTRIES: usize = 200_000;
/// Files of packages read in one repository.
pub(super) const MOST_FILES: usize = 500;

/// What a file is, by its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Is {
    Lockfile(LockfileKind),
    Manifest(ManifestKind),
    /// A file of another tool of the same languages, which is not read.
    Other(Ecosystem),
}

impl Is {
    /// `folder` is the one the file is in.
    pub(super) fn of(folder: &Path, name: &str) -> Option<Self> {
        // Many Python projects have `requirements/dev.txt` and others beside it.
        let in_requirements = folder.file_name().is_some_and(|f| f == "requirements");
        if in_requirements && name.ends_with(".txt") {
            return Some(Self::Lockfile(LockfileKind::Requirements));
        }
        let other = || {
            Some(match name {
                "bun.lock" | "bun.lockb" | "deno.lock" => Ecosystem::Npm,
                "Pipfile" | "Pipfile.lock" | "pdm.lock" | "pylock.toml" | "setup.py" => {
                    Ecosystem::PyPi
                }
                _ => return None,
            })
        };
        LockfileKind::of(name)
            .map(Self::Lockfile)
            .or_else(|| ManifestKind::of(name).map(Self::Manifest))
            .or_else(|| other().map(Self::Other))
    }

    pub(super) fn ecosystem(self) -> Ecosystem {
        match self {
            Self::Lockfile(kind) => kind.ecosystem(),
            Self::Manifest(kind) => kind.ecosystem(),
            Self::Other(ecosystem) => ecosystem,
        }
    }
}

pub(super) struct Found {
    pub is: Is,
    path: PathBuf,
    /// Its folder from the repository's, with `/`; empty for that one.
    pub folder: String,
    /// The same with its name.
    pub shown: String,
    pub is_link: bool,
}

/// Whether a folder of this name is a tool's, or hidden.
pub(super) fn is_passed_over(name: &str) -> bool {
    name.starts_with('.') || matches!(name, "node_modules" | "target")
}

/// The files in `folder` and below it, by path, and whether all of it was looked at. What tools
/// put there (`node_modules`, `target`, a Python environment) and hidden folders are passed over,
/// and a link is never followed.
pub(super) fn find(folder: &Folder) -> (Vec<Found>, bool) {
    let mut files = std::collections::BTreeMap::new();
    let mut whole = true;
    let mut left = MOST_ENTRIES;
    let mut waiting = vec![PathBuf::new()];
    while let Some(at) = waiting.pop() {
        // Each is held with the path of its folder, so a long one takes the room of several.
        let each = 1 + at.as_os_str().len() / 256;
        let Ok(mut entries) = folder.list(&at, left / each + 1) else {
            whole = false;
            continue;
        };
        if entries.len() > left / each {
            whole = false;
            break;
        }
        left -= entries.len() * each;
        entries.sort_by(|a, b| a.relative.cmp(&b.relative));
        if entries.iter().any(|e| name(e) == "pyvenv.cfg") {
            continue;
        }
        for entry in entries {
            let name = name(&entry);
            if entry.kind.is_dir() {
                if is_passed_over(&name) {
                    continue;
                }
                if entry.depth > DEEPEST {
                    whole = false;
                } else {
                    waiting.push(entry.relative);
                }
            } else if let Some(is) = Is::of(&at, &name) {
                let found = Found {
                    is,
                    folder: with_slashes(&at),
                    shown: with_slashes(&entry.relative),
                    path: entry.relative,
                    is_link: entry.kind.is_symlink(),
                };
                files.insert((found.shown.clone(), found.path.clone()), found);
                // The last by path goes when there are more than are read.
                whole &= files.len() <= MOST_FILES || files.pop_last().is_none();
            }
        }
    }
    (files.into_values().collect(), whole)
}

/// The contents of a file, or a little more than is ever understood of one that is too large.
pub(super) fn read(folder: &Folder, file: &Found) -> io::Result<Vec<u8>> {
    let held = folder.hold(&file.path)?;
    // A pipe with this name would be waited for without end.
    if !held.is_file() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let mut bytes = Vec::new();
    let most = LARGEST as u64 + 1;
    held.read()?.take(most).read_to_end(&mut bytes)?;
    Ok(bytes)
}

fn name(entry: &Entry) -> String {
    let name = entry.relative.file_name().unwrap_or_default();
    name.to_string_lossy().into_owned()
}

fn with_slashes(path: &Path) -> String {
    let parts: Vec<_> = path.iter().map(|part| part.to_string_lossy()).collect();
    parts.join("/")
}
