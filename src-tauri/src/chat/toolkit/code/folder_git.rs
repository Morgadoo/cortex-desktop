//! The app's own Git, where it reads or writes the files of a folder that commands can change: a
//! code task's worktree, a chat's Code folder.
//!
//! Git opens those files by name, again and again, while a command may be changing the same
//! folder. So here Git runs under bubblewrap and sees the repository's files, the system's
//! programs and nothing else of this computer: whatever a name leads to, it is one of those. The
//! Git folder is there too, for Git alone: under a name made for the run, in a folder that cannot
//! be listed. No network, and nothing of the app's environment.
//!
//! What opens none of those files (refs, objects, pushing) is the plain Git of
//! [`cortex_machines::task_shell`], with the person's keys and credentials. So is a commit, which
//! takes only what was staged ([`committing`]). Where bubblewrap does not work, all of it is.
//! Which programs Git starts is the same in both: those of the person and this computer.
//!
//! What decides between the two is this computer and the person's own Git settings, never the
//! repository's: one that needs more than its files gets an error that says so, and the person
//! can name it once in [`UNCONFINED`].

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::Command;

use cortex_machines::task_shell;

use super::worktrees::run;
use crate::chat::error::ChatError;

/// The setting of the person's own Git (never one of the repository) that names, by the path of
/// their main checkout, the repositories whose Git may use the whole computer.
#[cfg(target_os = "linux")]
const UNCONFINED: &str = "cortex.unconfined";

type Env<'a> = [(&'a str, &'a OsStr)];
type Text<'a> = &'a dyn Fn(&str) -> String;

/// One run of Git in `dir`.
struct Run<'a> {
    dir: &'a Path,
    args: &'a [&'a str],
    /// The commit that gives the files their attributes.
    base: &'a str,
    /// What it gets besides its own environment.
    env: &'a Env<'a>,
    /// The language of what is said to the person.
    ui_text: Text<'a>,
}

/// Git with `args` in `dir`, ready to run, with `env` besides its own environment.
pub(in crate::chat) fn git_in(
    dir: &Path,
    args: &[&str],
    env: &Env<'_>,
) -> Result<Command, ChatError> {
    let run = Run {
        dir,
        args,
        base: task_shell::attributes_base(args),
        env,
        ui_text: &str::to_string,
    };
    run.ready()
}

/// [`git_in`], with the attributes the files have in the commit `base`, and its errors as `ui_text`
/// has them.
pub(in crate::chat) fn git_at(
    dir: &Path,
    args: &[&str],
    base: &str,
    env: &Env<'_>,
    ui_text: Text<'_>,
) -> Result<Command, ChatError> {
    let run = Run {
        dir,
        args,
        base,
        env,
        ui_text,
    };
    run.ready()
}

/// Git with `args` once for each of `files`, given last, in one run; its answer of 1 (there is a
/// difference) is not an error, and a file that is gone by then is left out. `None` where Git
/// does not run in the folder's view, so there is nothing to save by it.
pub(super) fn git_for_each(
    dir: &Path,
    args: &[&str],
    files: &[&str],
) -> Result<Option<Command>, ChatError> {
    #[cfg(target_os = "linux")]
    if let Some(bwrap) = isolation() {
        let run = Run {
            dir,
            args,
            base: task_shell::attributes_base(args),
            env: &[],
            ui_text: &str::to_string,
        };
        return inside::Repository::of(&run)?.git(bwrap, &run, Some(files));
    }
    let _ = (dir, args, files);
    Ok(None)
}

/// Git with `args`, a commit of what is staged in `dir`. It would only compare the folder's files
/// with that, so it is given `nowhere`, an empty folder, in their place and opens none: this is
/// the person's own Git, with the keys they sign with.
pub(super) fn committing(
    dir: &Path,
    args: &[&str],
    base: &str,
    nowhere: &Path,
) -> Result<Command, ChatError> {
    let at = without_files(dir, nowhere)?;
    Ok(task_shell::worktree_git_knowing(dir, args, base, None, &at))
}

/// For a program that works with the repository of `dir`: its Git folder, and `nowhere`, an empty
/// folder, in place of its files.
pub(super) fn without_files(
    dir: &Path,
    nowhere: &Path,
) -> Result<[(&'static str, OsString); 2], ChatError> {
    let own = run(dir, &["rev-parse", "--absolute-git-dir"], &[])?;
    let own = own.trim_end_matches('\n').into();
    Ok([("GIT_DIR", own), ("GIT_WORK_TREE", nowhere.into())])
}

/// The files of `dir` that Git neither tracks nor ignores. A folder that is a repository of its
/// own is one entry that ends in `/`, as Git lists it.
pub(super) fn untracked(dir: &Path) -> Result<Vec<String>, ChatError> {
    let args = ["ls-files", "-z", "--others", "--exclude-standard"];
    let listed = run(dir, &args, &[])?;
    let mut seen = std::collections::HashMap::new();
    let mut names: Vec<String> = Vec::new();
    for name in listed.split_terminator('\0') {
        // Inside, Git cannot follow the `.git` file of such a folder to know it for one.
        let own = name
            .match_indices('/')
            .map(|(at, _)| &name[..at])
            .find(|folder| {
                *seen
                    .entry(*folder)
                    .or_insert_with(|| is_other_repository(dir, folder))
            });
        let name = own.map_or_else(|| name.to_string(), |folder| format!("{folder}/"));
        if names.last() != Some(&name) {
            names.push(name);
        }
    }
    Ok(names)
}

fn is_other_repository(dir: &Path, folder: &str) -> bool {
    std::fs::symlink_metadata(dir.join(folder).join(".git")).is_ok_and(|m| m.is_file())
        && super::git(
            dir,
            &["ls-files", "-z", "--", &format!(":(literal){folder}")],
        )
        .is_some_and(|tracked| tracked.is_empty())
}

/// A folder to try files in, away from the one they are for.
pub(super) struct Elsewhere {
    path: PathBuf,
    /// Not one that only the run sees.
    _made: Option<tempfile::TempDir>,
}

impl Elsewhere {
    pub(super) fn path(&self) -> &Path {
        &self.path
    }
}

/// Where Git in `dir` can write files first, if a filter might not do its part for them: it is
/// left out, or needs what it does not see.
pub(super) fn elsewhere(dir: &Path) -> Result<Option<Elsewhere>, ChatError> {
    #[cfg(target_os = "linux")]
    if isolation().is_some() {
        let git = Run {
            dir,
            args: &["checkout-index"],
            base: "HEAD",
            env: &[],
            ui_text: &str::to_string,
        };
        let repo = inside::Repository::of(&git)?;
        if !repo.unconfined() {
            return Ok(repo.filters().then(|| Elsewhere {
                path: "/tmp/new".into(),
                _made: None,
            }));
        }
    }
    if !task_shell::leaves_out_filters(dir) {
        return Ok(None);
    }
    let made = tempfile::tempdir().map_err(ChatError::internal)?;
    Ok(Some(Elsewhere {
        path: made.path().into(),
        _made: Some(made),
    }))
}

/// What the person is told here about a repository, `{0}` for a name.
pub(super) fn notes(ui_text: Text<'_>) -> Vec<String> {
    #[cfg(target_os = "linux")]
    return inside::Notes::new(ui_text).all().into();
    #[cfg(not(target_os = "linux"))]
    {
        let _ = ui_text;
        Vec::new()
    }
}

/// What to do when Git with `args` failed in `dir` and, as it `said`, for a filter that ran and
/// may need more than it sees here, or for a file that is still to be fetched. Where Git was not
/// even started, what was said tells it.
pub(super) fn way_out(dir: &Path, args: &[&str], said: &str, ui_text: Text<'_>) -> Option<String> {
    #[cfg(target_os = "linux")]
    if let Some((_, found)) = said.split_once("unknown repository extension") {
        // Git stops at it by itself, before the app can look.
        let name = format!("extensions.{}", found.split('\t').nth(1)?.lines().next()?);
        return Some(inside::Notes::new(ui_text).setting.replace("{0}", &name));
    }
    #[cfg(target_os = "linux")]
    if let Some(told) = inside::Notes::new(ui_text).told(said) {
        return Some(told.into());
    }
    #[cfg(target_os = "linux")]
    if (said.contains("external filter ") || said.contains("lazy fetching disabled"))
        && opens_files(args)
        && isolation().is_some()
    {
        let git = Run {
            dir,
            args,
            base: "HEAD",
            env: &[],
            ui_text,
        };
        let repo = inside::Repository::of(&git).ok()?;
        return (!repo.unconfined()).then(|| repo.way_out(&inside::Notes::new(ui_text)));
    }
    let _ = (dir, args, said, ui_text);
    None
}

/// Whether Git with `args` opens files of the folder, to read or to write them.
fn opens_files(args: &[&str]) -> bool {
    let Some((verb, rest)) = args.split_first() else {
        return false;
    };
    match *verb {
        "add" | "status" | "checkout-index" | "check-ignore" | "merge" | "update-index" => true,
        // Also with `--cached`, for the attributes of what it changes.
        "apply" => true,
        "ls-files" => rest.contains(&"--others"),
        "diff-index" => !rest.contains(&"--cached"),
        "diff" => {
            // The index with a commit, or two commits, are only objects, as the attributes come
            // from a commit too.
            let revisions = rest
                .iter()
                .take_while(|a| **a != "--")
                .filter(|a| !a.starts_with('-'));
            let objects =
                revisions.clone().count() == 2 || revisions.clone().any(|r| r.contains(".."));
            !objects && !rest.contains(&"--cached")
        }
        _ => false,
    }
}

/// The bubblewrap here, when it works.
fn isolation() -> Option<Bubblewrap> {
    crate::chat::sandbox::bubblewrap()
        .filter(|_| task_shell::bwrap_possible(&task_shell::host_entry))
        .map(|program| Bubblewrap {
            program,
            mounts_open: crate::chat::sandbox::mounts_open_folders(),
        })
}

/// What shows Git the folder.
#[derive(Clone, Copy)]
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
struct Bubblewrap {
    program: &'static Path,
    /// Whether it mounts a folder that it is given open.
    mounts_open: bool,
}

impl Run<'_> {
    /// The command: inside when it opens files of the folder and this computer can.
    fn ready(&self) -> Result<Command, ChatError> {
        #[cfg(target_os = "linux")]
        if opens_files(self.args) {
            if let Some(bwrap) = isolation() {
                if let Some(git) = inside::Repository::of(self)?.git(bwrap, self, None)? {
                    return Ok(git);
                }
            }
        }
        let mut git = task_shell::worktree_git_at(self.dir, self.args, self.base);
        git.envs(self.env.iter().copied());
        Ok(git)
    }
}

#[cfg(target_os = "linux")]
mod inside;
#[cfg(all(test, target_os = "linux"))]
mod tests;
