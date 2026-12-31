//! The end of a code task's life (report 08 §5.3 points 7 and 8, §8): merging its branch on this
//! computer when there is no forge, cleaning up once it is merged without ever deleting work that
//! exists nowhere else, and putting the records right when the app starts (a worktree deleted by
//! hand makes the task an orphan; a branch already in the default branch marks it merged).
//!
//! Cleanup archives through [`super::archive_task`], the one path that removes a task's worktree,
//! so whatever archiving releases is released here too.

use std::path::{Path, PathBuf};

use chrono::Utc;
use serde::Serialize;

use super::head::head_of;
use super::worktrees::{listed, prune, run};
use super::{
    archive_task, delete_task, exists, find_repo, list_tasks, load_task, save_task, target_branch,
    unsaved, CodeTask, Lost, MergeMethod, MergeVia, Merged, PrState, Removal, TaskState,
};
use crate::chat::error::ChatError;
use crate::chat::store;

/// What cleaning up a merged task did, or why it did nothing.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum Cleanup {
    /// The task is archived. `snapshot` holds its uncommitted changes, and then its branch was
    /// kept so restoring puts them back. `kept` is the branch made for commits that were on none.
    Cleaned {
        snapshot: Option<String>,
        kept: Option<String>,
        branch_deleted: bool,
        remote_branch_deleted: bool,
        points_deleted: u32,
    },
    /// Nothing changed: the branch has this many commits that are not merged.
    Unmerged { commits: u32 },
    /// Nothing changed: no copy of `lost` is kept, and `loose` commits are on no branch, so
    /// `branch` is made for them first. Cleaning up again with `confirmed` goes ahead.
    AtRisk {
        lost: Lost,
        loose: u32,
        branch: String,
    },
}

/// What putting the records right changed for a task.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum Reconciliation {
    /// Its worktree is gone.
    Orphaned,
    /// Its branch is already in its default branch.
    MergedOutside,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct Reconciled {
    pub task_id: String,
    pub change: Reconciliation,
}

pub(super) fn tip(dir: &Path, branch: &str) -> Option<String> {
    run(
        dir,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("refs/heads/{branch}^{{commit}}"),
        ],
        &[],
    )
    .ok()
    .map(|t| t.trim().to_string())
    .filter(|t| !t.is_empty())
}

/// Commits reachable from `from` and from none of `merged` (refs or commits that exist).
fn not_in(dir: &Path, from: &str, merged: &[String]) -> u32 {
    if !exists(dir, from) {
        return 0;
    }
    let mut args = vec!["rev-list", "--count", from];
    if !merged.is_empty() {
        args.push("--not");
        args.extend(merged.iter().map(String::as_str));
    }
    run(dir, &args, &[])
        .ok()
        .and_then(|n| n.trim().parse().ok())
        .unwrap_or(u32::MAX)
}

/// What is known merged: the recorded commit and the target branch, here and on `origin`. With
/// `remote_only`, what the remote is known to hold: the recorded commit only once the merge is
/// there (the forge merged it, or the local merge was pushed).
fn merged_set(dir: &Path, merged: &Merged, remote_only: bool) -> Vec<String> {
    let remote_into = format!("refs/remotes/origin/{}", merged.into);
    let pushed = |commit: &str| {
        exists(dir, &remote_into)
            && run(
                dir,
                &["merge-base", "--is-ancestor", commit, &remote_into],
                &[],
            )
            .is_ok()
    };
    let mut known = Vec::new();
    if !remote_only || merged.via == MergeVia::Forge || merged.result.as_deref().is_some_and(pushed)
    {
        known.push(merged.commit.clone());
    }
    if !remote_only {
        known.push(format!("refs/heads/{}", merged.into));
    }
    known.push(remote_into);
    known.into_iter().filter(|r| exists(dir, r)).collect()
}

/// Where `branch` is checked out, if anywhere.
fn checkout_of(repo: &Path, branch: &str) -> Option<PathBuf> {
    let wanted = format!("branch refs/heads/{branch}");
    let list = run(repo, &["worktree", "list", "--porcelain"], &[]).ok()?;
    let mut current: Option<&str> = None;
    for line in list.lines() {
        if let Some(path) = line.strip_prefix("worktree ") {
            current = Some(path);
        } else if line == wanted {
            return current.map(PathBuf::from);
        }
    }
    None
}

/// The tree of merging `theirs` into `ours`, or `None` when they conflict. Which files merge in a
/// way of their own is what `ours` says, so no file of the checkout is opened. Needs git 2.41.
pub(super) fn merge_tree(
    repo: &Path,
    ours: &str,
    theirs: &str,
    ui_text: &dyn Fn(&str) -> String,
) -> Result<Option<String>, ChatError> {
    let out = cortex_machines::task_shell::host_git_at(repo)
        .arg(format!("--attr-source={ours}"))
        .args(["merge-tree", "--write-tree", "--name-only", ours, theirs])
        .env("LC_ALL", "C")
        .output()
        .map_err(ChatError::internal)?;
    match out.status.code() {
        Some(0) => Ok(String::from_utf8_lossy(&out.stdout)
            .lines()
            .next()
            .map(|t| t.trim().to_string())),
        Some(1) => Ok(None),
        _ => {
            // An older git answers that it does not know the option, or with its usage;
            // anything else is another failure.
            let words = String::from_utf8_lossy(&out.stderr);
            let old = ["unknown option: --attr-source", "usage: git merge-tree"]
                .iter()
                .any(|sign| words.contains(sign));
            let note = old.then(|| ui_text("Merging on this computer needs git 2.41 or newer."));
            Err(ChatError::Invalid(super::said(
                "git",
                &out.stderr,
                note.as_deref(),
            )))
        }
    }
}

/// Merges an active task's branch into its default branch on this computer, as a merge commit
/// or one squashed commit, for a task with no open PR. Refused with uncommitted changes in the
/// task (they would not be part of it), with nothing to merge, and on conflicts. The commit is
/// made without a checkout; a checkout of the target branch is then only fast-forwarded, which
/// git refuses rather than overwrite changes there.
#[cfg(test)]
pub(super) fn merge_locally(
    config_dir: &Path,
    task_id: &str,
    method: MergeMethod,
) -> Result<CodeTask, ChatError> {
    merge_local_revision(config_dir, task_id, method, None)
}
fn merge_local_revision(
    config_dir: &Path,
    task_id: &str,
    method: MergeMethod,
    reviewed: Option<&str>,
) -> Result<CodeTask, ChatError> {
    let mut task = load_task(config_dir, task_id)?;
    if task.state != TaskState::Active {
        return Err(ChatError::Invalid(
            "This task has no worktree; restore it first.".into(),
        ));
    }
    if task.merged.is_some() {
        return Err(ChatError::Invalid("This task is already merged.".into()));
    }
    if task
        .pr
        .as_ref()
        .is_some_and(|pr| matches!(pr.state, PrState::Open | PrState::Draft))
    {
        return Err(ChatError::Invalid(
            "This task has an open pull request; merge it there.".into(),
        ));
    }
    if method == MergeMethod::Rebase {
        return Err(ChatError::Invalid(
            "On this computer a task is merged with a merge commit or squashed.".into(),
        ));
    }
    let repo = find_repo(config_dir, &task.repo_id)?;
    let top = Path::new(&repo.path);
    let into = target_branch(&task, &repo);
    ready_to_merge(&task)?;
    let ours = tip(top, &into)
        .ok_or_else(|| ChatError::Invalid(format!("The branch {into} does not exist.")))?;
    let theirs = tip(top, &task.branch).ok_or_else(|| {
        ChatError::Invalid(format!("The branch {} no longer exists.", task.branch))
    })?;
    if reviewed.is_some_and(|sha| sha != theirs) {
        return Err(ChatError::Invalid(
            "This review is out of date. Refresh the changes.".into(),
        ));
    }
    if not_in(top, &theirs, std::slice::from_ref(&ours)) == 0 {
        return Err(ChatError::Invalid(format!(
            "The branch has nothing to merge into {into}."
        )));
    }
    let ui_text = crate::chat::ui_language::shown_text(config_dir);
    let tree = merge_tree(top, &ours, &theirs, &ui_text)?.ok_or_else(|| {
        ChatError::Invalid(format!(
            "The branch conflicts with {into}. Update it from {into} first."
        ))
    })?;
    let message = match method {
        MergeMethod::Squash => {
            let subjects = run(
                top,
                &[
                    "log",
                    "--reverse",
                    "--format=- %s",
                    &format!("{ours}..{theirs}"),
                ],
                &[],
            )?;
            format!(
                "{}\n\nSquashed from the branch {}:\n{}",
                task.title,
                task.branch,
                subjects.trim_end()
            )
        }
        _ => format!("Merge branch '{}'\n\n{}", task.branch, task.title),
    };
    let mut args = vec!["commit-tree", tree.as_str(), "-p", ours.as_str()];
    if method == MergeMethod::Merge {
        args.extend(["-p", theirs.as_str()]);
    }
    args.extend(["-m", message.as_str()]);
    // `commit-tree` signs only when told to, unlike `commit`.
    let sign = ["config", "--type=bool", "--get", "commit.gpgsign"];
    if run(top, &sign, &[]).is_ok_and(|value| value.trim() == "true") {
        args.insert(1, "-S");
    }
    let commit = run(top, &args, &[])?.trim().to_string();
    match checkout_of(top, &into) {
        Some(checkout) => {
            let forward = super::checkpoints::check_forward(&checkout, &commit)
                .and_then(|()| run(&checkout, &["merge", "--ff-only", "-q", &commit], &[]));
            forward.map_err(|e| {
                ChatError::Invalid(format!(
                    "{into} is checked out in {} and could not be moved to the merge.\n{}",
                    checkout.display(),
                    String::from(super::in_their_words(config_dir, e))
                ))
            })?;
        }
        None => {
            run(
                top,
                &["update-ref", &format!("refs/heads/{into}"), &commit, &ours],
                &[],
            )?;
        }
    }
    task.closed = false;
    task.merged = Some(Merged {
        at: Utc::now(),
        via: MergeVia::Local,
        commit: theirs,
        into,
        result: Some(commit),
    });
    save_task(config_dir, &mut task)?;
    Ok(task)
}

fn ready_to_merge(task: &CodeTask) -> Result<(), ChatError> {
    let dir = Path::new(&task.worktree);
    super::task_pr::reviewed_files(dir, task)?;
    if super::task_runs::dirty_worktree(dir) != Some(false) {
        return Err(ChatError::Invalid(
            "The task has uncommitted changes. Save them first.".into(),
        ));
    }
    Ok(())
}

/// "Fazer merge": the task's open PR on its forge, else its branch into the default branch on
/// this computer.
pub(in crate::chat) fn merge_task(
    config_dir: &Path,
    task_id: &str,
    method: MergeMethod,
    tools: &super::Forges,
    revision: &str,
) -> Result<CodeTask, ChatError> {
    let task = load_task(config_dir, task_id)?;
    if tip(Path::new(&task.worktree), &task.branch).as_deref() != Some(revision) {
        return Err(ChatError::Invalid(
            "This review is out of date. Refresh the changes.".into(),
        ));
    }
    let open = task
        .pr
        .as_ref()
        .is_some_and(|pr| matches!(pr.state, PrState::Open | PrState::Draft));
    if open {
        ready_to_merge(&task)?;
        if super::task_pr::unpushed_of(config_dir, task_id) > 0 {
            return Err(ChatError::Invalid("Push your changes first.".into()));
        }
        super::merge_pr(config_dir, task_id, method, tools, revision)
    } else {
        merge_local_revision(config_dir, task_id, method, Some(revision))
    }
}

/// Cleans up a merged task: refused, changing nothing, while its branch has commits that are
/// not merged; otherwise archived (uncommitted changes kept in a snapshot first), its branch
/// deleted here and on `origin` when everything on it is merged there too and no snapshot was
/// needed, and its restore points deleted. Files of which no copy is kept, and commits that are
/// on no branch, need `confirmed`; on `origin` only the addresses `to` are used. The caller has stopped what ran in the worktree.
pub(in crate::chat) fn cleanup_task(
    config_dir: &Path,
    task_id: &str,
    confirmed: bool,
    to: Vec<String>,
) -> Result<Cleanup, ChatError> {
    let task = load_task(config_dir, task_id)?;
    if task.state == TaskState::Archived {
        return Err(ChatError::Invalid("This task is already archived.".into()));
    }
    let merged = task.merged.clone().ok_or_else(|| {
        ChatError::Invalid("This task is not merged yet. Archive it instead.".into())
    })?;
    let repo = find_repo(config_dir, &task.repo_id)?;
    let top = PathBuf::from(&repo.path);
    let local = format!("refs/heads/{}", task.branch);
    let unmerged = not_in(&top, &local, &merged_set(&top, &merged, false));
    if unmerged > 0 {
        return Ok(Cleanup::Unmerged { commits: unmerged });
    }
    let folder = Path::new(&task.worktree);
    if !confirmed && folder.exists() {
        let lost = unsaved(folder, &top)?.lost;
        let head = head_of(folder, &task.branch)?;
        if !lost.is_empty() || head.loose > 0 {
            return Ok(Cleanup::AtRisk {
                lost,
                loose: head.loose,
                branch: head.branch,
            });
        }
    }
    let (snapshot, kept) = match archive_task(config_dir, task_id, true)? {
        Removal::Removed { snapshot, kept } => (snapshot, kept),
        Removal::AtRisk { .. } => {
            return Err(ChatError::Invalid("The worktree was not removed.".into()))
        }
    };
    let mut branch_deleted = false;
    let mut remote_branch_deleted = false;
    if snapshot.is_none() {
        branch_deleted =
            exists(&top, &local) && run(&top, &["branch", "-D", &task.branch], &[]).is_ok();
        let remote = format!("refs/remotes/origin/{}", task.branch);
        if exists(&top, &remote) && not_in(&top, &remote, &merged_set(&top, &merged, true)) == 0 {
            let delete = ["push", "origin", "--delete", &task.branch];
            let quiet = [("GIT_TERMINAL_PROMPT", std::ffi::OsStr::new("0"))];
            match super::push_agreed(config_dir, task_id, Some(to), true)
                .and_then(|_| run(&top, &delete, &quiet))
            {
                Ok(_) => remote_branch_deleted = true,
                Err(e) => log::warn!("the task's remote branch was not deleted: {e}"),
            }
        }
    }
    let points_deleted = super::delete_points(&top, &task.id)?;
    Ok(Cleanup::Cleaned {
        snapshot,
        kept,
        branch_deleted,
        remote_branch_deleted,
        points_deleted,
    })
}

/// Whether an active task's worktree is gone: its folder, or git's record of it.
fn vanished(task: &CodeTask, repo_path: &Path) -> bool {
    let Ok(folder) = Path::new(&task.worktree).canonicalize() else {
        return true;
    };
    listed(repo_path).map_or(true, |trees| !trees.contains(&folder))
}

/// A task whose branch has work of its own that is already in its default branch, here or on
/// `origin` as last fetched: merged outside the app.
fn merged_outside(task: &CodeTask, top: &Path, into: &str) -> Option<Merged> {
    if task.branch == into {
        return None;
    }
    let tip = tip(top, &task.branch)?;
    let own = not_in(top, &tip, std::slice::from_ref(&task.base_commit));
    if own == 0 || own == u32::MAX {
        return None;
    }
    let inside = [
        format!("refs/heads/{into}"),
        format!("refs/remotes/origin/{into}"),
    ]
    .iter()
    .any(|r| {
        exists(top, r)
            && run(top, &["symbolic-ref", "-q", r], &[]).is_err()
            && run(top, &["merge-base", "--is-ancestor", &tip, r], &[]).is_ok()
    });
    inside.then(|| Merged {
        at: Utc::now(),
        via: MergeVia::Elsewhere,
        commit: tip,
        into: into.to_string(),
        result: None,
    })
}

/// Puts the task records right with the disk, from local git only (no fetch): active tasks whose
/// worktree is gone become orphans, and tasks whose branch is already in their default branch
/// are marked merged. Returns what changed.
pub(in crate::chat) fn reconcile(config_dir: &Path) -> Vec<Reconciled> {
    let mut changes = Vec::new();
    for mut task in list_tasks(config_dir, None) {
        let Ok(repo) = find_repo(config_dir, &task.repo_id) else {
            continue;
        };
        let top = PathBuf::from(&repo.path);
        let mut change = None;
        if task.state == TaskState::Active && vanished(&task, &top) {
            task.state = TaskState::Orphan;
            change = Some(Reconciliation::Orphaned);
        }
        let open_pr = task
            .pr
            .as_ref()
            .is_some_and(|pr| matches!(pr.state, PrState::Open | PrState::Draft));
        if task.state != TaskState::Archived && task.merged.is_none() && !open_pr && top.is_dir() {
            let into = super::task_status::default_branch(&top, &repo);
            if let Some(merged) = merged_outside(&task, &top, &into) {
                task.closed = false;
                task.merged = Some(merged);
                change = change.or(Some(Reconciliation::MergedOutside));
            }
        }
        let Some(change) = change else { continue };
        if let Err(e) = save_task(config_dir, &mut task) {
            log::warn!("could not keep a task's reconciled state: {e}");
            continue;
        }
        changes.push(Reconciled {
            task_id: task.id.clone(),
            change,
        });
    }
    changes
}

/// Forgets an orphaned task: git's stale record of its worktree and its restore points go, its
/// chats are no longer linked to it, and its record is deleted. Its branch and chats stay.
pub(in crate::chat) fn forget_task(config_dir: &Path, task_id: &str) -> Result<(), ChatError> {
    let task = load_task(config_dir, task_id)?;
    if task.state != TaskState::Orphan {
        return Err(ChatError::Invalid(
            "Only a task whose worktree is gone can be forgotten; archive this one instead.".into(),
        ));
    }
    if let Ok(repo) = find_repo(config_dir, &task.repo_id) {
        let top = Path::new(&repo.path);
        if top.is_dir() {
            prune(top)?;
            super::delete_points(top, &task.id)?;
        }
    }
    for id in &task.conversations {
        if let Ok(mut chat) = store::load_conversation(config_dir, id) {
            chat.code_task_id = None;
            store::save_conversation(config_dir, &chat)?;
        }
    }
    delete_task(config_dir, &task)
}

#[cfg(test)]
mod tests;
