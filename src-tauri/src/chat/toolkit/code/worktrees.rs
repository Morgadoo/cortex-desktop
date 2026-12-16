//! Removing a Code chat's worktree without losing work: its branch and commits always stay, work
//! that exists nowhere else is removed only once the user confirms, and uncommitted changes are
//! first kept in a snapshot commit. The main checkout is never what gets removed.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Serialize;

use crate::chat::error::ChatError;
use crate::chat::store::Worktree;

/// Where snapshots of uncommitted changes go; R3.8's restore reads them back.
const ARCHIVE_REFS: &str = "refs/cortex/archive";

/// What removing a worktree did, or why it did not.
#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", tag = "kind")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum Removal {
    /// The folder is gone and pruned from git. `snapshot` is the ref holding the uncommitted
    /// changes, when there were any.
    Removed { snapshot: Option<String> },
    /// Nothing was removed: this much work exists only in the worktree or only on this
    /// computer. Removing again with `confirmed` goes ahead.
    AtRisk { uncommitted: u32, unpushed: u32 },
}

/// Git in `dir`, with its error message when it fails.
fn run(dir: &Path, args: &[&str], env: &[(&str, &std::ffi::OsStr)]) -> Result<String, ChatError> {
    let mut command = Command::new("git");
    command
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("LC_ALL", "C")
        .envs(env.iter().copied());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let out = command.output().map_err(ChatError::internal)?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(ChatError::Invalid(
            String::from_utf8_lossy(&out.stderr).trim().to_string(),
        ))
    }
}

/// The worktrees git lists for `repo`, canonical, the main checkout first.
fn listed(repo: &Path) -> Result<Vec<PathBuf>, ChatError> {
    Ok(run(repo, &["worktree", "list", "--porcelain"], &[])?
        .lines()
        .filter_map(|line| line.strip_prefix("worktree "))
        .filter_map(|path| Path::new(path).canonicalize().ok())
        .collect())
}

/// How much work removing `dir` would put at risk: files with uncommitted changes (untracked
/// ones included; ignored ones are not work), and branch commits since `base` that no remote has.
fn at_risk(dir: &Path, base: &str) -> Result<(u32, u32), ChatError> {
    let uncommitted = run(dir, &["status", "--porcelain"], &[])?
        .lines()
        .filter(|l| !l.trim().is_empty())
        .count() as u32;
    let unpushed = run(
        dir,
        &["rev-list", "--count", "HEAD", "--not", base, "--remotes"],
        &[],
    )?
    .trim()
    .parse()
    .unwrap_or(0);
    Ok((uncommitted, unpushed))
}

/// Commits everything uncommitted in `dir` (untracked files included) without touching its
/// branch, index or files, and points a new ref under [`ARCHIVE_REFS`] at it; returns the ref.
fn snapshot(dir: &Path, branch: &str) -> Result<String, ChatError> {
    let git_dir = run(dir, &["rev-parse", "--git-dir"], &[])?;
    // In the worktree's own git folder, which goes with it.
    let index = dir.join(git_dir.trim()).join("cortex-snapshot-index");
    let index_env = [("GIT_INDEX_FILE", index.as_os_str())];
    let made = (|| {
        run(dir, &["read-tree", "HEAD"], &index_env)?;
        run(dir, &["add", "-A"], &index_env)?;
        let tree = run(dir, &["write-tree"], &index_env)?;
        // The app's commit, not the user's, and it must work without a git identity.
        let name = std::ffi::OsStr::new("Cortex");
        let email = std::ffi::OsStr::new("cortex@localhost");
        run(
            dir,
            &[
                "commit-tree",
                tree.trim(),
                "-p",
                "HEAD",
                "-m",
                &format!("Uncommitted changes of {branch}, kept when its worktree was removed"),
            ],
            &[
                ("GIT_AUTHOR_NAME", name),
                ("GIT_AUTHOR_EMAIL", email),
                ("GIT_COMMITTER_NAME", name),
                ("GIT_COMMITTER_EMAIL", email),
            ],
        )
    })();
    let _ = std::fs::remove_file(&index);
    let commit = made?;
    let stem = if branch == "HEAD" { "detached" } else { branch };
    let mut name = format!("{ARCHIVE_REFS}/{stem}");
    let mut n = 2;
    while run(dir, &["rev-parse", "--verify", "--quiet", &name], &[]).is_ok() {
        name = format!("{ARCHIVE_REFS}/{stem}-{n}");
        n += 1;
    }
    run(dir, &["update-ref", &name, commit.trim()], &[])?;
    Ok(name)
}

/// Removes the worktree at `dir`, recorded as `record`, and prunes it from git. The branch is
/// never deleted. With uncommitted changes or unpushed commits it removes nothing unless
/// `confirmed`, and then keeps the uncommitted changes in a [`snapshot`] first. Refuses a folder
/// that is not one of the repository's linked worktrees, the main checkout above all.
pub(crate) fn remove_worktree(
    dir: &str,
    record: &Worktree,
    confirmed: bool,
) -> Result<Removal, ChatError> {
    let not_a_worktree =
        || ChatError::Invalid("This folder is not a worktree of its repository.".into());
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
    let (uncommitted, unpushed) = at_risk(&path, &record.base_commit)?;
    if (uncommitted > 0 || unpushed > 0) && !confirmed {
        return Ok(Removal::AtRisk {
            uncommitted,
            unpushed,
        });
    }
    let snapshot = if uncommitted > 0 {
        Some(snapshot(&path, &record.branch)?)
    } else {
        None
    };
    let folder = path.to_string_lossy();
    let mut remove = vec!["worktree", "remove"];
    if snapshot.is_some() {
        remove.push("--force");
    }
    remove.push(&folder);
    run(&repo, &remove, &[])?;
    run(&repo, &["worktree", "prune"], &[])?;
    Ok(Removal::Removed { snapshot })
}
