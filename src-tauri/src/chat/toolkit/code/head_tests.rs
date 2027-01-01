//! Commits that only a task's folder reaches stay in the repository when the folder goes.

use super::testing::{out, sh, World};
use super::*;
use std::path::PathBuf;

/// A task with nothing of its own yet, in a repository with a remote.
fn task() -> Option<(World, CodeTask, PathBuf)> {
    let w = World::new(true)?;
    let task = w.task(&w.add(), "a task");
    let folder = PathBuf::from(&task.worktree);
    Some((w, task, folder))
}

/// The local branches that have `commit`.
fn branches_with(w: &World, commit: &str) -> Vec<String> {
    let format = "--format=%(refname:short)";
    let list = out(
        &w.repo,
        &["for-each-ref", format, "--contains", commit, "refs/heads"],
    );
    list.lines().map(str::to_string).collect()
}

#[test]
fn archiving_keeps_the_commits_of_a_detached_head() {
    let Some((w, task, folder)) = task() else {
        return;
    };
    sh(&folder, &["checkout", "-q", "--detach"]);
    w.commit(&folder, "b.txt", "b", "work on no branch");
    let commit = out(&folder, &["rev-parse", "HEAD"]);
    // The question says that a branch is made for it, and which.
    let asked = archive_task(&w.config, &task.id, false).unwrap();
    let Removal::AtRisk { branch, loose, .. } = asked else {
        panic!("{asked:?}");
    };
    assert_eq!((branch.as_str(), loose), ("cortex/a-task-kept", 1));
    assert!(branches_with(&w, &commit).is_empty());
    let done = archive_task(&w.config, &task.id, true).unwrap();
    let kept = Some("cortex/a-task-kept".to_string());
    assert_eq!(
        done,
        Removal::Removed {
            snapshot: None,
            kept
        }
    );
    assert!(!folder.exists());
    assert_eq!(branches_with(&w, &commit), ["cortex/a-task-kept"]);
}

/// While somebody holds the new branch's lock, git cannot make it.
#[test]
fn without_the_branch_nothing_is_deleted() {
    let Some((w, task, folder)) = task() else {
        return;
    };
    sh(&folder, &["checkout", "-q", "--detach"]);
    w.commit(&folder, "b.txt", "b", "work on no branch");
    let lock = w.repo.join(".git/refs/heads/cortex/a-task-kept.lock");
    std::fs::write(&lock, "").unwrap();
    assert!(archive_task(&w.config, &task.id, true).is_err());
    assert!(folder.join("b.txt").is_file());
    let state = || load_task(&w.config, &task.id).unwrap().state;
    assert_eq!(state(), TaskState::Active);
    std::fs::remove_file(&lock).unwrap();
    // A branch of that name that the person has is left as it is.
    sh(&w.repo, &["branch", "cortex/a-task-kept", "main"]);
    let commit = out(&folder, &["rev-parse", "HEAD"]);
    archive_task(&w.config, &task.id, true).unwrap();
    assert_eq!(state(), TaskState::Archived);
    assert_eq!(branches_with(&w, &commit), ["cortex/a-task-kept-2"]);
}

/// The question names the branch that the commits are on, not the task's own.
#[test]
fn commits_on_another_branch_stay_on_that_one() {
    let Some((w, task, folder)) = task() else {
        return;
    };
    sh(&folder, &["checkout", "-q", "-b", "other"]);
    w.commit(&folder, "b.txt", "b", "work on another branch");
    let commit = out(&folder, &["rev-parse", "HEAD"]);
    // Detached on a commit that a branch has is the same.
    for place in ["other", "--detach"] {
        sh(&folder, &["checkout", "-q", place]);
        let asked = archive_task(&w.config, &task.id, false).unwrap();
        let Removal::AtRisk {
            branch,
            loose,
            unpushed,
            ..
        } = asked
        else {
            panic!("{asked:?}");
        };
        assert_eq!((branch.as_str(), loose, unpushed), ("other", 0, 1));
    }
    let done = archive_task(&w.config, &task.id, true).unwrap();
    assert!(matches!(done, Removal::Removed { kept: None, .. }));
    assert_eq!(branches_with(&w, &commit), ["other"]);
}

/// Of a folder deleted by hand, git still knows where its HEAD was until it is pruned.
#[test]
fn a_folder_deleted_by_hand_leaves_its_commits() {
    let Some((w, task, folder)) = task() else {
        return;
    };
    sh(&folder, &["checkout", "-q", "--detach"]);
    w.commit(&folder, "b.txt", "b", "work on no branch");
    let commit = out(&folder, &["rev-parse", "HEAD"]);
    std::fs::remove_dir_all(&folder).unwrap();
    let done = archive_task(&w.config, &task.id, true).unwrap();
    let Removal::Removed {
        kept: Some(kept), ..
    } = done
    else {
        panic!("{done:?}");
    };
    assert_eq!(branches_with(&w, &commit), [kept]);
}

/// Changes made on top of a detached HEAD do not go onto the task's own branch when it is
/// restored: their snapshot stays, and the task still says where.
#[test]
fn restoring_leaves_changes_that_are_not_of_its_branch() {
    let Some((w, task, folder)) = task() else {
        return;
    };
    sh(&folder, &["checkout", "-q", "--detach"]);
    w.commit(&folder, "b.txt", "b", "work on no branch");
    std::fs::write(folder.join("c.txt"), "c").unwrap();
    archive_task(&w.config, &task.id, true).unwrap();
    let restored = restore_task(&w.config, &w.worktrees, &w.approved, &task.id).unwrap();
    let snapshot = restored.snapshot.unwrap();
    assert_eq!(out(&w.repo, &["show", &format!("{snapshot}:c.txt")]), "c");
}

#[test]
fn cleaning_up_keeps_the_commits_of_a_detached_head() {
    let Some((w, task, folder)) = task() else {
        return;
    };
    w.commit(&folder, "b.txt", "b", "merged work");
    integration::merge_locally(&w.config, &task.id, MergeMethod::Merge).unwrap();
    sh(&folder, &["checkout", "-q", "--detach"]);
    w.commit(&folder, "c.txt", "c", "work on no branch");
    let commit = out(&folder, &["rev-parse", "HEAD"]);
    let asked = cleanup_task(&w.config, &task.id, false, w.to()).unwrap();
    let Cleanup::AtRisk {
        lost,
        loose,
        branch,
    } = asked
    else {
        panic!("{asked:?}");
    };
    assert!(lost.is_empty());
    assert_eq!((branch.as_str(), loose), ("cortex/a-task-kept", 1));
    let done = cleanup_task(&w.config, &task.id, true, w.to()).unwrap();
    assert!(matches!(
        done,
        Cleanup::Cleaned {
            kept: Some(_),
            branch_deleted: true,
            ..
        }
    ));
    assert!(!folder.exists());
    assert_eq!(branches_with(&w, &commit), ["cortex/a-task-kept"]);
}
