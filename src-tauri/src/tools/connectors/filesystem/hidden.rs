//! The files a session's tools are kept from, known by whichever name leads to them.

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
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt as _;
        std::fs::metadata(path).ok().map(|m| (m.dev(), m.ino()))
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        None
    }
}
