//! A look at a whole folder: what is at every path, with a copy of what is not kept yet.

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use super::objects::{NotKept, Objects};
use super::place::Place;
use super::state::{keep_file, Marks, State};
use crate::support::folder::Folder;

/// Files are read and kept by this many threads.
const WORKERS: usize = 4;

/// How big a folder may be for a picture of all of it.
#[derive(Debug, Clone, Copy)]
pub(super) struct Limits {
    pub files: usize,
    pub bytes: u64,
    pub file: u64,
}

impl Limits {
    pub const NONE: Self = Self {
        files: usize::MAX,
        bytes: u64::MAX,
        file: u64::MAX,
    };
}

/// What was at every path of a folder.
#[derive(Debug, Default)]
pub(super) struct Picture {
    pub states: BTreeMap<Place, State>,
    /// Sockets, pipes and devices, which no copy can stand for.
    pub not_files: Vec<Place>,
}

/// Why there is no picture.
#[derive(Debug)]
pub(super) enum NoPicture {
    TooBig,
    /// There is no room for the copies.
    NoRoom,
    Stopped,
    /// A file or folder that could not be read.
    Unreadable(PathBuf),
    /// The copies could not be written.
    Io(io::Error),
}

/// How a picture is taken.
pub(super) struct Taking<'a> {
    pub folder: &'a Folder,
    /// Left out, with all that is in them: from the folder.
    pub left_out: &'a [PathBuf],
    pub limits: Limits,
    /// The last known states: a file with the same marks is not read again.
    pub known: &'a BTreeMap<Place, State>,
    pub stopped: &'a (dyn Fn() -> bool + Sync),
}

/// Every path of a folder, before any file is read.
pub(super) struct Look {
    picture: Picture,
    /// Files whose contents are not kept yet, and their size.
    new: Vec<(PathBuf, Marks)>,
}

impl Look {
    /// What the new copies may take.
    pub(super) fn needed(&self) -> u64 {
        self.new.iter().map(|(_, marks)| marks.size).sum()
    }

    /// The picture without a copy of what is new.
    pub(super) fn marks(self) -> Picture {
        let mut picture = self.picture;
        picture
            .states
            .extend(self.new.into_iter().map(|(path, marks)| {
                let state = State::File {
                    marks,
                    contents: None,
                };
                (Place(path), state)
            }));
        picture
    }
}

impl Taking<'_> {
    /// The picture, with a copy of what is new.
    pub(super) fn keep(&self, look: Look, objects: &Objects) -> Result<Picture, NoPicture> {
        let Look { mut picture, new } = look;
        let next = AtomicUsize::new(0);
        let failed = Mutex::new(None);
        let kept = Mutex::new(Vec::with_capacity(new.len()));
        std::thread::scope(|scope| {
            for _ in 0..WORKERS.min(new.len()) {
                scope.spawn(|| {
                    while let Some((path, _)) = new.get(next.fetch_add(1, Ordering::Relaxed)) {
                        let result = match (self.stopped)() {
                            true => Err(NoPicture::Stopped),
                            false => self.keep_file(path, objects),
                        };
                        match result {
                            Ok(state) => lock(&kept).push((Place::from(path.as_path()), state)),
                            Err(why) => {
                                lock(&failed).get_or_insert(why);
                                next.store(new.len(), Ordering::Relaxed);
                            }
                        }
                    }
                });
            }
        });
        if let Some(why) = lock(&failed).take() {
            return Err(why);
        }
        picture.states.extend(lock(&kept).drain(..));
        Ok(picture)
    }

    fn keep_file(&self, path: &Path, objects: &Objects) -> Result<State, NoPicture> {
        let unreadable = || NoPicture::Unreadable(path.to_path_buf());
        let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
            return Err(unreadable());
        };
        let folder = self.folder.hold(parent).map_err(|_| unreadable())?;
        keep_file(&folder, name, objects).map_err(|why| match why {
            NotKept::Changing | NotKept::Unreadable(_) => unreadable(),
            NotKept::NotWritten(e) if e.kind() == io::ErrorKind::StorageFull => NoPicture::NoRoom,
            NotKept::NotWritten(e) => NoPicture::Io(e),
        })
    }

    fn is_empty(&self, path: &Path) -> bool {
        let listed = self.folder.hold(path).and_then(|held| held.list());
        listed.is_ok_and(|mut entries| entries.next().is_none())
    }

    /// Lists every path with its marks, up to the limits. Without `objects` nothing counts as kept.
    pub(super) fn look(&self, objects: Option<&Objects>) -> Result<Look, NoPicture> {
        let mut found = Look {
            picture: Picture::default(),
            new: Vec::new(),
        };
        let (mut files, mut bytes) = (0usize, 0u64);
        let mut folders = vec![PathBuf::new()];
        while let Some(relative) = folders.pop() {
            if (self.stopped)() {
                return Err(NoPicture::Stopped);
            }
            let unreadable = |_| NoPicture::Unreadable(relative.clone());
            let folder = self.folder.hold(&relative).map_err(unreadable)?;
            for entry in folder.list().map_err(unreadable)? {
                let entry = entry.map_err(unreadable)?;
                let path = relative.join(entry.file_name());
                if self.left_out.contains(&path) {
                    continue;
                }
                let meta = match entry.metadata() {
                    Ok(meta) => meta,
                    // Removed since it was listed.
                    Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
                    Err(_) => return Err(NoPicture::Unreadable(path)),
                };
                let (kind, marks) = (meta.file_type(), Marks::of(&meta));
                let place = Place::from(path.as_path());
                if kind.is_dir() {
                    // Isolated commands find one there while they run (`KeptGit`), and to Git an
                    // empty one is nothing.
                    if path == Path::new(".git") && self.is_empty(&path) {
                        continue;
                    }
                    found.picture.states.insert(place, State::Folder { marks });
                    folders.push(path);
                } else if kind.is_symlink() {
                    let to = folder.link(&entry.file_name());
                    let to = Place(to.map_err(|_| NoPicture::Unreadable(path))?);
                    found
                        .picture
                        .states
                        .insert(place, State::Link { marks, to });
                } else if kind.is_file() {
                    files += 1;
                    bytes += marks.size;
                    let limits = &self.limits;
                    if files > limits.files || bytes > limits.bytes || marks.size > limits.file {
                        return Err(NoPicture::TooBig);
                    }
                    match self.known.get(&place) {
                        Some(
                            state @ State::File {
                                contents: Some(copy),
                                ..
                            },
                        ) if *state.marks() == marks && objects.is_some_and(|o| o.has(copy)) => {
                            found.picture.states.insert(place, state.clone());
                        }
                        _ => found.new.push((path, marks)),
                    }
                } else {
                    found.picture.not_files.push(place);
                }
            }
        }
        Ok(found)
    }
}

/// What a thread that failed left is still whole: each push is one step.
fn lock<T>(value: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    value
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}
