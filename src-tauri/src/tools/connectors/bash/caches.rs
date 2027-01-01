//! The package caches and build output of isolated commands (design D5 of `trusted-packages`).
//! Each project has its own, and a command is given no other.
//!
//! ```text
//! <app cache>/task-shell/projects/<key>/folder       which project it is of; its time is the last use
//! <app cache>/task-shell/projects/<key>/container/   `/cache` of its commands in a container
//! <app cache>/task-shell/projects/<key>/bubblewrap/  and under bubblewrap, with this computer's programs
//! ```
//!
//! A command sees only the last folder, so it can change neither the key nor what is beside it.

use std::fs::{self, File};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use cortex_machines::task_shell::{self, PrefixRunner, Runner};
use sha2::{Digest as _, Sha256};

use super::isolation::{not_started, shell_dir, Isolation};
use crate::chat::packages::{Shop, Way, Words};
#[cfg(unix)]
use crate::support::folder::Entry;
use crate::support::folder::Folder;
use crate::tools::allowed_folder::Mark;
use crate::tools::error::ToolError;

/// A project's caches that no command used for this long go when the app starts.
const UNUSED: Duration = Duration::from_secs(90 * 24 * 60 * 60);
/// The start of the name of caches that are being removed.
const GOING: &str = "going-";
/// In each project's caches; written when a command starts. Commands end with the app.
const FOLDER: &str = "folder";

/// The volume that all tasks shared before. Podman has one for every profile of the app, so no
/// test may name the real one.
const SHARED_VOLUME: &str = match cfg!(test) {
    true => "cortex-test-no-such-volume",
    false => "cortex-task-cache",
};

/// The caches for a command in `folder`, made where they are missing.
pub(super) fn of(
    cache_dir: &Path,
    folder: &Folder,
    isolation: Isolation,
) -> Result<PathBuf, ToolError> {
    let projects = projects(cache_dir);
    make_shell_dir(cache_dir).map_err(not_started)?;
    fs::create_dir_all(&projects).map_err(not_started)?;
    let all = shell_dir(cache_dir).canonicalize().map_err(not_started)?;
    if all.starts_with(folder.path()) || folder.path().starts_with(&all) {
        return Err(ToolError::AccessDenied(format!(
            "Cortex keeps the package caches of every project in {}, so commands cannot run \
             isolated in a folder with it or in it. To run a command here, set `{}` to true; the \
             user is asked first.",
            all.display(),
            super::ON_COMPUTER
        )));
    }
    let (key, project) = key(folder).map_err(not_started)?;
    let make = || {
        // Not while caches are being removed. Afterwards they are too recent for that. Where the
        // system has no locks, none are removed.
        let alone = File::open(&projects)?;
        let _ = alone.lock_shared();
        let path = projects.join(key).join(isolation.as_str());
        fs::create_dir_all(&path)?;
        let mut used = File::create(path.with_file_name(FOLDER))?;
        used.write_all(project.as_os_str().as_encoded_bytes())?;
        Ok(path)
    };
    make().map_err(not_started)
}

fn projects(cache_dir: &Path) -> PathBuf {
    shell_dir(cache_dir).join("projects")
}

/// Says that the caches all tasks shared are gone. A profile that is new shared nothing, so it has
/// this from the start and leaves the volume, which may be of another one.
fn make_shell_dir(cache_dir: &Path) -> io::Result<PathBuf> {
    let shell = shell_dir(cache_dir);
    let done = shell.join("shared-cache-removed");
    let is_new = || fs::read_dir(&shell).map_or(true, |mut all| all.next().is_none());
    if is_new() {
        // Both at once: without the mark, a new profile is taken for one from before.
        fs::create_dir_all(cache_dir)?;
        let new = tempfile::tempdir_in(cache_dir)?;
        fs::write(new.path().join("shared-cache-removed"), "")?;
        fs::rename(new.path(), &shell).or_else(|e| (!is_new()).then_some(()).ok_or(e))?;
    }
    Ok(done)
}

/// The key of the project that `folder` is of, and that project's folder: the main checkout for a
/// linked worktree, else the folder itself. A later folder of the same name has another key.
fn key(folder: &Folder) -> io::Result<(String, PathBuf)> {
    let main = crate::chat::code::main_checkout(folder.path());
    let main = main.map(|path| Folder::open(&path)).transpose()?;
    let project = main.as_ref().unwrap_or(folder);
    let held = project.hold(Path::new(""))?;
    // The folder that is held, and not the link to it.
    let mark = serde_json::to_vec(&Mark::of(&held.at().join(".")))?;
    let path = project.path();
    let mut hash = Sha256::new();
    hash.update(path.as_os_str().as_encoded_bytes());
    hash.update([0]);
    hash.update(mark);
    let hash = hash.finalize();
    let key = hash.iter().take(16).map(|b| format!("{b:02x}")).collect();
    Ok((key, path.to_path_buf()))
}

/// A command's way to the package store, which knows the command's project from `folder`.
pub(super) fn way(shop: &Shop, folder: &Folder) -> Result<(Option<Way>, Words), ToolError> {
    let (project, _) = key(folder).map_err(not_started)?;
    Ok(shop.way(folder.path(), project))
}

/// At the start of the app: removes the caches that all tasks shared before, and those of projects
/// that nobody works on any more. What fails is tried again at the next start. Blocks.
pub(crate) fn tidy_caches(cache_dir: &Path) {
    let podman = || {
        let prefix = crate::chat::workbench::podman_prefix()?;
        Some(Box::new(PrefixRunner(prefix)) as Box<dyn Runner>)
    };
    if let Err(e) = remove_shared(cache_dir, SHARED_VOLUME, podman, another_cortex()) {
        log::warn!("removing the caches that tasks shared: {e}");
    }
    if let Err(e) = remove_unused(cache_dir, SystemTime::now(), another_cortex()) {
        log::warn!("removing the caches of projects that are not used: {e}");
    }
}

fn remove_unused(cache_dir: &Path, now: SystemTime, another_cortex: bool) -> io::Result<()> {
    let projects = projects(cache_dir);
    let alone = match File::open(&projects) {
        // Its commands can have run for all that time.
        _ if another_cortex => return Ok(()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        other => other?,
    };
    alone.lock()?;
    let mut going = Vec::new();
    for entry in fs::read_dir(&projects)?.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with(GOING) {
            going.push(entry.path());
            continue;
        }
        let used = fs::metadata(entry.path().join(FOLDER)).and_then(|meta| meta.modified());
        if used.is_ok_and(|used| now.duration_since(used).is_ok_and(|since| since > UNUSED)) {
            let aside = projects.join(format!("{GOING}{name}"));
            fs::rename(entry.path(), &aside)?;
            going.push(aside);
        }
    }
    // A command can start by now: none is given what has another name.
    drop(alone);
    going.iter().try_for_each(|path| remove_all(path))
}

/// Deletes what archived or lost code tasks built, in the caches of their own repository. Blocks.
pub(crate) fn remove_built(cache_dir: &Path, config_dir: &Path) {
    let Ok(projects) = projects(cache_dir).canonicalize() else {
        return;
    };
    for project in fs::read_dir(projects).into_iter().flatten().flatten() {
        // Its path, as no key can be made of a repository that is gone.
        let main = fs::read_to_string(project.path().join(FOLDER)).unwrap_or_default();
        let (kept, gone) = crate::chat::code::task_folders(config_dir, Path::new(&main));
        for isolation in [Isolation::Container, Isolation::Bubblewrap] {
            // Commands write in the caches, so no link there is followed.
            let tasks = Path::new(isolation.as_str()).join("tasks");
            let removed = Folder::open(&project.path())
                .and_then(|project| project.hold(&tasks))
                .and_then(|tasks| task_shell::remove_built(tasks.at(), &gone, &kept));
            match removed {
                Err(e) if e.kind() != io::ErrorKind::NotFound => {
                    log::warn!("deleting what archived tasks built: {e}");
                }
                _ => {}
            }
        }
    }
}

/// Removes the folder and the `volume` that all tasks shared, once.
fn remove_shared(
    cache_dir: &Path,
    volume: &str,
    podman: impl FnOnce() -> Option<Box<dyn Runner>>,
    another_cortex: bool,
) -> io::Result<()> {
    let (shell, done) = (shell_dir(cache_dir), make_shell_dir(cache_dir)?);
    // Another one may be from before, which still gives them to its commands.
    if done.exists() || another_cortex {
        return Ok(());
    }
    // Empty, it would be taken for a new one at the next start, when the volume is still to go.
    fs::create_dir_all(projects(cache_dir))?;
    let (folder, aside) = (shell.join("cache"), shell.join("old-cache"));
    if folder.symlink_metadata().is_ok() && aside.symlink_metadata().is_err() {
        fs::rename(&folder, &aside)?;
    }
    if aside.symlink_metadata().is_ok() {
        // By its new name, which a command that has it mounted shows too.
        if is_mounted("/task-shell/old-cache") {
            return Ok(());
        }
        remove_all(&aside)?;
    }
    if folder.symlink_metadata().is_ok() {
        return Ok(());
    }
    let Some(podman) = podman() else {
        return Ok(());
    };
    let ask = |what| podman.podman(&["volume", what, volume], Duration::from_secs(60));
    let there = ask("exists").map_err(io::Error::other)?;
    // Podman refuses while a container has it, and is not told to do it all the same.
    let gone = match there.ok {
        true => ask("rm").map_err(io::Error::other)?.ok,
        false => there.stderr.trim().is_empty(),
    };
    match gone {
        true => fs::write(done, ""),
        false => Ok(()),
    }
}

/// What `file` says in the folder of each process that can be read.
fn of_processes(file: &'static str) -> impl Iterator<Item = (String, String)> {
    let processes = fs::read_dir("/proc").into_iter().flatten().flatten();
    processes.filter_map(move |process| {
        let number = process.file_name().into_string().ok()?;
        number.parse::<u32>().ok()?;
        Some((number, fs::read_to_string(process.path().join(file)).ok()?))
    })
}

fn another_cortex() -> bool {
    let me = std::process::id().to_string();
    of_processes("comm").any(|(number, name)| number != me && name.trim() == "cortex-desktop")
}

/// Whether a process has the folder whose path ends in `end` mounted.
fn is_mounted(end: &str) -> bool {
    let has = |line: &str| {
        line.split(' ')
            .nth(3)
            .is_some_and(|from| from.ends_with(end))
    };
    of_processes("mountinfo").any(|(_, mounts)| mounts.lines().any(has))
}

/// Removes a folder of the caches with all that is in it.
fn remove_all(path: &Path) -> io::Result<()> {
    #[cfg(unix)]
    if fs::remove_dir_all(path).is_err() {
        // Go makes its folders read-only.
        use std::os::unix::fs::PermissionsExt as _;
        let real = path.canonicalize()?;
        let folder = Folder::open(&real)?;
        let opened = |entry: &Entry| {
            if entry.kind.is_dir() {
                let mode = fs::Permissions::from_mode(0o700);
                let held = folder.hold(&entry.relative);
                let _ = held.and_then(|held| held.allow(mode));
            }
            true
        };
        folder.walk(Path::new(""), opened).for_each(drop);
    }
    match fs::remove_dir_all(path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

#[cfg(all(test, target_os = "linux"))]
#[path = "cache_tests.rs"]
mod tests;
