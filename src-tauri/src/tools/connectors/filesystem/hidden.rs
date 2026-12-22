//! The files a session's tools are kept from, known by whichever name leads to them.

use crate::support::folder::Held;
use crate::tools::error::ToolError;
use std::fs::Metadata;
use std::path::{Path, PathBuf};

/// Files a session's tools are kept from (a code task's copied `.env`, in the app's data), with
/// what identifies each however it is named: its path, the real file it resolves to (so a link
/// to it is known) and, on Unix, its device and inode, so a hard link to it is known too.
#[derive(Default)]
pub(super) struct Hidden(Vec<HiddenFile>);

struct HiddenFile {
    path: PathBuf,
    real: Option<PathBuf>,
    id: Option<(u64, u64)>,
}

impl Hidden {
    pub(super) fn new(paths: &[PathBuf]) -> Self {
        Self(
            paths
                .iter()
                .map(|path| HiddenFile {
                    path: path.clone(),
                    real: path.canonicalize().ok(),
                    id: file_id(path),
                })
                .collect(),
        )
    }

    /// Whether `path` is one of the files, or leads to one.
    pub(super) fn covers(&self, path: &Path) -> bool {
        if self.0.is_empty() {
            return false;
        }
        let real = path.canonicalize().ok();
        let id = file_id(path);
        self.0.iter().any(|hidden| {
            hidden.path == path
                || real
                    .as_ref()
                    .is_some_and(|r| *r == hidden.path || hidden.real.as_ref() == Some(r))
                || (id.is_some() && id == hidden.id)
        })
    }

    /// Whether an open file is one of them, whatever its path was.
    pub(super) fn holds(&self, held: &Held) -> bool {
        if self.0.is_empty() {
            return false;
        }
        let id = held.metadata().ok().and_then(|meta| id_of(&meta));
        id.is_some() && self.0.iter().any(|hidden| hidden.id == id)
    }

    /// The files' names, without their folder, for the tools' descriptions.
    pub(super) fn names(&self) -> Vec<String> {
        let mut names: Vec<String> = Vec::new();
        for name in self
            .0
            .iter()
            .filter_map(|hidden| hidden.path.file_name())
            .map(|n| n.to_string_lossy().into_owned())
        {
            if !names.contains(&name) {
                names.push(name);
            }
        }
        names
    }
}

/// A file's device and inode, following links; `None` where the platform has no stable id.
fn file_id(path: &Path) -> Option<(u64, u64)> {
    std::fs::metadata(path).ok().and_then(|meta| id_of(&meta))
}

fn id_of(meta: &Metadata) -> Option<(u64, u64)> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt as _;
        Some((meta.dev(), meta.ino()))
    }
    #[cfg(not(unix))]
    {
        let _ = meta;
        None
    }
}

/// The refusal of one of the files, named `path`.
pub(super) fn kept_from(path: &Path) -> ToolError {
    ToolError::AccessDenied(format!(
        "{} is a copy of this task's local settings, such as keys, that the app keeps for the \
         commands the user starts; tools may not open or list it. Do not try another way; ask \
         the user for any value you need",
        path.file_name().map_or_else(
            || path.display().to_string(),
            |n| n.to_string_lossy().into_owned()
        )
    ))
}
