//! What a path in the person's folder was when it was looked at.

use std::ffi::OsStr;
use std::fs::Metadata;
use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::moments::moment;
use super::objects::{Contents, NotKept, Objects};
use super::place::Place;
use crate::support::folder::{Folder, Held};

/// What the file system says about a file without reading it. Two looks that agree on all of it
/// are of the same file with the same contents, but for a change that hides itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Marks {
    pub size: u64,
    /// When its contents changed, and when anything of it did, in nanoseconds.
    pub modified: i128,
    pub changed: i128,
    /// The number of the file on its disk. The disk itself is left out: Btrfs and others number it
    /// anew at every start.
    pub number: u64,
    /// Its permissions.
    pub mode: u32,
}

impl Marks {
    pub(super) fn of(meta: &Metadata) -> Self {
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt as _;
            let at =
                |seconds: i64, nanos: i64| i128::from(seconds) * 1_000_000_000 + i128::from(nanos);
            Self {
                size: meta.size(),
                modified: at(meta.mtime(), meta.mtime_nsec()),
                changed: at(meta.ctime(), meta.ctime_nsec()),
                number: meta.ino(),
                mode: meta.mode() & 0o7777,
            }
        }
        #[cfg(not(unix))]
        {
            let modified = meta
                .modified()
                .ok()
                .and_then(|at| at.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0, |at| at.as_nanos() as i128);
            Self {
                size: meta.len(),
                modified,
                changed: modified,
                number: 0,
                mode: u32::from(meta.permissions().readonly()),
            }
        }
    }

    pub(super) fn modified(&self) -> std::time::SystemTime {
        let (before, nanos) = (self.modified < 0, self.modified.unsigned_abs());
        let since = std::time::Duration::from_nanos(u64::try_from(nanos).unwrap_or(u64::MAX));
        match before {
            true => std::time::UNIX_EPOCH - since,
            false => std::time::UNIX_EPOCH + since,
        }
    }

    /// Whether this is the same file with the same contents, wherever it is now: a new name also
    /// changes when anything of it changed.
    pub(super) fn is_same_file(&self, other: &Self) -> bool {
        let of = |marks: &Self| (marks.size, marks.modified, marks.number);
        of(self) == of(other)
    }

    /// The same for files at two paths. Where the disk gives no number (Windows), size and time
    /// alone could be another file's.
    pub(super) fn is_same_file_elsewhere(&self, other: &Self) -> bool {
        self.number != 0 && self.is_same_file(other)
    }
}

/// What was at a path; a path with nothing there has no state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum State {
    File {
        marks: Marks,
        /// `None` where no copy was kept.
        contents: Option<Contents>,
    },
    /// Where a link leads, as it is written.
    Link {
        marks: Marks,
        to: Place,
    },
    Folder {
        marks: Marks,
    },
}

impl State {
    pub(super) fn marks(&self) -> &Marks {
        match self {
            Self::File { marks, .. } | Self::Link { marks, .. } | Self::Folder { marks } => marks,
        }
    }

    /// Tells one look at a path from a later one: it changes when a file or a link does.
    pub(super) fn seen(&self) -> String {
        match self {
            Self::Folder { .. } => "folder".into(),
            Self::File { marks, .. } | Self::Link { marks, .. } => {
                format!("{}-{}-{}", marks.size, marks.modified, marks.number)
            }
        }
    }

    /// Whether it could be made again from what was kept.
    pub(super) fn is_kept(&self) -> bool {
        !matches!(self, Self::File { contents: None, .. })
    }

    /// This state with the copy that `other` has, when both are of the same file.
    pub(super) fn with_copy_of(self, other: &Self) -> Self {
        match (self, other) {
            (
                Self::File {
                    marks,
                    contents: None,
                },
                Self::File {
                    marks: known,
                    contents,
                },
            ) if marks.is_same_file(known) => Self::File {
                marks,
                contents: contents.clone(),
            },
            (state, _) => state,
        }
    }

    /// Whether both say the same of a path: what it holds and its permissions, not when it was
    /// written or which file it is. Contents that were not kept are the same only in the same file.
    pub(super) fn is_as(&self, other: &Self) -> bool {
        match (self, other) {
            (
                Self::File {
                    marks: a,
                    contents: x,
                },
                Self::File {
                    marks: b,
                    contents: y,
                },
            ) => {
                a.mode == b.mode
                    && match (x, y) {
                        (Some(x), Some(y)) => x == y,
                        _ => a.is_same_file(b),
                    }
            }
            (Self::Link { to: a, .. }, Self::Link { to: b, .. }) => a == b,
            (Self::Folder { marks: a }, Self::Folder { marks: b }) => a.mode == b.mode,
            _ => false,
        }
    }
}

/// [`State::is_as`], where a path with nothing there is as another one with nothing.
pub(super) fn alike(a: Option<&State>, b: Option<&State>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => a.is_as(b),
        _ => false,
    }
}

/// What is at `path` now, without reading a file: `None` where nothing is. A socket, a pipe or a
/// device is an error, as is a link on the way.
pub(super) fn look(folder: &Folder, path: &Path) -> io::Result<Option<State>> {
    let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
        return Err(io::ErrorKind::InvalidInput.into());
    };
    let missing = |e: &io::Error| {
        matches!(
            e.kind(),
            io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
        )
    };
    let found = folder
        .hold(parent)
        .and_then(|parent| parent.look(name).map(|meta| (parent, meta)));
    let (parent, meta) = match found {
        Ok(found) => found,
        Err(e) if missing(&e) => return Ok(None),
        Err(e) => return Err(e),
    };
    let (kind, marks) = (meta.file_type(), Marks::of(&meta));
    Ok(Some(if kind.is_dir() {
        State::Folder { marks }
    } else if kind.is_symlink() {
        State::Link {
            marks,
            to: Place(parent.link(name)?),
        }
    } else if kind.is_file() {
        State::File {
            marks,
            contents: None,
        }
    } else {
        return Err(io::Error::other("it is not a file"));
    }))
}

/// [`look`], with a copy of a file's contents kept.
pub(super) fn keep(
    folder: &Folder,
    path: &Path,
    objects: &Objects,
) -> Result<Option<State>, NotKept> {
    let found = look(folder, path).map_err(NotKept::Unreadable)?;
    let (Some(State::File { .. }), Some(parent), Some(name)) =
        (&found, path.parent(), path.file_name())
    else {
        return Ok(found);
    };
    let parent = folder.hold(parent).map_err(NotKept::Unreadable)?;
    keep_file(&parent, name, objects).map(Some)
}

/// Keeps the file `name` of `folder`: read once more when it changed meanwhile, and not kept when
/// it changed again.
pub(super) fn keep_file(folder: &Held, name: &OsStr, objects: &Objects) -> Result<State, NotKept> {
    for _ in 0..2 {
        let file = folder.read_in(name).map_err(NotKept::Unreadable)?;
        let before = file.metadata().map_err(NotKept::Unreadable)?;
        if !before.is_file() {
            return Err(NotKept::Changing);
        }
        let marks = Marks::of(&before);
        let contents = objects.keep(&file)?;
        moment();
        let after = file.metadata().map_err(NotKept::Unreadable)?;
        if Marks::of(&after) == marks && contents.size == marks.size {
            return Ok(State::File {
                marks,
                contents: Some(contents),
            });
        }
    }
    Err(NotKept::Changing)
}

/// [`State::seen`] of a path; nothing there is nothing to tell.
pub(super) fn seen(state: Option<&State>) -> String {
    state.map(State::seen).unwrap_or_default()
}
