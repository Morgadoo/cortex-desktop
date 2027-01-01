//! Removing a code task's worktree without losing work, and bringing it back: its branch and
//! commits always stay, work that exists nowhere else is removed only once the user confirms,
//! uncommitted changes are first kept in a snapshot commit that restoring puts back. The main
//! checkout is never what gets removed.

use std::path::{Path, PathBuf};

use serde::Serialize;

use super::head::{count, head_of, keep_vanished};
use super::{unsaved, Lost, Worktree};
use crate::chat::error::ChatError;

/// Where snapshots of uncommitted changes go; [`restore_worktree`] reads them back.
const ARCHIVE_REFS: &str = "refs/cortex/archive";

/// What removing a worktree did, or why it did not.
#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", tag = "kind")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum Removal {
    /// The folder is gone and pruned from git. `snapshot` is the ref holding the uncommitted
    /// changes, when there were any, and `kept` the branch made for commits that were on none.
    Removed {
        snapshot: Option<String>,
        kept: Option<String>,
    },
    /// Nothing was removed: this much work exists only in the worktree or only on this
    /// computer, and of `lost` no copy is kept. Removing again with `confirmed` goes ahead.
    AtRisk {
        uncommitted: u32,
        unpushed: u32,
        /// The branch that the commits stay on, which may be another than the task's.
        branch: String,
        /// How many of them are on no branch: then `branch` is made for them first.
        loose: u32,
        lost: Lost,
    },
}

/// Git in `dir`, with its error message when it fails.
pub(super) fn run(
    dir: &Path,
    args: &[&str],
    env: &[(&str, &std::ffi::OsStr)],
) -> Result<String, ChatError> {
    run_input(dir, args, env, None)
}

/// [`run`], with `input` written to git's standard input when given.
pub(super) fn run_input(
    dir: &Path,
    args: &[&str],
    env: &[(&str, &std::ffi::OsStr)],
    input: Option<&[u8]>,
) -> Result<String, ChatError> {
    said_by(dir, args, env, input).map(|(out, _)| out)
}

/// What git writes, and what it warns of while it succeeds.
pub(super) fn run_saying(dir: &Path, args: &[&str]) -> Result<(String, String), ChatError> {
    said_by(dir, args, &[], None)
}

fn said_by(
    dir: &Path,
    args: &[&str],
    env: &[(&str, &std::ffi::OsStr)],
    input: Option<&[u8]>,
) -> Result<(String, String), ChatError> {
    use std::io::Write as _;
    use std::process::Stdio;
    let mut command = super::folder_git::git_in(dir, args, env)?;
    if args.first() == Some(&"commit-tree") {
        super::workspace::ensure_author(dir, &mut command);
    }
    command
        .env("LC_ALL", "C")
        // Never a refresh of the real index as a side effect: points must leave it as it is.
        .env("GIT_OPTIONAL_LOCKS", "0");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let out = match input {
        None => command.output(),
        Some(bytes) => command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .and_then(|mut child| {
                // Written then closed before waiting, so git sees the end of its input.
                if let Some(mut stdin) = child.stdin.take() {
                    stdin.write_all(bytes)?;
                }
                child.wait_with_output()
            }),
    }
    .map_err(ChatError::internal)?;
    if out.status.success() {
        let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
        Ok((text(&out.stdout), text(&out.stderr)))
    } else {
        Err(ChatError::Invalid(super::git_said(
            dir,
            args,
            &out.stderr,
            &str::to_string,
        )))
    }
}

/// The worktrees git lists for `repo`, canonical, the main checkout first.
pub(super) fn listed(repo: &Path) -> Result<Vec<PathBuf>, ChatError> {
    Ok(run(repo, &["worktree", "list", "--porcelain"], &[])?
        .lines()
        .filter_map(|line| line.strip_prefix("worktree "))
        .filter_map(|path| Path::new(path).canonicalize().ok())
        .collect())
}

/// How many commits the branch in `dir` has since `base` that no remote has.
fn unpushed(dir: &Path, base: &str) -> Result<u32, ChatError> {
    let commits = run(
        dir,
        &["rev-list", "--count", "HEAD", "--not", base, "--remotes"],
        &[],
    )?;
    count(&commits)
}

/// Commits everything uncommitted in `dir` (untracked files included) without touching its
/// branch, index or files, and points a new ref under [`ARCHIVE_REFS`] at it; returns the ref.
fn snapshot(dir: &Path, branch: &str) -> Result<String, ChatError> {
    let tree = super::checkpoints::capture(dir)?;
    let commit = super::checkpoints::commit_tree(
        dir,
        &tree,
        &format!("Uncommitted changes of {branch}, kept when its worktree was removed"),
    )?;
    let stem = if branch == "HEAD" { "detached" } else { branch };
    let mut name = format!("{ARCHIVE_REFS}/{stem}");
    let mut n = 2;
    while run(dir, &["rev-parse", "--verify", "--quiet", &name], &[]).is_ok() {
        name = format!("{ARCHIVE_REFS}/{stem}-{n}");
        n += 1;
    }
    run(dir, &["update-ref", &name, &commit], &[])?;
    Ok(name)
}

/// Removes the worktree at `dir`, recorded as `record`, and prunes it from git. The branch is
/// never deleted. With uncommitted changes, unpushed commits or files of which no copy is kept
/// ([`unsaved`]) it removes nothing unless `confirmed`, and then keeps the uncommitted changes in
/// a [`snapshot`] first. Commits that are on no branch get one ([`head_of`]); without it, nothing
/// is removed. Refuses a folder that is not one of the repository's linked worktrees,
/// the main checkout above all.
pub(crate) fn remove_worktree(
    dir: &str,
    record: &Worktree,
    confirmed: bool,
) -> Result<Removal, ChatError> {
    let repo = Path::new(&record.repo)
        .canonicalize()
        .map_err(|_| ChatError::Invalid("The worktree's repository is gone.".into()))?;
    let path = Path::new(dir)
        .canonicalize()
        .map_err(|_| ChatError::Invalid("The worktree's folder is already gone.".into()))?;
    let trees = listed(&repo)?;
    // Git lists the main checkout first: never that one, only a linked worktree.
    if path == repo || !trees.iter().skip(1).any(|tree| tree == &path) {
        return Err(not_a_worktree());
    }
    let work = unsaved(&path, &repo)?;
    let unpushed = unpushed(&path, &record.base_commit)?;
    let head = head_of(&path, &record.branch)?;
    let nothing = work.uncommitted == 0 && unpushed == 0 && head.loose == 0 && work.lost.is_empty();
    if !nothing && !confirmed {
        return Ok(Removal::AtRisk {
            uncommitted: work.uncommitted,
            unpushed,
            branch: head.branch,
            loose: head.loose,
            lost: work.lost,
        });
    }
    let kept = head.keep(&path)?;
    let snapshot = if work.uncommitted > 0 {
        Some(snapshot(&path, &record.branch)?)
    } else {
        None
    };
    delete_worktree(&repo, &path, work.refused)?;
    Ok(Removal::Removed { snapshot, kept })
}

fn not_a_worktree() -> ChatError {
    ChatError::Invalid("This folder is not a worktree of its repository.".into())
}

/// Deletes the linked worktree at `dir`, and git's record of it. The files go with each of their
/// folders held open, which `git worktree remove` does not do; its refusals are kept: a locked
/// worktree and, unless `force`, one with changes or with submodules.
pub(in crate::chat) fn delete_worktree(
    repo: &Path,
    dir: &Path,
    force: bool,
) -> Result<(), ChatError> {
    let own = run(dir, &["rev-parse", "--absolute-git-dir"], &[])?;
    let own = Path::new(own.trim_end_matches('\n'));
    if !own.join("commondir").is_file() {
        return Err(not_a_worktree());
    }
    if own.join("locked").exists() {
        return Err(ChatError::Invalid(
            "This worktree is locked. Run git worktree unlock on it first.".into(),
        ));
    }
    let submodules = own.join("modules").read_dir();
    if !force && submodules.is_ok_and(|mut found| found.next().is_some()) {
        return Err(ChatError::Invalid(
            "This worktree has submodules, which may hold work of their own. Remove them first."
                .into(),
        ));
    }
    if !force && !run(dir, &["status", "--porcelain"], &[])?.trim().is_empty() {
        return Err(ChatError::Invalid(
            "New changes appeared in this worktree, so it was not removed. Try again.".into(),
        ));
    }
    std::fs::remove_dir_all(dir)
        .map_err(|e| ChatError::Invalid(format!("The worktree could not be removed: {e}")))?;
    prune(repo)
}

/// Removes a worktree and branch made a moment ago, when the task they were for could not be
/// saved: nothing was done in them yet.
pub(crate) fn discard_new_worktree(repo: &Path, dir: &Path, branch: &str) {
    let _ = delete_worktree(repo, dir, true);
    let _ = prune(repo);
    let _ = run(repo, &["branch", "-D", branch], &[]);
}

/// Forgets worktrees whose folders are gone (deleted by hand), so their branches can be checked
/// out again. Commits that only such a folder's HEAD had get a branch first.
pub(crate) fn prune(repo: &Path) -> Result<(), ChatError> {
    keep_vanished(repo)?;
    run(repo, &["worktree", "prune"], &[]).map(drop)
}

/// [`prune`] for the worktree `dir`, whose folder is gone.
pub(super) fn forget_vanished(repo: &Path, dir: &Path) -> Result<Removal, ChatError> {
    let kept = keep_vanished(repo)?;
    prune(repo)?;
    Ok(Removal::Removed {
        snapshot: None,
        kept: kept.into_iter().find_map(|(f, b)| (f == dir).then_some(b)),
    })
}

/// Adds the worktree `dir`, by `git worktree add` with `args`. Git in the new folder writes the
/// files: only there do the settings count that go with its branch and its Git folder.
pub(crate) fn add_worktree(repo: &Path, dir: &Path, args: &[&str]) -> Result<(), ChatError> {
    let add = ["worktree", "add", "-q", "--no-checkout"];
    run(repo, &[&add, args].concat(), &[])?;
    let written = run(dir, &["reset", "-q", "--hard"], &[]);
    written.map(drop).inspect_err(|_| {
        let left = delete_worktree(repo, dir, true).map_err(String::from);
        let _ = left.inspect_err(|e| log::warn!("a new worktree was not removed: {e}"));
    })
}

/// Makes a worktree at `dir` on the existing `branch` again, and puts back the uncommitted
/// changes kept in `snapshot` when it was removed, as long as the branch has not moved since (a
/// snapshot is a commit on top of the branch's tip). Returns whether the snapshot was put back.
pub(crate) fn restore_worktree(
    repo: &Path,
    dir: &Path,
    branch: &str,
    snapshot: Option<&str>,
) -> Result<bool, ChatError> {
    let tip = run(
        repo,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("refs/heads/{branch}"),
        ],
        &[],
    )
    .map_err(|_| ChatError::Invalid(format!("The branch {branch} no longer exists.")))?;
    prune(repo)?;
    let folder = dir.to_string_lossy();
    add_worktree(repo, dir, &[&folder, branch])?;
    let Some(snapshot) = snapshot else {
        return Ok(false);
    };
    let parent = run(
        repo,
        &["rev-parse", "--verify", "--quiet", &format!("{snapshot}^")],
        &[],
    );
    if parent.ok().as_deref().map(str::trim) != Some(tip.trim()) {
        return Ok(false);
    }
    // The snapshot's files in the folder, deletions included; then the index back to the
    // branch's, so the changes read as uncommitted and new files as untracked, as they were.
    run(dir, &["read-tree", "-u", "--reset", snapshot], &[])?;
    run(dir, &["reset", "-q"], &[])?;
    Ok(true)
}
