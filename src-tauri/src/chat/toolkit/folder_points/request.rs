//! What a running request saves before it changes a folder, and what it writes down at its end.

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::RecvTimeoutError;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use chrono::Utc;

use super::objects::NotKept;
use super::picture::{Limits, NoPicture, Picture, Taking};
use super::place::Place;
use super::record::{After, Covers, Head, Made, Record, States};
use super::state::{alike, keep, look, State};
use super::store::{make_room, Held, Keeping, Known, Store};
use super::{ignored, Settings};
use crate::support::folder::Folder;
use crate::tools::allowed_folder::AllowedFolder;
use crate::tools::session_scope::{Saving, Unsaved};

/// Why something was not saved, or not put back.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub(crate) enum NotSaved {
    #[error("The folder is too big for a restore point.")]
    FolderTooBig,
    #[error("The file is too big for a restore point.")]
    FileTooBig,
    #[error("There is not enough free space.")]
    NoRoom,
    /// From the folder. Its name may be one that a chat is kept from.
    #[error("Cortex could not read a file in the folder.")]
    Unreadable(PathBuf),
    #[error("It was stopped.")]
    Stopped,
    #[error("You chose to go on without a restore point.")]
    Skipped,
    #[error("A copy that is needed is missing or damaged, so nothing was put back.")]
    Damaged,
    #[error("The folder changed since you saw the list. Nothing was put back; look at it again.")]
    ChangedSince,
    /// Cortex's data cannot be written: locked, or an error.
    #[error("{0}")]
    Failed(String),
}

impl From<io::Error> for NotSaved {
    fn from(error: io::Error) -> Self {
        match error.kind() {
            io::ErrorKind::StorageFull => Self::NoRoom,
            _ => Self::Failed(error.to_string()),
        }
    }
}

impl From<serde_json::Error> for NotSaved {
    fn from(error: serde_json::Error) -> Self {
        Self::Failed(error.to_string())
    }
}

impl From<NoPicture> for NotSaved {
    fn from(why: NoPicture) -> Self {
        match why {
            NoPicture::TooBig => Self::FolderTooBig,
            NoPicture::NoRoom => Self::NoRoom,
            NoPicture::Stopped => Self::Stopped,
            NoPicture::Unreadable(path) => Self::Unreadable(path),
            NoPicture::Io(e) => e.into(),
        }
    }
}

impl From<NotSaved> for Unsaved {
    fn from(why: NotSaved) -> Self {
        match why {
            NotSaved::FolderTooBig => Self::FolderTooBig,
            NotSaved::FileTooBig => Self::FileTooBig,
            NotSaved::NoRoom => Self::NoRoom,
            NotSaved::Unreadable(_) => Self::Unreadable,
            NotSaved::Stopped => Self::Stopped,
            NotSaved::Skipped => Self::Skipped,
            NotSaved::Damaged | NotSaved::ChangedSince | NotSaved::Failed(_) => Self::Failed,
        }
    }
}

/// One request of a chat, in every folder it changes.
pub(crate) struct Request {
    config_dir: PathBuf,
    /// Cortex's own folders, which no picture has in it.
    own: Vec<PathBuf>,
    chat: String,
    turn: u32,
    settings: Settings,
    stopped: Box<dyn Fn() -> bool + Send + Sync>,
    folders: Mutex<HashMap<PathBuf, Running>>,
    /// The person said yes to going on without space for copies.
    goes_on: AtomicBool,
    /// The person does not want to wait for a picture.
    skipped: AtomicBool,
    /// Told `true` once a picture takes long, and `false` when that one is over.
    tell: Box<dyn Fn(bool) + Send + Sync>,
}

/// How long a picture takes before the chat says so.
const LONG: Duration = Duration::from_secs(1);

impl Running {
    /// Notes that something changes which is not in the record.
    fn not_seen(&mut self) -> io::Result<()> {
        if self.record.covers.unseen {
            return Ok(());
        }
        let covers = Covers {
            unseen: true,
            ..self.record.covers.clone()
        };
        self.record.found(States::new(), Some(covers))
    }
}

impl std::fmt::Debug for Request {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Request({} {})", self.chat, self.turn)
    }
}

/// The record of one folder, while the request runs.
struct Running {
    store: Store,
    record: Record,
    /// What may still be kept before looking again.
    room: u64,
    /// Why there is no whole picture, so that it is not tried before each command.
    refused: Option<NotSaved>,
}

impl Saving for Request {
    fn before_change(&self, folder: &AllowedFolder, file: &Path) {
        if let Err(why) = Request::before_change(self, folder, file) {
            log::warn!("a file was not saved before a tool changed it: {why}");
            self.not_seen(folder);
        }
    }

    fn after_change(&self, folder: &AllowedFolder, file: &Path) {
        Request::after_change(self, folder, file);
    }

    fn before_changes(&self, folder: &AllowedFolder, files: &[PathBuf]) {
        if Request::before_changes(self, folder, files).is_err() {
            // One that cannot be saved does not keep the others from it.
            for file in files {
                Saving::before_change(self, folder, file);
            }
        }
    }

    fn after_changes(&self, folder: &AllowedFolder, files: &[PathBuf]) {
        Request::after_changes(self, folder, files, true);
    }

    fn before_moves(&self, folder: &AllowedFolder, moves: &[(PathBuf, PathBuf)]) {
        if let Err(why) = Request::before_moves(self, folder, moves) {
            log::warn!("a move was not written down before it was made: {why}");
            self.not_seen(folder);
        }
    }

    fn after_moves(&self, folder: &AllowedFolder, moves: &[(PathBuf, PathBuf)]) {
        let ends: Vec<_> = moves.iter().flat_map(|(from, to)| [from, to]).collect();
        Request::after_changes(self, folder, &ends, false);
    }

    fn before_command(&self, folder: &AllowedFolder) {
        if let Err(why) = Request::before_command(self, folder) {
            log::warn!("no picture of the folder before a command: {why}");
        }
    }

    fn try_change(&self, folder: &AllowedFolder, file: &Path) -> Result<(), Unsaved> {
        Ok(Request::before_change(self, folder, file)?)
    }

    fn try_changes(&self, folder: &AllowedFolder, files: &[PathBuf]) -> Result<(), Unsaved> {
        Ok(Request::before_changes(self, folder, files)?)
    }

    fn try_command(&self, folder: &AllowedFolder) -> Result<(), Unsaved> {
        match self.picture_of(folder)? {
            true => Ok(()),
            false => Err(Unsaved::LeftOut),
        }
    }

    fn go_on(&self) {
        self.goes_on.store(true, Ordering::Relaxed);
    }

    fn goes_on(&self) -> bool {
        self.goes_on.load(Ordering::Relaxed)
    }
}

impl Request {
    pub(crate) fn new(
        config_dir: PathBuf,
        own: Vec<PathBuf>,
        chat: String,
        turn: u32,
        settings: Settings,
        stopped: Box<dyn Fn() -> bool + Send + Sync>,
    ) -> Self {
        Self {
            config_dir,
            own,
            chat,
            turn,
            settings,
            stopped,
            folders: Mutex::default(),
            goes_on: AtomicBool::new(false),
            skipped: AtomicBool::new(false),
            tell: Box::new(|_| ()),
        }
    }

    pub(crate) fn telling(mut self, tell: Box<dyn Fn(bool) + Send + Sync>) -> Self {
        self.tell = tell;
        self
    }

    /// The request goes on without a picture, also when one is being taken now.
    pub(crate) fn skip(&self) {
        self.skipped.store(true, Ordering::Relaxed);
    }

    /// Runs `work`, and says so while it takes long.
    fn told<T>(&self, work: impl FnOnce() -> T) -> T {
        std::thread::scope(|scope| {
            let (over, wait) = std::sync::mpsc::channel::<()>();
            scope.spawn(move || {
                if wait.recv_timeout(LONG) == Err(RecvTimeoutError::Timeout) {
                    (self.tell)(true);
                    let _ = wait.recv();
                    (self.tell)(false);
                }
            });
            // Also when it panics, so that the thread above ends.
            let _over = over;
            work()
        })
    }

    /// Runs `work` with the folder's record, which nobody else changes meanwhile.
    fn with<T>(
        &self,
        folder: &AllowedFolder,
        work: impl FnOnce(&mut Running, &Folder) -> Result<T, NotSaved>,
    ) -> Result<T, NotSaved> {
        let mut folders = self.folders.lock().unwrap_or_else(PoisonError::into_inner);
        let open = Folder::allowed(folder).map_err(|why| NotSaved::Failed(why.to_string()))?;
        if let Some(running) = folders.get_mut(&folder.path) {
            let _held = self.hold(&running.store)?;
            return work(running, &open);
        }
        let store = Store::open(&self.config_dir, folder)?;
        let held = self.hold(&store)?;
        let record = store.begin(Head {
            at: Utc::now(),
            chat: self.chat.clone(),
            made: Made::Request { turn: self.turn },
        })?;
        let running = folders.entry(folder.path.clone()).or_insert(Running {
            store,
            record,
            room: 0,
            refused: None,
        });
        let done = work(running, &open);
        drop(held);
        done
    }

    fn hold(&self, store: &Store) -> Result<Held, NotSaved> {
        store.hold(&self.stopped)?.ok_or(NotSaved::Stopped)
    }

    fn room(&self, running: &mut Running, needed: u64) -> Result<(), NotSaved> {
        if running.room < needed {
            let keeping = &self.settings.keeping;
            running.room = make_room(
                &self.config_dir,
                &running.store,
                keeping,
                needed,
                running.record.n,
            )?;
        }
        running.room = running.room.checked_sub(needed).ok_or(NotSaved::NoRoom)?;
        Ok(())
    }

    /// Saves the files before a tool writes or removes them. Called again for the same file, it
    /// does nothing: what the request found is what counts.
    pub(crate) fn before_changes<P: AsRef<Path>>(
        &self,
        folder: &AllowedFolder,
        files: &[P],
    ) -> Result<(), NotSaved> {
        self.with(folder, |running, open| {
            let mut found = States::new();
            for file in files {
                self.find(running, open, file.as_ref(), &mut found)?;
            }
            write_found(running, found)
        })
    }

    pub(crate) fn before_change(
        &self,
        folder: &AllowedFolder,
        relative: &Path,
    ) -> Result<(), NotSaved> {
        self.before_changes(folder, &[relative])
    }

    /// Writes down what is at both ends of each move, without a copy: the file itself has the
    /// contents. One that changes later in the request is copied then.
    pub(crate) fn before_moves(
        &self,
        folder: &AllowedFolder,
        moves: &[(PathBuf, PathBuf)],
    ) -> Result<(), NotSaved> {
        self.with(folder, |running, open| {
            let mut found = States::new();
            for path in moves.iter().flat_map(|(from, to)| [from, to]) {
                new_above(running, open, path, &mut found)?;
                let place = Place::from(path.as_path());
                if !running.record.changes.contains_key(&place) && !found.contains_key(&place) {
                    let now = seen_at(open, path)?;
                    // It would not be known again under its new name.
                    if now.as_ref().is_some_and(|now| now.marks().number == 0) {
                        self.find(running, open, path, &mut found)?;
                    } else {
                        found.insert(place, now);
                    }
                }
            }
            write_found(running, found)
        })
    }

    /// Adds to `found` what is at `relative`, with a copy, where the record does not have it yet.
    fn find(
        &self,
        running: &mut Running,
        open: &Folder,
        relative: &Path,
        found: &mut States,
    ) -> Result<(), NotSaved> {
        new_above(running, open, relative, found)?;
        let mut place = Place::from(relative);
        if found.contains_key(&place) {
            return Ok(());
        }
        let now = seen_at(open, relative)?;
        if running.record.changes.contains_key(&place) {
            // A move left the file here, or found it here, with no copy.
            let Some(origin) = without_copy(&running.record, now.as_ref()) else {
                return match is_saved(&running.record, relative, now.as_ref()) {
                    true => Ok(()),
                    false => Err(changed_meanwhile()),
                };
            };
            place = origin;
        }
        if let Some(state @ State::File { .. }) = &now {
            let size = state.marks().size;
            if size > self.settings.limits.file {
                return Err(NotSaved::FileTooBig);
            }
            self.room(running, size)?;
        }
        let kept = keep(open, relative, &running.store.objects).map_err(|why| match why {
            NotKept::NotWritten(e) => e.into(),
            NotKept::Changing | NotKept::Unreadable(_) => {
                NotSaved::Unreadable(relative.to_path_buf())
            }
        })?;
        found.insert(place, kept);
        Ok(())
    }

    fn not_seen(&self, folder: &AllowedFolder) {
        if let Err(why) = self.with(folder, |running, _| Ok(running.not_seen()?)) {
            log::warn!("nor was that written down: {why}");
        }
    }

    /// Writes down what a tool left at each path, with a copy unless it only moved files. Not
    /// doing so costs only that going back shows a file as one that may be the person's.
    pub(crate) fn after_changes<P: AsRef<Path>>(
        &self,
        folder: &AllowedFolder,
        files: &[P],
        copy: bool,
    ) {
        let done = self.with(folder, |running, open| {
            // A new file asked for no room before. Without a copy it could not be deleted later as one
            // that is saved.
            for file in files.iter().filter(|_| copy) {
                let state = look(open, file.as_ref())?;
                let size = state.map_or(0, |state| state.marks().size);
                if size <= self.settings.limits.file && size > running.room {
                    let _ = self.room(running, size);
                }
            }
            let changes = &running.record.changes;
            let mut left = States::new();
            // What the request wrote and then moves is still known under the new name.
            let written: Vec<_> = (changes.values())
                .filter_map(|change| match &change.left {
                    After::Is(Some(state @ State::File { .. })) if state.is_kept() => Some(state),
                    _ => None,
                })
                .collect();
            for path in files.iter().flat_map(|file| file.as_ref().ancestors()) {
                let place = Place::from(path);
                if !changes.contains_key(&place) || left.contains_key(&place) {
                    continue;
                }
                let now = look(open, path)?;
                let size = now.as_ref().map_or(0, |state| state.marks().size);
                let small = size <= self.settings.limits.file && size <= running.room;
                let kept = match copy && small {
                    true => keep(open, path, &running.store.objects).unwrap_or(now),
                    false => now.map(|now| {
                        let is_it = |s: &&&State| s.marks().is_same_file_elsewhere(now.marks());
                        match written.iter().find(is_it) {
                            Some(state) => now.with_copy_of(state),
                            None => now,
                        }
                    }),
                };
                left.insert(place, kept);
            }
            running.store.flush()?;
            Ok(running.record.left(left)?)
        });
        if let Err(why) = done {
            log::warn!("what a tool left was not written down: {why}");
        }
    }

    pub(crate) fn after_change(&self, folder: &AllowedFolder, relative: &Path) {
        self.after_changes(folder, &[relative], true);
    }

    /// Takes a picture of all of `folder` before the request's first command there that may
    /// change it.
    pub(crate) fn before_command(&self, folder: &AllowedFolder) -> Result<(), NotSaved> {
        let taken = self.picture_of(folder);
        if taken.as_ref().is_err_and(|why| *why != NotSaved::Stopped) {
            self.not_seen(folder);
        }
        taken.map(|_| ())
    }

    /// Takes the picture, once in a request. Whether it leaves nothing out.
    fn picture_of(&self, folder: &AllowedFolder) -> Result<bool, NotSaved> {
        self.with(folder, |running, open| {
            if running.record.covers.whole {
                return Ok(running.record.covers.left_out.is_empty());
            }
            let taken = match &running.refused {
                Some(why) => Err(why.clone()),
                None => match self.told(|| self.whole(running, open)) {
                    Err(NotSaved::Stopped) if !(self.stopped)() => Err(NotSaved::Skipped),
                    taken => taken,
                },
            };
            if let Err(why) = &taken {
                if running.refused.is_none() && *why != NotSaved::Stopped {
                    running.refused = Some(why.clone());
                }
                // What it kept until then is no use.
                running.store.remove_unused()?;
            }
            taken.map(|()| running.record.covers.left_out.is_empty())
        })
    }

    fn whole(&self, running: &mut Running, open: &Folder) -> Result<(), NotSaved> {
        let known = running.store.known();
        let own = self.own_in(open);
        let (picture, left_out) = match self.picture(running, open, &own, &known) {
            Err(NotSaved::FolderTooBig) => {
                let ignored = ignored::folders(open.path());
                if ignored.is_empty() {
                    return Err(NotSaved::FolderTooBig);
                }
                let without = [own.as_slice(), ignored.as_slice()].concat();
                (self.picture(running, open, &without, &known)?, ignored)
            }
            other => (other?, Vec::new()),
        };
        // A record never names a copy that is not on the disk yet, and the folder does not change
        // before the record is there too.
        running.store.flush()?;
        let mut found = States::new();
        for (place, state) in &picture.states {
            if !running.record.changes.contains_key(place) {
                found.insert(place.clone(), Some(state.clone()));
            } else if let Some(origin) = without_copy(&running.record, Some(state)) {
                found.insert(origin, Some(state.clone()));
            } else if !is_saved(&running.record, &place.0, Some(state)) {
                return Err(changed_meanwhile());
            }
        }
        let covers = Covers {
            whole: true,
            unseen: running.record.covers.unseen,
            left_out: left_out.into_iter().map(Place).collect(),
            not_files: picture.not_files,
        };
        running.record.found(found, Some(covers))?;
        running.store.know(&picture.states)?;
        running.store.flush()?;
        Ok(())
    }

    fn picture(
        &self,
        running: &mut Running,
        open: &Folder,
        left_out: &[PathBuf],
        known: &Known,
    ) -> Result<Picture, NotSaved> {
        let stopped = || self.skipped.load(Ordering::Relaxed) || (self.stopped)();
        let taking = Taking {
            folder: open,
            left_out,
            limits: self.settings.limits,
            known,
            stopped: &stopped,
        };
        let look = taking.look(Some(&running.store.objects))?;
        self.room(running, look.needed())?;
        Ok(taking.keep(look, &running.store.objects)?)
    }

    /// Cortex's own folders inside this one.
    fn own_in(&self, open: &Folder) -> Vec<PathBuf> {
        self.own
            .iter()
            .filter_map(|own| own.canonicalize().ok())
            .filter_map(|own| Some(own.strip_prefix(open.path()).ok()?.to_path_buf()))
            .collect()
    }

    /// Writes down what the request left, once its reply is there. What a command it left running
    /// changes after that cannot be told from what the person does, so it is not in the record. A
    /// folder that is not there now stays as one whose end is not known.
    pub(crate) fn end(&self) {
        let mut folders = self.folders.lock().unwrap_or_else(PoisonError::into_inner);
        for (_, running) in folders.drain() {
            if let Err(why) = self.end_in(running) {
                log::warn!("what a request left was not written down: {why}");
            }
        }
    }

    fn end_in(&self, mut running: Running) -> Result<(), NotSaved> {
        // A stopped reply ends too.
        let Some(_held) = running.store.hold(&|| false)? else {
            return Err(NotSaved::Stopped);
        };
        let folder = &running.store.folder;
        let open = Folder::allowed(folder).map_err(|why| NotSaved::Failed(why.to_string()))?;
        let (new, left) = match running.record.covers.whole {
            true => self.left(&mut running, &open)?,
            false => Default::default(),
        };
        let now = Utc::now();
        running.record.end(new, left, now)?;
        let nothing = running.record.changes.is_empty() && !running.record.covers.unseen;
        if nothing {
            // It changed nothing, so there is nothing to go back to.
            running.record.remove()?;
        }
        running.store.prune(&self.settings.keeping, now)?;
        Ok(())
    }

    /// The new paths, and what is at each of them and at every path that the request found.
    fn left(&self, running: &mut Running, open: &Folder) -> Result<(States, States), NotSaved> {
        let mut left_out = self.own_in(open);
        left_out.extend(running.record.covers.left_out.iter().map(|p| p.0.clone()));
        let known = running.store.known();
        let picture = match self.picture(running, open, &left_out, &known) {
            Ok(picture) => {
                running.store.flush()?;
                running.store.know(&picture.states)?;
                picture
            }
            // What it made may be more than is kept: then what is there is only named.
            Err(_) => Taking {
                folder: open,
                left_out: &left_out,
                limits: Limits::NONE,
                known: &known,
                stopped: &|| false,
            }
            .look(Some(&running.store.objects))?
            .marks(),
        };
        let mut left = States::new();
        let mut new = States::new();
        for (place, state) in picture.states {
            let found = match running.record.changes.get(&place) {
                Some(change) => change.found.as_ref(),
                None => {
                    new.insert(place.clone(), None);
                    None
                }
            };
            // The same is said with the state that has its copy.
            let state = match found {
                Some(found) if alike(Some(found), Some(&state)) => found.clone(),
                _ => state,
            };
            left.insert(place, Some(state));
        }
        for place in running.record.changes.keys() {
            // A tool may have changed a file where the picture does not look.
            if !left_out.iter().any(|out| place.0.starts_with(out)) {
                left.entry(place.clone()).or_insert(None);
            }
        }
        Ok((new, left))
    }
}

/// What is at `path`, without a copy.
fn seen_at(open: &Folder, path: &Path) -> Result<Option<State>, NotSaved> {
    look(open, path).map_err(|_| NotSaved::Unreadable(path.to_path_buf()))
}

/// Adds the folders that `path` brings with it: they are new too.
fn new_above(
    running: &Running,
    open: &Folder,
    path: &Path,
    found: &mut States,
) -> Result<(), NotSaved> {
    let mut above = path.parent();
    while let Some(path) = above.filter(|path| !path.as_os_str().is_empty()) {
        let place = Place::from(path);
        if found.contains_key(&place) || seen_at(open, path)?.is_some() {
            break;
        }
        if !running.record.changes.contains_key(&place) {
            found.insert(place, None);
        }
        above = path.parent();
    }
    Ok(())
}

/// Where the request found the file `now`, when it kept no copy of it because it only moved it.
fn without_copy(record: &Record, now: Option<&State>) -> Option<Place> {
    let Some(State::File { marks, .. }) = now else {
        return None;
    };
    let is_it = |found: &Option<State>| matches!(found, Some(State::File { marks: then, contents: None }) if then.is_same_file_elsewhere(marks));
    let mut changes = record.changes.iter();
    let (place, _) = changes.find(|(_, change)| is_it(&change.found))?;
    Some(place.clone())
}

/// Whether what is `now` at `path`, which the record has, can go without losing anything: a copy of
/// it is there, or it is what the request's own commands made after a picture of everything. A file
/// that something else changed or put there since is not saved, and neither is what it replaced.
fn is_saved(record: &Record, path: &Path, now: Option<&State>) -> bool {
    let Some(now @ (State::File { .. } | State::Link { .. })) = now else {
        return true;
    };
    let covers = &record.covers;
    if covers.whole && !covers.left_out.iter().any(|out| path.starts_with(&out.0)) {
        return true;
    }
    record.changes.iter().any(|(place, change)| {
        let left = match &change.left {
            After::Is(left) => left.as_ref(),
            After::Unknown => None,
        };
        let mut kept = (change.found.iter().chain(left)).filter(|state| state.is_kept());
        kept.any(|state| match place.0 == path {
            true => state.marks().is_same_file(now.marks()),
            false => state.marks().is_same_file_elsewhere(now.marks()),
        })
    })
}

fn changed_meanwhile() -> NotSaved {
    NotSaved::Failed("Something else changed a file since this request did.".into())
}

fn write_found(running: &mut Running, found: States) -> Result<(), NotSaved> {
    if !found.is_empty() {
        running.store.flush()?;
        running.record.found(found, None)?;
        running.store.flush()?;
    }
    Ok(())
}

/// The limits and what is kept, as far as the person did not choose otherwise.
impl Default for Settings {
    fn default() -> Self {
        const GB: u64 = 1_000_000_000;
        Self {
            limits: Limits {
                files: 20_000,
                bytes: 2 * GB,
                file: 256_000_000,
            },
            keeping: Keeping {
                per_chat: 20,
                days: 30,
                bytes: 5 * GB,
                free: 2 * GB,
            },
        }
    }
}
