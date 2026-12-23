//! The files the app itself keeps in a conversation's workspace: a run's program, pictures,
//! videos, the source of an animation. What runs there may change all of it, so each file is
//! reached from the workspace held open ([`Folder`]), with no link on the way, and a new file
//! takes the place of whatever has its name.

use std::ffi::OsStr;
use std::io::{self, Read as _};
use std::path::{Path, PathBuf};

use crate::chat::at_rest;
use crate::chat::error::ChatError;
use crate::support::folder::{is_link, Folder, Held};

/// A conversation's workspace, held open.
pub(in crate::chat) struct Workspace {
    /// Where the app says it is: what encryption at rest goes by.
    named: PathBuf,
    folder: Folder,
}

impl Workspace {
    /// Opens the workspace of `conversation_id`, made when it is missing.
    pub(in crate::chat) fn open(
        config_dir: &Path,
        conversation_id: &str,
    ) -> Result<Self, ChatError> {
        let named = super::workspace(config_dir, conversation_id)?;
        let folder = std::fs::create_dir_all(&named)
            .and_then(|()| named.canonicalize())
            .and_then(|real| Folder::open(&real))
            .map_err(ChatError::internal)?;
        Ok(Self { named, folder })
    }

    /// The path of `relative`, to name it; never to open it.
    #[cfg_attr(not(feature = "media-extra"), allow(dead_code))]
    pub(in crate::chat) fn path_of(&self, relative: &str) -> PathBuf {
        self.folder.path_of(Path::new(relative))
    }

    /// The folder at `relative`, made where it is missing.
    pub(in crate::chat) fn make_folder(&self, relative: &str) -> Result<Held, ChatError> {
        self.folder.make_folders(Path::new(relative)).map_err(|e| {
            if is_link(&e) || e.kind() == io::ErrorKind::NotADirectory {
                ChatError::Invalid(format!(
                    "`{relative}` in the workspace is not a folder; remove it or use another name."
                ))
            } else {
                ChatError::internal(e)
            }
        })
    }

    /// Writes `contents` to the file at `relative`, a new one, in place of what has that name.
    /// The folders it needs are made.
    pub(in crate::chat) fn save(&self, relative: &str, contents: &[u8]) -> Result<(), ChatError> {
        let (parent, name) = split(relative);
        let folder = self.make_folder(parent)?;
        at_rest::with_stored_bytes(&self.named.join(relative), contents, |bytes| {
            folder.replace(name, bytes)
        })
        .map_err(|e| not_a_file(relative, e))
    }

    /// Writes `contents` to the file at `relative`, to be read only. It fails when something has
    /// that name.
    pub(in crate::chat) fn lend(&self, relative: &str, contents: &[u8]) -> Result<(), ChatError> {
        let (parent, name) = split(relative);
        let folder = self.make_folder(parent)?;
        at_rest::with_stored_bytes(&self.named.join(relative), contents, |bytes| {
            folder.create(name, bytes)
        })
        .map_err(|e| not_a_file(relative, e))?;
        // Elsewhere a file that is only to be read cannot be removed either.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let held = self.folder.hold(Path::new(relative));
            let _ = held.and_then(|file| {
                std::fs::set_permissions(file.at(), std::fs::Permissions::from_mode(0o444))
            });
        }
        Ok(())
    }

    /// The names in the folder at `relative`; none when it is not there.
    pub(in crate::chat) fn names(&self, relative: &str) -> Vec<String> {
        let entries = self.folder.list(Path::new(relative), usize::MAX);
        let name = |path: PathBuf| path.file_name()?.to_str().map(str::to_string);
        let entries = entries.unwrap_or_default().into_iter();
        entries.filter_map(|entry| name(entry.relative)).collect()
    }

    /// Moves the app's own file at `from`, on the same disk, to `relative`.
    #[cfg_attr(not(feature = "media-extra"), allow(dead_code))]
    pub(in crate::chat) fn bring(&self, relative: &str, from: &Path) -> Result<(), ChatError> {
        let (parent, name) = split(relative);
        self.make_folder(parent)?
            .bring(name, from)
            .map_err(|e| not_a_file(relative, e))
    }

    /// What the file at `relative` holds. A link to another file of the workspace is followed,
    /// and one that leads out of it is refused (`PermissionDenied`).
    pub(in crate::chat) fn read(&self, relative: &str) -> io::Result<Vec<u8>> {
        let root = self.folder.path_of(Path::new(""));
        let real = root.join(relative).canonicalize()?;
        let inside = real
            .strip_prefix(&root)
            .map_err(|_| io::Error::from(io::ErrorKind::PermissionDenied))?;
        let held = self.folder.hold(inside)?;
        if !held.is_file() {
            return Err(io::ErrorKind::NotFound.into());
        }
        let mut bytes = Vec::new();
        held.read()?.read_to_end(&mut bytes)?;
        at_rest::open_bytes(bytes)
    }

    /// Removes the file at `relative`; the folder it was in stays.
    pub(in crate::chat) fn remove(&self, relative: &str) -> io::Result<()> {
        let (parent, name) = split(relative);
        self.folder.hold(Path::new(parent))?.remove(name)
    }

    /// [`Self::remove`], and the folders it leaves empty.
    pub(in crate::chat) fn remove_and_tidy(&self, relative: &str) -> io::Result<()> {
        self.folder.remove_file(Path::new(relative))
    }
}

/// The folder and the name in it of `relative`, which the app made: it always has a name.
fn split(relative: &str) -> (&str, &OsStr) {
    let (parent, name) = relative.rsplit_once('/').unwrap_or(("", relative));
    (parent, OsStr::new(name))
}

fn not_a_file(relative: &str, error: io::Error) -> ChatError {
    if error.kind() == io::ErrorKind::IsADirectory {
        ChatError::Invalid(format!(
            "`{relative}` in the workspace is a folder; remove it first."
        ))
    } else {
        ChatError::internal(error)
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests;
