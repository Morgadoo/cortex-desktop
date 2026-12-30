//! The file a call works on. Its path is resolved and checked once; the file is then held from
//! the allowed folder it was found in ([`Folder`]), so what the tool reads and writes is what was
//! checked.

use super::*;
use crate::support::folder::{is_link, Folder, Held};
use crate::tools::allowed_folder::{AllowedFolder, Refused};
use crate::tools::session_scope::Saving;

/// Where a call's path really is: the allowed folder it is in, open, and the way from there.
pub(super) struct Target {
    pub(super) folder: Folder,
    pub(super) relative: PathBuf,
    root: AllowedFolder,
}

/// The folder no longer is as it was when the path was checked.
fn changed(path: &Path) -> ToolError {
    ToolError::ExecutionFailed(format!(
        "{} changed while it was being opened; try again",
        path.display()
    ))
}

/// Why the allowed folder at `path` is not used.
pub(super) fn refused(path: &Path, why: Refused) -> ToolError {
    ToolError::AccessDenied(format!("{}: {why}", path.display()))
}

pub(super) fn not_a_file(path: &Path) -> ToolError {
    ToolError::InvalidInput(format!("not a file: {}", path.display()))
}

impl Target {
    /// `canonical`, a path without links in the allowed folder `root`.
    pub(super) fn new(root: &AllowedFolder, canonical: &Path) -> Result<Self, ToolError> {
        let relative = canonical
            .strip_prefix(&root.path)
            .map_err(|e| ToolError::InvalidInput(format!("invalid path: {e}")))?;
        Ok(Self {
            folder: Folder::allowed(root).map_err(|why| refused(&root.path, why))?,
            relative: relative.to_path_buf(),
            root: root.clone(),
        })
    }

    /// Saves what the file is before the tool reads it to change it. Saving takes as long as the
    /// disk does, so it comes before the reading: what the person saves meanwhile is read.
    pub(super) async fn save(&self, reach: &Reach) -> Result<(), ToolError> {
        if reach.scope.saves_in(&self.root.path).is_none() {
            return Ok(());
        }
        let held = self.hold(&reach.hidden)?;
        if held.is_some_and(|held| !held.is_file()) {
            return Err(not_a_file(&self.path()));
        }
        self.tell(reach, |saves, folder, file| {
            saves.before_change(folder, file)
        })
        .await;
        Ok(())
    }

    /// Notes what the tool made of it.
    pub(super) async fn changed(&self, reach: &Reach) {
        self.tell(reach, |saves, folder, file| {
            saves.after_change(folder, file)
        })
        .await;
    }

    /// Writes `contents` into `held`, the file at this path, and notes what it is now, also when
    /// that failed half way. `false` when another program took the path meanwhile.
    pub(super) async fn rewrite(
        &self,
        reach: &Reach,
        held: &Held,
        contents: &str,
    ) -> Result<bool, ToolError> {
        let written = held.rewrite(contents.as_bytes());
        let ours = self.still_has(held);
        if ours {
            self.changed(reach).await;
        }
        written.map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;
        Ok(ours)
    }

    async fn tell(&self, reach: &Reach, what: fn(&dyn Saving, &AllowedFolder, &Path)) {
        let Some(saves) = reach.scope.saves_in(&self.root.path).cloned() else {
            return;
        };
        let (root, relative) = (self.root.clone(), self.relative.clone());
        let done = tokio::task::spawn_blocking(move || what(saves.as_ref(), &root, &relative));
        if let Err(e) = done.await {
            log::warn!("saving a file for the restore point failed: {e}");
        }
    }

    /// Its path, as the answers name it.
    pub(super) fn path(&self) -> PathBuf {
        self.folder.path_of(&self.relative)
    }

    /// The file itself, held, or `None` when nothing is there. One the session is kept from is
    /// refused, whichever name led to it.
    pub(super) fn hold(&self, hidden: &Hidden) -> Result<Option<Held>, ToolError> {
        let held = match self.folder.hold(&self.relative) {
            Ok(held) => held,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(self.failed(&e)),
        };
        if hidden.holds(&held) {
            return Err(kept_from(&self.path()));
        }
        Ok(Some(held))
    }

    /// [`Self::hold`] for a tool that needs a file there.
    pub(super) fn hold_file(&self, hidden: &Hidden) -> Result<Held, ToolError> {
        self.hold(hidden)?
            .filter(Held::is_file)
            .ok_or_else(|| not_a_file(&self.path()))
    }

    /// Makes the file with `contents`, and the folders it needs. `false` when something has its
    /// name by now, and nothing was written.
    pub(super) fn create(&self, contents: &str) -> Result<bool, ToolError> {
        let (Some(parent), Some(name)) = (self.relative.parent(), self.relative.file_name()) else {
            return Err(ToolError::InvalidInput("path has no file name".into()));
        };
        let folder = self.folder.make_folders(parent).map_err(|e| {
            if is_link(&e) {
                return changed(&self.path());
            }
            ToolError::ExecutionFailed(format!(
                "could not create the folder {}: {e}",
                self.folder.path_of(parent).display()
            ))
        })?;
        match folder.create(name, contents.as_bytes()) {
            Ok(()) => Ok(true),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(false),
            Err(e) => Err(self.failed(&e)),
        }
    }

    /// Whether the file `held` holds is still the one at this path.
    fn still_has(&self, held: &Held) -> bool {
        self.folder.still_has(&self.relative, held)
    }

    fn failed(&self, e: &std::io::Error) -> ToolError {
        if is_link(e) {
            changed(&self.path())
        } else {
            ToolError::ExecutionFailed(e.to_string())
        }
    }
}
