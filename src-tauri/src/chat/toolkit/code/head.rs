//! Where the commits of a task's folder stay when the folder is deleted. Those on a branch stay
//! with it, which may be another than the task's own. A detached HEAD is recorded only for the
//! folder, so commits that nothing else has would go with it: they get a branch first.
//!
//! Only what HEAD is at counts. Commits that the person left behind, by amending one or by
//! switching away from a detached HEAD, are not looked for.

use std::path::{Path, PathBuf};

use super::worktrees::run;
use crate::chat::error::ChatError;

/// What keeps a commit in a repository without the folder. A tag does too, but nobody looks for
/// their work there, so it does not count.
const KEPT_BY: [&str; 2] = ["--branches", "--remotes"];

/// What a folder's HEAD is at, and what the repository has of it without the folder.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Head {
    commit: String,
    /// The branch that has its commits, or that [`Head::keep`] makes for them.
    pub(super) branch: String,
    /// How many of its commits are on no branch.
    pub(super) loose: u32,
}

/// The HEAD of the worktree `dir` of a task whose own branch is `own`.
pub(super) fn head_of(dir: &Path, own: &str) -> Result<Head, ChatError> {
    let commit = said(dir, &["rev-parse", "--verify", "HEAD^{commit}"])?;
    if let Some(branch) = branch_of(dir)? {
        return Ok(Head {
            commit,
            branch,
            loose: 0,
        });
    }
    detached(dir, commit, own)
}

/// The branch that HEAD is on in `dir`; none when it is detached.
fn branch_of(dir: &Path) -> Result<Option<String>, ChatError> {
    let full = said(dir, &["rev-parse", "--symbolic-full-name", "HEAD"])?;
    Ok(full.strip_prefix("refs/heads/").map(str::to_string))
}

fn detached(dir: &Path, commit: String, own: &str) -> Result<Head, ChatError> {
    let mut args = vec!["rev-list", "--count", &commit, "--not"];
    args.extend(KEPT_BY);
    let loose = count(&said(dir, &args)?)?;
    let branch = if loose > 0 {
        free_name(dir, own)?
    } else {
        let mut args = vec!["for-each-ref", "--format=%(refname:lstrip=2)"];
        args.extend(["--contains", &commit]);
        args.extend(["refs/heads", "refs/remotes"]);
        let having = said(dir, &args)?;
        let first = having.lines().next();
        let name = having.lines().find(|name| *name == own).or(first);
        name.unwrap_or(own).to_string()
    };
    Ok(Head {
        commit,
        branch,
        loose,
    })
}

fn said(dir: &Path, args: &[&str]) -> Result<String, ChatError> {
    run(dir, args, &[]).map(|out| out.trim().to_string())
}

/// A number that git wrote. Anything else is an error: read as none, it would say that there is
/// nothing to lose.
pub(super) fn count(text: &str) -> Result<u32, ChatError> {
    text.trim().parse().map_err(ChatError::internal)
}

/// A name for a new branch: the task's own with `-kept`, and a number while it is taken.
fn free_name(dir: &Path, own: &str) -> Result<String, ChatError> {
    // A task made in a folder with a detached HEAD has no branch of its own.
    let own = if own == "HEAD" {
        "cortex/detached"
    } else {
        own
    };
    let taken = said(
        dir,
        &["for-each-ref", "--format=%(refname:lstrip=2)", "refs/heads"],
    )?;
    let mut name = format!("{own}-kept");
    let mut n = 2;
    while taken.lines().any(|branch| branch == name) {
        name = format!("{own}-kept-{n}");
        n += 1;
    }
    Ok(name)
}

impl Head {
    /// Makes the branch when there are commits that nothing else has; returns its name. An error
    /// means that they are still only in the folder, which must then stay.
    pub(super) fn keep(&self, dir: &Path) -> Result<Option<String>, ChatError> {
        if self.loose == 0 {
            return Ok(None);
        }
        let name = format!("refs/heads/{}", self.branch);
        // The empty value refuses a branch that somebody made in the meantime.
        run(dir, &["update-ref", &name, &self.commit, ""], &[])?;
        Ok(Some(self.branch.clone()))
    }
}

/// Makes a branch for the commits that only a folder deleted by hand had: git still knows where
/// its HEAD was, until `git worktree prune`. Returns the folders and their new branches.
pub(super) fn keep_vanished(repo: &Path) -> Result<Vec<(PathBuf, String)>, ChatError> {
    let listed = run(repo, &["worktree", "list", "--porcelain"], &[])?;
    let mut kept = Vec::new();
    for entry in listed.split("\n\n") {
        let field = |name: &str| entry.lines().find_map(|line| line.strip_prefix(name));
        let (Some(folder), Some(commit)) = (field("worktree "), field("HEAD ")) else {
            continue;
        };
        if field("detached").is_none() || field("prunable").is_none() {
            continue;
        }
        // Of a commit that is not there any more, nothing can be kept.
        if run(
            repo,
            &["cat-file", "-e", &format!("{commit}^{{commit}}")],
            &[],
        )
        .is_err()
        {
            continue;
        }
        let folder = PathBuf::from(folder);
        let name = folder.file_name().unwrap_or_default().to_string_lossy();
        let own = match crate::support::names::slug(&name, 48) {
            slug if slug.is_empty() => "HEAD".to_string(),
            slug => format!("cortex/{slug}"),
        };
        if let Some(branch) = detached(repo, commit.to_string(), &own)?.keep(repo)? {
            kept.push((folder, branch));
        }
    }
    Ok(kept)
}

/// How many commits of a run in `dir`, since `base`, go with its branch `own` although the files
/// in the folder do not show them: the run left its branch, for a detached HEAD or for another.
pub(in crate::chat) fn unseen(dir: &Path, own: &str, base: &str) -> Result<u32, ChatError> {
    if branch_of(dir)?.as_deref() == Some(own) {
        return Ok(0);
    }
    let left_out = format!("--exclude={own}");
    let own = format!("refs/heads/{own}");
    let mut args = vec!["rev-list", "--count", "HEAD", &own, "--not", base];
    args.push(&left_out);
    args.extend(KEPT_BY);
    count(&said(dir, &args)?)
}
