//! Restore points of a folder that is not a code task's worktree: what each request changed in
//! it, so that the person can go back (change `code-folder-restore-point`).
//!
//! The copies are in Cortex's data folder and never in the person's. [`objects`] keeps contents,
//! each once and in pieces; [`state`] says what a path was; [`picture`] looks at a whole folder;
//! [`record`] is what one request found and left; [`store`] holds the records of one folder, and
//! [`request`] writes them while a chat works. [`plan`] compares them with the folder, and
//! [`back`] puts back what the person picked.

use std::collections::HashMap;
use std::path::Path;

use store::Store;

use crate::support::folder::Folder;
use crate::tools::allowed_folder::AllowedFolder;

mod back;
mod ignored;
mod moments;
#[cfg(test)]
mod moments_tests;
mod objects;
mod picture;
mod place;
mod plan;
mod record;
mod request;
mod shown;
mod state;
mod store;

pub(crate) use place::Place;
pub(crate) use request::{NotSaved, Request};
pub(crate) use shown::{FolderPick, FolderPlan, FolderPoint, FolderPointsTotal, WentBack};
pub(crate) use store::ROOT;

/// How big a folder may be for a whole picture, and how long and how much is kept.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Settings {
    limits: picture::Limits,
    keeping: store::Keeping,
}

/// Whether all that is in `folder` can be saved before a command: it is within the limits, and all
/// of it can be read. Keeps nothing.
pub(crate) fn fits(folder: &AllowedFolder) -> bool {
    let Ok(open) = Folder::allowed(folder) else {
        return false;
    };
    let taking = picture::Taking {
        folder: &open,
        left_out: &[],
        limits: Settings::default().limits,
        known: &Default::default(),
        stopped: &|| false,
    };
    taking.look(None).is_ok()
}

/// Whether a Git repository is inside `folder`, other than the folder's own `.git`, which its
/// commands cannot change. One that cannot be looked at counts as one.
pub(crate) fn holds_repository(folder: &Path) -> bool {
    let mut left = vec![folder.to_path_buf()];
    while let Some(dir) = left.pop() {
        let entries = match std::fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(_) => return true,
        };
        if is_repository(&dir).unwrap_or(true) {
            return true;
        }
        for entry in entries {
            let Ok(entry) = entry else { return true };
            let name = entry.file_name();
            if dir == folder && name == ".git" {
                continue;
            }
            if name.eq_ignore_ascii_case(".git") {
                return true;
            }
            match entry.file_type() {
                Ok(kind) if kind.is_dir() => left.push(entry.path()),
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return true,
                _ => {}
            }
        }
    }
    false
}

/// Whether `dir` is itself a repository. A bare one has no `.git`, and its hooks run all the same.
/// The folder of a linked worktree names the rest of its repository in `commondir`.
fn is_repository(dir: &Path) -> std::io::Result<bool> {
    let has = |name: &str| match dir.join(name).symlink_metadata() {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        looked => looked.map(|_| true),
    };
    Ok(has("HEAD")? && (has("commondir")? || (has("objects")? && has("refs")?)))
}

/// What going back in `folder` to before the record `before` of `chat` would do.
pub(crate) fn plan_for(
    config_dir: &Path,
    folder: &AllowedFolder,
    chat: &str,
    before: u32,
) -> Result<FolderPlan, NotSaved> {
    let store = Store::open(config_dir, folder)?;
    let Some(_held) = store.hold(&|| false)? else {
        return Err(NotSaved::Stopped);
    };
    back::tidy(&store)?;
    let open = Folder::allowed(folder).map_err(|why| NotSaved::Failed(why.to_string()))?;
    Ok(plan::plan(&store, &open, chat, before)?.into())
}

/// Goes back in `folder` to before the record `before` of `chat`, at the paths `picked`. Where a
/// file only got another name, both its names go together. What changed since the person saw the
/// plan stops it before anything is done.
pub(crate) fn go_back(
    config_dir: &Path,
    folder: &AllowedFolder,
    chat: &str,
    before: u32,
    picked: &[FolderPick],
    settings: &Settings,
) -> Result<WentBack, NotSaved> {
    let store = Store::open(config_dir, folder)?;
    let Some(_held) = store.hold(&|| false)? else {
        return Err(NotSaved::Stopped);
    };
    back::tidy(&store)?;
    let open = Folder::allowed(folder).map_err(|why| NotSaved::Failed(why.to_string()))?;
    let plan = plan::plan(&store, &open, chat, before)?;
    if plan.damaged {
        return Err(NotSaved::Damaged);
    }
    let picked: HashMap<_, _> = picked.iter().map(|pick| (&pick.path, &pick.seen)).collect();
    let is_picked = |place: &Option<Place>| place.as_ref().is_some_and(|p| picked.contains_key(p));
    let mut lines = Vec::new();
    for line in plan.lines.into_iter().filter(|line| !line.lost) {
        let as_seen = match picked.get(&line.place) {
            Some(seen) => **seen == state::seen(line.now.as_ref()),
            None if is_picked(&line.from) || is_picked(&line.goes_to) => line.doubt.is_none(),
            None => continue,
        };
        if !as_seen {
            return Err(NotSaved::ChangedSince);
        }
        lines.push(line);
    }
    let size = |state: &Option<state::State>| state.as_ref().map_or(0, |s| s.marks().size);
    let to_keep = lines.iter().map(|line| size(&line.now)).sum();
    let to_write = lines.iter().map(|line| size(&line.target)).sum();
    let keeping = &settings.keeping;
    if store::make_room(config_dir, &store, keeping, to_keep, before)? < to_keep
        || !store::fits(open.path(), to_write, keeping)
    {
        return Err(NotSaved::NoRoom);
    }
    Ok(back::go_back(&store, &open, &lines, chat, before)?.into())
}

/// The points of `chat` in `folder`, the newest first.
pub(crate) fn list(
    config_dir: &Path,
    folder: &AllowedFolder,
    chat: &str,
) -> Result<Vec<FolderPoint>, NotSaved> {
    let Some(store) = kept_for(config_dir, folder)? else {
        return Ok(Vec::new());
    };
    let Some(_held) = store.hold(&|| false)? else {
        return Err(NotSaved::Stopped);
    };
    let records = store.records()?.into_iter().rev();
    let own = records.filter(|record| record.head.chat == chat);
    Ok(own.map(|record| FolderPoint::from(&record)).collect())
}

/// Deletes the point `n` of `chat` in `folder`. The folder stays as it is.
pub(crate) fn delete(
    config_dir: &Path,
    folder: &AllowedFolder,
    chat: &str,
    n: u32,
) -> Result<(), NotSaved> {
    let Some(store) = kept_for(config_dir, folder)? else {
        return Ok(());
    };
    let Some(_held) = store.hold(&|| false)? else {
        return Err(NotSaved::Stopped);
    };
    back::tidy(&store)?;
    store.remove(|record| record.n == n && record.head.chat == chat)?;
    Ok(store.remove_empty()?)
}

/// The records of `folder`, when there are any: looking makes none.
fn kept_for(config_dir: &Path, folder: &AllowedFolder) -> Result<Option<Store>, NotSaved> {
    let mut stores = Store::all(config_dir)?.into_iter();
    Ok(stores.find(|store| store.folder.path == folder.path))
}

/// How many points every chat has in every folder, and what they take on the disk.
pub(crate) fn total(config_dir: &Path) -> Result<FolderPointsTotal, NotSaved> {
    let mut points = 0;
    for store in Store::all(config_dir)? {
        if let Some(_held) = store.hold(&|| false)? {
            points += store.records()?.len();
        }
    }
    let bytes = if points == 0 {
        0
    } else {
        store::size(config_dir)
    };
    Ok(FolderPointsTotal { points, bytes })
}

/// Deletes the points of every folder, but for those of the chats that are `busy`.
pub(crate) fn delete_all(config_dir: &Path, busy: &dyn Fn(&str) -> bool) {
    each(config_dir, false, |store| {
        // What a folder that is not there still has of it cannot be tidied, and the points go.
        let tidied = back::tidy(store);
        store.remove(|record| !busy(&record.head.chat))?;
        tidied
    });
}

/// Removes what is kept for `chat`, which is deleted.
pub(crate) fn remove_chat(config_dir: &Path, chat: &str) {
    each(config_dir, false, |store| {
        // What a folder that is not there still has of it cannot be tidied, and the chat goes.
        let tidied = back::tidy(store);
        store.remove(|record| record.head.chat == chat)?;
        tidied
    });
}

/// At start: finishes what was cut short, and removes what is too old and the chats' that are
/// `gone`. A folder that is not there, such as one on another disk, keeps everything for when it is.
pub(crate) fn sweep(config_dir: &Path, gone: &dyn Fn(&str) -> bool) {
    each(config_dir, true, |store| {
        back::tidy(store)?;
        store.remove(|record| gone(&record.head.chat))?;
        store.prune(&Settings::default().keeping, chrono::Utc::now())?;
        Ok(())
    });
    if let Err(e) = crate::chat::at_rest::convert_apart(config_dir, &|| false) {
        log::warn!("the copies in restore points are converted later: {e}");
    }
}

/// How long the cleaning at start waits for a folder: a program that is being started can hold
/// what this one had open for a moment.
const A_MOMENT: std::time::Duration = std::time::Duration::from_secs(1);

/// Runs `work` for every folder with records, one after the other; `free` leaves out those that
/// someone still works with after [`A_MOMENT`].
fn each(config_dir: &Path, free: bool, work: impl Fn(&Store) -> Result<(), NotSaved>) {
    let stores = Store::all(config_dir).unwrap_or_else(|e| {
        log::warn!("the restore points cannot be read: {e}");
        Vec::new()
    });
    for store in stores {
        let since = std::time::Instant::now();
        let busy = || free && since.elapsed() > A_MOMENT;
        let done = store.hold(&busy).map_err(NotSaved::from);
        let done = done.and_then(|held| match held {
            Some(_held) => {
                work(&store)?;
                Ok(store.remove_empty()?)
            }
            None => Ok(()),
        });
        if let Err(why) = done {
            log::warn!("a folder's restore points were not cleaned up: {why}");
        }
    }
}

#[cfg(all(test, target_os = "linux"))]
mod measure_tests;
#[cfg(all(test, target_os = "linux"))]
mod tests;
