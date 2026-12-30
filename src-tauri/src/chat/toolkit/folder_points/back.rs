//! Going back: the files of the person's folder become what a request found.
//!
//! Nothing is lost on the way. What is there now is kept first, as a record of its own, so that
//! going back can itself be undone. The new files are written next to their places, and only when
//! all of them are there does the first one take its place. Before each step the file that is
//! there is compared with the one that was kept; where the disk can swap two files in one step,
//! the comparison is of the file that came out, so a change made at that very moment is seen and
//! put back. A disk that cannot swap keeps the moment between the comparison and the replacement.
//!
//! The names of the files that are there only meanwhile are written down before the first is made,
//! so that [`tidy`] can remove them after a crash.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::ffi::OsStr;
use std::io;
use std::path::{Path, PathBuf};

use chrono::Utc;
use serde::{Deserialize, Serialize};

use super::moments::moment;
use super::objects::{publish, Existing, NotKept};
use super::place::Place;
use super::plan::Line;
use super::record::{After, Change, Head, Made, Record, States};
use super::request::NotSaved;
use super::state::{alike, keep, look, seen, Marks, State};
use super::store::Store;
use crate::chat::at_rest;
use crate::support::folder::{Folder, Held};

/// Kept in the record of a going back while it works.
const MEANWHILE: &str = "meanwhile.json";

/// A file in the person's folder that is there only while they go back.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Meanwhile {
    at: Place,
    /// The path it is for.
    of: Place,
}

/// What going back did.
#[derive(Debug, Default)]
pub(super) struct Done {
    pub paths: usize,
    /// What stayed as it was, and why.
    pub not_done: Vec<(Place, NotDone)>,
}

#[derive(Debug, thiserror::Error)]
pub(super) enum NotDone {
    #[error("it changed while going back")]
    Changed,
    #[error("something else has that name")]
    Taken,
    #[error("its copy was not kept")]
    Lost,
    #[error("what is there now has no copy")]
    NotKept,
    #[error(transparent)]
    Io(#[from] io::Error),
}

/// Puts back the paths of `lines`, all of which the person picked or confirmed. The caller holds
/// the records.
pub(super) fn go_back(
    store: &Store,
    open: &Folder,
    lines: &[Line],
    chat: &str,
    before: u32,
) -> Result<Done, NotSaved> {
    let lines = &alone(lines);
    let mut work = Work::begin(store, open, lines, chat, before)?;
    if let Err(why) = work.write_new(lines) {
        // Nothing has changed yet, and nothing stays.
        work.remove_meanwhile();
        work.record.remove()?;
        return Err(why);
    }
    let mut done = work.put_back(lines);
    work.finish(lines, &mut done)?;
    Ok(done)
}

/// The lines without a move whose other end is not among them: the file stays where it is, and a
/// copy takes its old place.
fn alone(lines: &[Line]) -> Vec<Line> {
    let picked: HashSet<&Place> = lines.iter().map(|line| &line.place).collect();
    let among = |end: &Option<Place>| end.clone().filter(|end| picked.contains(end));
    let line = |line: &Line| Line {
        from: among(&line.from),
        goes_to: among(&line.goes_to),
        ..line.clone()
    };
    lines.iter().map(line).collect()
}

struct Work<'a> {
    store: &'a Store,
    open: &'a Folder,
    record: Record,
    /// What is at each path now, as far as this work knows.
    now: BTreeMap<Place, Option<State>>,
    /// Starts the names of the files that are there meanwhile.
    id: String,
    /// The new file for each path that gets one.
    new: HashMap<Place, Meanwhile>,
    /// Where what a path had goes, before it is removed.
    old: HashMap<Place, Meanwhile>,
    /// Whether the disk of a folder can swap two files, by the disk.
    swaps: HashMap<u64, bool>,
}

fn unreadable(path: &Path) -> NotSaved {
    NotSaved::Unreadable(path.to_path_buf())
}

fn split(path: &Path) -> io::Result<(&Path, &OsStr)> {
    path.parent()
        .zip(path.file_name())
        .ok_or_else(|| io::ErrorKind::InvalidInput.into())
}

impl<'a> Work<'a> {
    /// Keeps what is there now.
    fn begin(
        store: &'a Store,
        open: &'a Folder,
        lines: &[Line],
        chat: &str,
        before: u32,
    ) -> Result<Self, NotSaved> {
        let mut found = States::new();
        for line in lines {
            // A file that only gets its old name back needs no copy.
            let now = match line.goes_to.is_some() {
                true => look(open, &line.place.0).map_err(|_| unreadable(&line.place.0))?,
                false => keep(open, &line.place.0, &store.objects).map_err(|why| match why {
                    NotKept::NotWritten(e) => e.into(),
                    NotKept::Changing | NotKept::Unreadable(_) => unreadable(&line.place.0),
                })?,
            };
            // Saved by the person at this very moment: they have not said that it may go.
            if seen(now.as_ref()) != seen(line.now.as_ref()) {
                return Err(NotSaved::ChangedSince);
            }
            found.insert(line.place.clone(), now);
        }
        for line in lines.iter().filter(|line| line.target.is_some()) {
            for above in line.place.0.ancestors().skip(1) {
                let missing = || matches!(look(open, above), Ok(None));
                if !above.as_os_str().is_empty() && missing() {
                    found.entry(Place::from(above)).or_insert(None);
                }
            }
        }
        store.flush()?;
        let mut record = store.begin(Head {
            at: Utc::now(),
            chat: chat.into(),
            made: Made::Back { before },
        })?;
        record.found(found.clone(), None)?;
        store.flush()?;
        Ok(Self {
            store,
            open,
            record,
            now: found,
            id: format!(".cortex-{:016x}", rand::random::<u64>()),
            new: HashMap::new(),
            old: HashMap::new(),
            swaps: HashMap::new(),
        })
    }

    /// The deepest folder on the way to `path` that is there now.
    fn nearest(&self, path: &Path) -> Result<PathBuf, NotSaved> {
        for above in path.ancestors().skip(1) {
            let folder = above.as_os_str().is_empty()
                || matches!(look(self.open, above), Ok(Some(State::Folder { .. })));
            if folder {
                return Ok(above.to_path_buf());
            }
        }
        Err(unreadable(path))
    }

    /// Writes the new files next to their places, after writing down their names.
    fn write_new(&mut self, lines: &[Line]) -> Result<(), NotSaved> {
        let mut names = 0..;
        let mut name = |folder: &Path, of: &Place| Meanwhile {
            at: Place(folder.join(format!("{}-{}.tmp", self.id, names.next().unwrap_or(0)))),
            of: of.clone(),
        };
        let mut disks: Vec<(u64, PathBuf, [Meanwhile; 2])> = Vec::new();
        for line in lines {
            let folder = self.nearest(&line.place.0)?;
            if line.needs_new_file() {
                self.new
                    .insert(line.place.clone(), name(&folder, &line.place));
            }
            if matches!(line.now, Some(State::File { .. } | State::Link { .. })) {
                self.old
                    .insert(line.place.clone(), name(&folder, &line.place));
            }
            let disk = disk(self.open, &folder)?;
            if !disks.iter().any(|(known, ..)| *known == disk) {
                let pair = [name(&folder, &line.place), name(&folder, &line.place)];
                disks.push((disk, folder, pair));
            }
        }
        let tried = disks.iter().flat_map(|(_, _, pair)| pair);
        let all: Vec<_> = self
            .new
            .values()
            .chain(self.old.values())
            .chain(tried)
            .collect();
        publish(
            &self.record.dir().join(MEANWHILE),
            &serde_json::to_vec(&all)?,
            Existing::Replaced,
        )?;
        for (disk, folder, pair) in &disks {
            let [one, two] = pair
                .each_ref()
                .map(|m| m.at.0.file_name().unwrap_or_default());
            let can = self.open.hold(folder)?.can_swap([one, two]);
            self.swaps.insert(*disk, can);
        }
        let mut left = States::new();
        for line in lines {
            let will_be = match (self.new.get(&line.place), &line.target) {
                (Some(new), Some(target)) => Some(self.write_one(&new.at.0, target)?),
                (_, target) => target.clone(),
            };
            left.insert(line.place.clone(), will_be);
        }
        flush(self.open);
        // From here on a crash leaves each path as it was found or as it was to be left.
        self.record.left(left)?;
        self.store.flush()?;
        Ok(())
    }

    fn write_one(&self, at: &Path, target: &State) -> Result<State, NotSaved> {
        moment();
        let (folder, name) = split(at)?;
        let folder = self.open.hold(folder)?;
        match target {
            State::File {
                marks,
                contents: Some(contents),
            } => {
                let mut file = folder.make_file(name)?;
                self.store.objects.write(contents, &mut file)?;
                moment();
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt as _;
                    let mode = marks.mode & 0o777;
                    file.set_permissions(std::fs::Permissions::from_mode(mode))?;
                }
                file.set_modified(marks.modified())?;
                Ok(State::File {
                    marks: Marks::of(&file.metadata()?),
                    contents: Some(contents.clone()),
                })
            }
            #[cfg(unix)]
            State::Link { to, .. } => {
                folder.make_link(name, &to.0)?;
                Ok(State::Link {
                    marks: Marks::of(&folder.look(name)?),
                    to: to.clone(),
                })
            }
            _ => Err(NotSaved::Failed(NotDone::Lost.to_string())),
        }
    }

    fn put_back(&mut self, lines: &[Line]) -> Done {
        let mut done = Done::default();
        let mut failed = |place: &Place, why: NotDone| {
            log::warn!("a path was not put back: {why}");
            // The first reason is the one that the others follow from.
            if !done.not_done.iter().any(|(known, _)| known == place) {
                done.not_done.push((place.clone(), why));
            }
        };
        // First the files that only have another name, while both names are as they were.
        for line in lines.iter().filter(|line| line.from.is_some()) {
            moment();
            if let Err(why) = self.move_back(line) {
                failed(&line.place, why);
            }
        }
        // Then what is in the way, from the inside out.
        for line in lines.iter().rev() {
            moment();
            let now = self.now.get(&line.place).cloned().flatten();
            let result = match (&line.target, &now) {
                (
                    None | Some(State::Folder { .. }),
                    Some(now @ (State::File { .. } | State::Link { .. })),
                ) => self.remove(&line.place, now),
                (
                    None | Some(State::File { .. } | State::Link { .. }),
                    Some(State::Folder { .. }),
                ) => self.remove_folder(&line.place),
                _ => Ok(()),
            };
            if let Err(why) = result {
                failed(&line.place, why);
            }
        }
        // Then what was there, from the outside in.
        for line in lines {
            moment();
            let now = self.now.get(&line.place).cloned().flatten();
            let result = match &line.target {
                None => Ok(()),
                Some(target) if now.as_ref().is_some_and(|now| target.is_as(now)) => Ok(()),
                Some(State::Folder { marks }) => self.folder(&line.place, marks, now.is_some()),
                Some(target) => match (&now, self.new.get(&line.place).cloned()) {
                    (Some(now), None) if target.marks().is_same_file(now.marks()) => {
                        self.permit(&line.place, target.marks())
                    }
                    (_, Some(new)) => self.replace(&line.place, &new, now.as_ref()),
                    (_, None) if line.from.is_some() => Ok(()),
                    (_, None) => Err(NotDone::Lost),
                },
            };
            if let Err(why) = result {
                failed(&line.place, why);
            }
        }
        done
    }

    /// Gives the file that belongs at `line` its name back.
    fn move_back(&mut self, line: &Line) -> Result<(), NotDone> {
        let Some(target) = &line.target else {
            return Ok(());
        };
        // An earlier swap may have moved it.
        let is_it = |state: &Option<State>| {
            state
                .as_ref()
                .is_some_and(|now| now.marks().is_same_file(target.marks()))
        };
        let from = self.now.iter().find(|(_, now)| is_it(now));
        let Some((from, moved)) = from.map(|(p, now)| (p.clone(), now.clone())) else {
            return Err(NotDone::Changed);
        };
        let (from_folder, from_name) = split(&from.0)?;
        let (to_folder, to_name) = split(&line.place.0)?;
        let from_folder = self.open.hold(from_folder)?;
        let to_folder = self.open.make_folders(to_folder)?;
        let there = self.now.get(&line.place).cloned().flatten();
        let arrived = |held: &Held, name: &OsStr, state: &Option<State>| {
            let marks = held.look(name).ok().map(|meta| Marks::of(&meta));
            let expected = state.as_ref().map(State::marks);
            marks.zip(expected).is_some_and(|(a, b)| a.is_same_file(b))
        };
        match &there {
            None => {
                from_folder
                    .give(from_name, &to_folder, to_name)
                    .map_err(taken)?;
                if !arrived(&to_folder, to_name, &moved) {
                    from_folder_back(&to_folder, to_name, &from_folder, from_name);
                    return Err(NotDone::Changed);
                }
            }
            Some(State::Folder { .. }) => return Err(NotDone::Taken),
            Some(_) => {
                // Without swapping there is no way to do this that a crash could not cut in two
                // while one of the files has a name nobody knows.
                from_folder.swap(from_name, &to_folder, to_name)?;
                let both = arrived(&to_folder, to_name, &moved)
                    && arrived(&from_folder, from_name, &there);
                if !both {
                    let _ = from_folder.swap(from_name, &to_folder, to_name);
                    return Err(NotDone::Changed);
                }
            }
        }
        self.now.insert(from, there);
        self.now.insert(line.place.clone(), moved);
        Ok(())
    }

    /// Removes the file at `place`, which is as `now`: under another name first, so that the one
    /// removed is the one that was looked at.
    fn remove(&mut self, place: &Place, now: &State) -> Result<(), NotDone> {
        let Some(aside) = self.old.get(place).filter(|_| now.is_kept()) else {
            return Err(NotDone::NotKept);
        };
        let ((folder, name), (aside_folder, aside_name)) = (split(&place.0)?, split(&aside.at.0)?);
        let (folder, aside_folder) = (self.open.hold(folder)?, self.open.hold(aside_folder)?);
        folder.give(name, &aside_folder, aside_name)?;
        moment();
        if !Marks::of(&aside_folder.look(aside_name)?).is_same_file(now.marks()) {
            from_folder_back(&aside_folder, aside_name, &folder, name);
            return Err(NotDone::Changed);
        }
        aside_folder.remove(aside_name)?;
        self.now.insert(place.clone(), None);
        Ok(())
    }

    /// A folder that has something else in it by now stays, which is no failure.
    fn remove_folder(&mut self, place: &Place) -> Result<(), NotDone> {
        let (folder, name) = split(&place.0)?;
        match self.open.hold(folder)?.remove_empty(name) {
            Ok(()) => {
                self.now.insert(place.clone(), None);
                Ok(())
            }
            Err(e) if e.kind() == io::ErrorKind::DirectoryNotEmpty => Ok(()),
            Err(e) => Err(e.into()),
        }
    }

    fn folder(&mut self, place: &Place, marks: &Marks, is_there: bool) -> Result<(), NotDone> {
        if !is_there {
            let (folder, name) = split(&place.0)?;
            match self.open.make_folders(folder)?.make(name) {
                Err(e) if e.kind() != io::ErrorKind::AlreadyExists => return Err(e.into()),
                _ => {}
            }
        }
        self.permit(place, marks)
    }

    fn permit(&self, place: &Place, marks: &Marks) -> Result<(), NotDone> {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let mode = std::fs::Permissions::from_mode(marks.mode & 0o777);
            self.open.hold(&place.0)?.allow(mode)?;
        }
        let _ = (place, marks);
        Ok(())
    }

    /// Puts the `new` file at `place`, where there is `now`.
    fn replace(
        &mut self,
        place: &Place,
        new: &Meanwhile,
        now: Option<&State>,
    ) -> Result<(), NotDone> {
        let ((folder, name), (new_folder, new_name)) = (split(&place.0)?, split(&new.at.0)?);
        let (folder, new_folder) = (self.open.make_folders(folder)?, self.open.hold(new_folder)?);
        let is_now = |held: &Held, name: &OsStr| -> Result<bool, NotDone> {
            let marks = Marks::of(&held.look(name)?);
            Ok(now.is_some_and(|now| marks.is_same_file(now.marks())))
        };
        match now {
            None => new_folder.give(new_name, &folder, name).map_err(taken)?,
            Some(State::Folder { .. }) => return Err(NotDone::Taken),
            Some(now) if !now.is_kept() => return Err(NotDone::NotKept),
            Some(_) if self.swaps_in(&folder)? => {
                new_folder.swap(new_name, &folder, name)?;
                moment();
                if !is_now(&new_folder, new_name)? {
                    new_folder.swap(new_name, &folder, name)?;
                    return Err(NotDone::Changed);
                }
                new_folder.remove(new_name)?;
            }
            Some(_) => {
                if !is_now(&folder, name)? {
                    return Err(NotDone::Changed);
                }
                new_folder.give_over(new_name, &folder, name)?;
            }
        }
        self.now.insert(place.clone(), look(self.open, &place.0)?);
        Ok(())
    }

    fn swaps_in(&self, folder: &Held) -> io::Result<bool> {
        let disk = disk_of(&folder.metadata()?);
        Ok(self.swaps.get(&disk).copied().unwrap_or(false))
    }

    fn remove_meanwhile(&self) {
        for meanwhile in self.new.values().chain(self.old.values()) {
            if let Ok((folder, name)) = split(&meanwhile.at.0) {
                let _ = self
                    .open
                    .hold(folder)
                    .and_then(|folder| folder.remove(name));
            }
        }
    }

    /// Writes down what is there now, and removes the files that were there only meanwhile.
    fn finish(mut self, lines: &[Line], done: &mut Done) -> Result<(), NotSaved> {
        flush(self.open);
        let mut left = States::new();
        for (place, change) in &self.record.changes {
            let mut now = look(self.open, &place.0).map_err(|_| unreadable(&place.0))?;
            let to_be = match &change.left {
                After::Is(state) => state.as_ref(),
                After::Unknown => None,
            };
            // The copy of the same file is known, under the marks that it has now.
            let known = to_be.into_iter().chain(change.found.as_ref());
            for known in known {
                now = now.map(|now| now.with_copy_of(known));
            }
            left.insert(place.clone(), now);
        }
        let is_done = |line: &&Line| {
            let now = left.get(&line.place).and_then(Option::as_ref);
            alike(now, line.target.as_ref())
        };
        done.paths = lines.iter().filter(is_done).count();
        self.remove_meanwhile();
        moment();
        let dir = self.record.dir().to_path_buf();
        self.record.end(States::new(), left, Utc::now())?;
        std::fs::remove_file(dir.join(MEANWHILE))?;
        Ok(())
    }
}

impl Line {
    /// Whether the contents, or the link, are written anew here.
    fn needs_new_file(&self) -> bool {
        let here = |target: &State| {
            let same = |now: &State| target.marks().is_same_file(now.marks());
            self.now.as_ref().is_some_and(same)
        };
        match &self.target {
            Some(target @ State::File { contents, .. }) => {
                contents.is_some() && self.from.is_none() && !here(target)
            }
            Some(State::Link { .. }) => true,
            _ => false,
        }
    }
}

fn taken(e: io::Error) -> NotDone {
    match e.kind() {
        io::ErrorKind::AlreadyExists => NotDone::Taken,
        _ => NotDone::Io(e),
    }
}

/// Gives a file its name back after it turned out to be another one.
fn from_folder_back(at: &Held, name: &OsStr, back: &Held, old_name: &OsStr) {
    if let Err(e) = at.give(name, back, old_name) {
        log::warn!("a file that changed while going back is still aside: {e}");
    }
}

fn disk_of(meta: &std::fs::Metadata) -> u64 {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt as _;
        meta.dev()
    }
    #[cfg(not(unix))]
    {
        let _ = meta;
        0
    }
}

fn disk(open: &Folder, folder: &Path) -> io::Result<u64> {
    Ok(disk_of(&open.hold(folder)?.metadata()?))
}

/// Waits until the folder's disk has what was written, all at once.
fn flush(open: &Folder) {
    #[cfg(target_os = "linux")]
    {
        let root = open
            .hold(Path::new(""))
            .and_then(|root| std::fs::File::open(root.at()));
        if let Err(e) = root.and_then(|root| Ok(rustix::fs::syncfs(root)?)) {
            log::warn!("the files put back were not flushed: {e}");
        }
    }
    let _ = open;
}

/// Removes what a going back that was cut short left next to the person's files. The caller holds
/// the records. A folder that is not there keeps them for when it is.
pub(super) fn tidy(store: &Store) -> Result<(), NotSaved> {
    let mut open = None;
    for record in store.records()? {
        let file = record.dir().join(MEANWHILE);
        let meanwhile: Vec<Meanwhile> = match at_rest::read(&file) {
            Ok(names) => serde_json::from_slice(&names)?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e.into()),
        };
        let open = match &open {
            Some(open) => open,
            None => {
                let folder = Folder::allowed(&store.folder);
                open.insert(folder.map_err(|why| NotSaved::Failed(why.to_string()))?)
            }
        };
        for one in &meanwhile {
            tidy_one(open, &record, one)?;
        }
        std::fs::remove_file(&file)?;
    }
    Ok(())
}

fn tidy_one(open: &Folder, record: &Record, meanwhile: &Meanwhile) -> Result<(), NotSaved> {
    let Some(aside) = look(open, &meanwhile.at.0)? else {
        return Ok(());
    };
    let ((folder, name), (aside_folder, aside_name)) =
        (split(&meanwhile.of.0)?, split(&meanwhile.at.0)?);
    let aside_folder = open.hold(aside_folder)?;
    let Some(Change {
        found,
        left: After::Is(new),
    }) = record.changes.get(&meanwhile.of)
    else {
        // No file had been put in its place yet, so this is one of ours, whole or not.
        aside_folder.remove(aside_name)?;
        return Ok(());
    };
    let is = |state: &Option<State>, other: &State| {
        let same = |state: &State| state.marks().is_same_file(other.marks());
        state.as_ref().is_some_and(same)
    };
    if is(new, &aside) || (is(found, &aside) && found.as_ref().is_some_and(State::is_kept)) {
        aside_folder.remove(aside_name)?;
        return Ok(());
    }
    // A file that changed at the moment it was put aside. It gets its place back.
    let here = look(open, &meanwhile.of.0)?;
    let folder = open.make_folders(folder)?;
    match here {
        None => aside_folder.give(aside_name, &folder, name)?,
        Some(here) if is(new, &here) && new.as_ref().is_some_and(State::is_kept) => {
            aside_folder.swap(aside_name, &folder, name)?;
            aside_folder.remove(aside_name)?;
        }
        Some(_) => log::warn!("a file that changed while going back stays beside its place"),
    }
    Ok(())
}
