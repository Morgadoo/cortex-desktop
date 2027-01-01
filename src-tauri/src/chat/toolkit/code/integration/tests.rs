//! Local merge, cleanup and reconciliation against temporary repositories with a local bare
//! remote: the cleanup must never delete work that exists nowhere else.

use super::*;
use crate::chat::code::testing::{out, sh, World};
use crate::chat::code::{resting, restore_task, TaskActivity};

/// Points the task as restore points would, so cleanup has some to delete.
fn points(w: &World, task: &CodeTask, n: u32) {
    for i in 1..=n {
        sh(
            &w.repo,
            &[
                "update-ref",
                &format!("refs/cortex/checkpoints/{}/{i}", task.id),
                &format!("refs/heads/{}", task.branch),
            ],
        );
    }
}

fn has_ref(dir: &Path, name: &str) -> bool {
    // The bare remote is read only when it is named.
    let bare = !dir.join(".git").exists();
    let git_dir = if bare {
        "--git-dir=."
    } else {
        "--git-dir=.git"
    };
    !out(dir, &[git_dir, "rev-parse", "--verify", "--quiet", name]).is_empty()
}

#[test]
fn cleanup_after_a_merge_deletes_the_worktree_branches_and_points() {
    let Some(w) = World::new(true) else {
        return;
    };
    let repo = w.add();
    let task = w.task(&repo, "Add a login page");
    let dir = PathBuf::from(&task.worktree);
    w.commit(&dir, "login.html", "<form>", "Add the login form");
    sh(&dir, &["push", "-q", "-u", "origin", &task.branch]);
    points(&w, &task, 2);
    // Not merged yet: cleanup is not the way.
    assert!(cleanup_task(&w.config, &task.id, false, w.to()).is_err());

    let merged = merge_locally(&w.config, &task.id, MergeMethod::Merge).unwrap();
    assert_eq!(resting(&merged), TaskActivity::Merged);
    // A local merge is not on the remote's main: the remote branch is the only copy there.
    let kept_remote = cleanup_task(&w.config, &task.id, false, w.to()).unwrap();
    assert_eq!(
        kept_remote,
        Cleanup::Cleaned {
            snapshot: None,
            kept: None,
            branch_deleted: true,
            remote_branch_deleted: false,
            points_deleted: 2,
        }
    );
    assert!(!dir.exists());
    assert!(!has_ref(&w.repo, &format!("refs/heads/{}", task.branch)));
    assert!(has_ref(&w.remote, &format!("refs/heads/{}", task.branch)));
    assert!(out(&w.repo, &["for-each-ref", "refs/cortex/checkpoints/"]).is_empty());
    assert_eq!(
        load_task(&w.config, &task.id).unwrap().state,
        TaskState::Archived
    );
    // The work is in main.
    assert!(w.repo.join("login.html").exists());
}

#[test]
fn cleanup_deletes_the_remote_branch_once_the_remote_has_the_merge() {
    let Some(w) = World::new(true) else {
        return;
    };
    let repo = w.add();
    let task = w.task(&repo, "Fix the footer");
    let dir = PathBuf::from(&task.worktree);
    w.commit(&dir, "footer.html", "<footer>", "Fix the footer");
    sh(&dir, &["push", "-q", "-u", "origin", &task.branch]);
    merge_locally(&w.config, &task.id, MergeMethod::Squash).unwrap();
    sh(&w.repo, &["push", "-q", "origin", "main"]);
    let done = cleanup_task(&w.config, &task.id, false, w.to()).unwrap();
    assert!(matches!(
        done,
        Cleanup::Cleaned {
            snapshot: None,
            branch_deleted: true,
            remote_branch_deleted: true,
            ..
        }
    ));
    assert!(!has_ref(&w.remote, &format!("refs/heads/{}", task.branch)));
}

#[test]
fn cleanup_keeps_uncommitted_changes_in_a_snapshot_and_the_branch() {
    let Some(w) = World::new(false) else {
        return;
    };
    let repo = w.add();
    let task = w.task(&repo, "Add a login page");
    let dir = PathBuf::from(&task.worktree);
    w.commit(&dir, "login.html", "<form>", "Add the login form");
    merge_locally(&w.config, &task.id, MergeMethod::Merge).unwrap();
    std::fs::write(dir.join("notes.txt"), "keep me").unwrap();
    let Cleanup::Cleaned {
        snapshot: Some(snapshot),
        branch_deleted: false,
        ..
    } = cleanup_task(&w.config, &task.id, false, w.to()).unwrap()
    else {
        panic!("a snapshot, and the branch kept");
    };
    assert!(has_ref(&w.repo, &snapshot));
    assert!(has_ref(&w.repo, &format!("refs/heads/{}", task.branch)));
    assert!(!dir.exists());
    let back = restore_task(&w.config, &w.worktrees, &w.approved, &task.id).unwrap();
    assert_eq!(
        std::fs::read_to_string(Path::new(&back.worktree).join("notes.txt")).unwrap(),
        "keep me"
    );
}

#[test]
fn cleanup_refuses_commits_made_after_the_merge() {
    let Some(w) = World::new(true) else {
        return;
    };
    let repo = w.add();
    let task = w.task(&repo, "Add a login page");
    let dir = PathBuf::from(&task.worktree);
    w.commit(&dir, "login.html", "<form>", "Add the login form");
    merge_locally(&w.config, &task.id, MergeMethod::Squash).unwrap();
    w.commit(&dir, "later.txt", "later", "A commit after the merge");
    let tip = out(&dir, &["rev-parse", "HEAD"]);
    assert_eq!(
        cleanup_task(&w.config, &task.id, false, w.to()).unwrap(),
        Cleanup::Unmerged { commits: 1 }
    );
    // Nothing changed.
    assert!(dir.join("later.txt").exists());
    assert_eq!(
        out(
            &w.repo,
            &["rev-parse", &format!("refs/heads/{}", task.branch)]
        ),
        tip
    );
    assert_eq!(
        load_task(&w.config, &task.id).unwrap().state,
        TaskState::Active
    );
}

#[test]
fn a_local_merge_commits_without_a_checkout_and_fast_forwards_main() {
    let Some(w) = World::new(false) else {
        return;
    };
    let repo = w.add();
    // main is checked out in the repository: it is fast-forwarded, its files follow.
    let task = w.task(&repo, "Add a login page");
    let dir = PathBuf::from(&task.worktree);
    w.commit(&dir, "login.html", "<form>", "Add the login form");
    let tip = out(&dir, &["rev-parse", "HEAD"]);
    let merged = merge_locally(&w.config, &task.id, MergeMethod::Merge).unwrap();
    let parents = out(&w.repo, &["rev-list", "--parents", "-n", "1", "main"]);
    assert_eq!(parents.split(' ').count(), 3, "a merge commit");
    assert!(parents.ends_with(&tip), "its second parent is the branch");
    assert!(w.repo.join("login.html").exists());
    assert!(out(&w.repo, &["status", "--porcelain"]).is_empty());
    assert_eq!(merged.merged.unwrap().via, MergeVia::Local);
    // Merged twice: refused.
    assert!(merge_locally(&w.config, &task.id, MergeMethod::Merge).is_err());

    // main not checked out anywhere: the ref moves, as one squashed commit.
    sh(&w.repo, &["switch", "-q", "-c", "elsewhere"]);
    let other = w.task(&repo, "Fix the footer");
    let dir = PathBuf::from(&other.worktree);
    w.commit(&dir, "footer.html", "<footer>", "Footer");
    w.commit(&dir, "footer.css", "footer{}", "Footer style");
    merge_locally(&w.config, &other.id, MergeMethod::Squash).unwrap();
    let parents = out(&w.repo, &["rev-list", "--parents", "-n", "1", "main"]);
    assert_eq!(parents.split(' ').count(), 2, "one parent");
    let message = out(&w.repo, &["log", "-1", "--format=%B", "main"]);
    assert!(message.starts_with("Fix the footer") && message.contains("- Footer style"));
    assert_eq!(out(&w.repo, &["show", "main:footer.css"]), "footer{}");
    assert!(
        !w.repo.join("footer.css").exists(),
        "the checkout was not touched"
    );
    // Rebase is not a local method.
    let third = w.task(&repo, "Third");
    w.commit(Path::new(&third.worktree), "t.txt", "t", "T");
    assert!(merge_locally(&w.config, &third.id, MergeMethod::Rebase).is_err());
}

#[test]
fn saving_and_merging_without_an_identity_leave_git_config_untouched() {
    let Some(w) = World::new(false) else { return };
    let task = w.task(&w.add(), "Update notes");
    let dir = Path::new(&task.worktree);
    for key in ["user.name", "user.email"] {
        sh(dir, &["config", key, ""]);
    }
    std::fs::write(dir.join("notes.txt"), "notes").unwrap();
    let review = super::super::review(
        &w.config,
        &task.worktree,
        Some(task.clone()),
        super::super::ChangesMode::Branch,
    )
    .unwrap();
    assert!(review.dirty && review.local_author && !review.has_commits);
    super::super::commit(&task.worktree, "Update notes").unwrap();
    assert_eq!(out(dir, &["log", "-1", "--format=%an"]).trim(), "Cortex");
    merge_locally(&w.config, &task.id, MergeMethod::Merge).unwrap();
    assert_eq!(
        out(&w.repo, &["log", "-1", "--format=%cn"]).trim(),
        "Cortex"
    );
    assert!(out(dir, &["config", "user.name"]).trim().is_empty());
}

#[test]
fn a_local_merge_refuses_conflicts_uncommitted_changes_and_nothing_to_merge() {
    let Some(w) = World::new(false) else {
        return;
    };
    let repo = w.add();
    let task = w.task(&repo, "Change a");
    let dir = PathBuf::from(&task.worktree);
    // Nothing to merge yet.
    assert!(merge_locally(&w.config, &task.id, MergeMethod::Merge).is_err());
    w.commit(&dir, "a.txt", "ONE\ntwo\nthree\n", "Shout one");
    // Uncommitted changes would be left out.
    std::fs::write(dir.join("b.txt"), "b").unwrap();
    let e = String::from(merge_locally(&w.config, &task.id, MergeMethod::Merge).unwrap_err());
    assert!(e.contains("uncommitted"), "{e}");
    std::fs::remove_file(dir.join("b.txt")).unwrap();
    // main changed the same line.
    w.commit(&w.repo, "a.txt", "uno\ntwo\nthree\n", "Spanish one");
    let main = out(&w.repo, &["rev-parse", "main"]);
    let e = String::from(merge_locally(&w.config, &task.id, MergeMethod::Merge).unwrap_err());
    assert!(e.contains("conflicts with main"), "{e}");
    assert_eq!(out(&w.repo, &["rev-parse", "main"]), main, "main unchanged");
    assert!(load_task(&w.config, &task.id).unwrap().merged.is_none());
}

#[test]
fn a_vanished_worktree_makes_an_orphan_that_restores_or_is_forgotten() {
    let Some(w) = World::new(false) else {
        return;
    };
    let repo = w.add();
    let kept = w.task(&repo, "Keep me");
    let lost = w.task(&repo, "Lose me");
    let gone = w.task(&repo, "Forget me");
    w.commit(Path::new(&lost.worktree), "l.txt", "l", "L");
    std::fs::remove_dir_all(&lost.worktree).unwrap();
    std::fs::remove_dir_all(&gone.worktree).unwrap();
    let mut found = reconcile(&w.config);
    found.sort_by(|a, b| a.task_id.cmp(&b.task_id));
    let mut expected = vec![
        Reconciled {
            task_id: lost.id.clone(),
            change: Reconciliation::Orphaned,
        },
        Reconciled {
            task_id: gone.id.clone(),
            change: Reconciliation::Orphaned,
        },
    ];
    expected.sort_by(|a, b| a.task_id.cmp(&b.task_id));
    assert_eq!(found, expected);
    assert!(reconcile(&w.config).is_empty(), "once");
    let orphan = load_task(&w.config, &lost.id).unwrap();
    assert_eq!(orphan.state, TaskState::Orphan);
    assert_eq!(resting(&orphan), TaskActivity::Orphan);
    assert_eq!(
        load_task(&w.config, &kept.id).unwrap().state,
        TaskState::Active
    );
    // Only an orphan can be forgotten.
    assert!(forget_task(&w.config, &kept.id).is_err());

    // Restore: the worktree again, from the branch with its commit.
    let back = restore_task(&w.config, &w.worktrees, &w.approved, &lost.id).unwrap();
    assert_eq!(back.state, TaskState::Active);
    assert!(Path::new(&back.worktree).join("l.txt").exists());

    // Forget: the record goes; the branch and the chat stay, unlinked.
    points(&w, &gone, 1);
    forget_task(&w.config, &gone.id).unwrap();
    assert!(load_task(&w.config, &gone.id).is_err());
    assert!(has_ref(&w.repo, &format!("refs/heads/{}", gone.branch)));
    assert!(out(&w.repo, &["for-each-ref", "refs/cortex/checkpoints/"]).is_empty());
    let chat = store::load_conversation(&w.config, &gone.conversations[0]).unwrap();
    assert_eq!(chat.code_task_id, None);
    assert!(!out(&w.repo, &["worktree", "list"]).contains("forget-me"));
}

#[test]
fn a_branch_merged_outside_the_app_is_found_at_start() {
    let Some(w) = World::new(false) else {
        return;
    };
    let repo = w.add();
    let merged = w.task(&repo, "Merged by hand");
    let fresh = w.task(&repo, "Nothing yet");
    let dir = PathBuf::from(&merged.worktree);
    w.commit(&dir, "m.txt", "m", "M");
    let tip = out(&dir, &["rev-parse", "HEAD"]);
    sh(
        &w.repo,
        &["merge", "-q", "--no-ff", "--no-edit", &merged.branch],
    );
    assert_eq!(
        reconcile(&w.config),
        vec![Reconciled {
            task_id: merged.id.clone(),
            change: Reconciliation::MergedOutside,
        }]
    );
    let task = load_task(&w.config, &merged.id).unwrap();
    let record = task.merged.clone().unwrap();
    assert_eq!(
        (record.via, record.commit.as_str()),
        (MergeVia::Elsewhere, tip.as_str())
    );
    assert_eq!(resting(&task), TaskActivity::Merged);
    // A task with no commits of its own is not "merged".
    assert!(load_task(&w.config, &fresh.id).unwrap().merged.is_none());
    // And cleaning it up deletes the branch.
    assert!(matches!(
        cleanup_task(&w.config, &merged.id, false, w.to()).unwrap(),
        Cleanup::Cleaned {
            branch_deleted: true,
            ..
        }
    ));
}

#[test]
fn equal_titles_in_two_repositories_do_not_share_a_review() {
    use crate::chat::code::{add_repo, review, ChangesMode, PickedFolders};
    let Some(mut w) = World::new(false) else {
        return;
    };
    let site = w.add();
    let other = w.repo.with_file_name("api");
    w.approved.push(other.clone().into());
    sh(&w.repo, &["clone", "-q", ".", other.to_str().unwrap()]);
    sh(&other, &["config", "user.name", "Test"]);
    sh(&other, &["config", "user.email", "test@example.invalid"]);
    let api = add_repo(
        &w.config,
        &w.approved,
        &PickedFolders::default(),
        other.to_str().unwrap(),
    )
    .unwrap();
    let first = w.task(&site, "Update prices");
    let second = w.task(&api, "Update prices");
    w.commit(Path::new(&first.worktree), "prices", "site", "Site prices");
    w.commit(Path::new(&second.worktree), "prices", "api", "API prices");
    let inspect = |t: &CodeTask| {
        review(&w.config, &t.worktree, Some(t.clone()), ChangesMode::Branch).unwrap()
    };
    let a = inspect(&first);
    let b = inspect(&second);
    assert_eq!(a.task.unwrap().repo_id, site.id);
    assert_eq!(b.task.unwrap().repo_id, api.id);
    assert!(a.diff.contains("+site") && b.diff.contains("+api"));
    assert_ne!(a.revision, b.revision);
    assert!(merge_task(
        &w.config,
        &second.id,
        MergeMethod::Merge,
        &w.no_forges(),
        a.revision.as_deref().unwrap()
    )
    .is_err());
    assert!(load_task(&w.config, &second.id).unwrap().merged.is_none());
}

#[test]
fn a_review_cannot_merge_a_later_revision() {
    let Some(w) = World::new(false) else { return };
    let task = w.task(&w.add(), "Update prices");
    let dir = Path::new(&task.worktree);
    let before = tip(dir, &task.branch).unwrap();
    w.commit(dir, "prices", "new", "Update prices");
    let err = merge_task(
        &w.config,
        &task.id,
        MergeMethod::Merge,
        &super::super::Forges::default(),
        &before,
    )
    .unwrap_err();
    assert!(err.to_string().contains("out of date"));
    assert!(load_task(&w.config, &task.id).unwrap().merged.is_none());
}

/// The branch is deleted only where the person was told, and it can be pushed to other addresses.
#[test]
fn cleanup_deletes_the_remote_branch_only_at_the_addresses_that_were_shown() {
    let Some(w) = World::new(true) else {
        return;
    };
    let task = w.task(&w.add(), "Fix the footer");
    let dir = PathBuf::from(&task.worktree);
    w.commit(&dir, "footer.html", "<footer>", "Fix the footer");
    sh(&dir, &["push", "-q", "-u", "origin", &task.branch]);
    merge_locally(&w.config, &task.id, MergeMethod::Squash).unwrap();
    sh(&w.repo, &["push", "-q", "origin", "main"]);
    let other = w.base.path().canonicalize().unwrap().join("other.git");
    let remote = w.remote.to_str().unwrap();
    sh(
        &w.repo,
        &["clone", "-q", "--bare", remote, other.to_str().unwrap()],
    );
    let at = other.to_str().unwrap();
    sh(&w.repo, &["remote", "set-url", "--push", "origin", at]);
    // Before anything is stopped or removed, the person is asked again.
    let asked = crate::chat::code::push_agreed(&w.config, &task.id, Some(w.to()), true);
    assert_eq!(String::from(asked.unwrap_err()), format!("[push-to]\n{at}"));
    let done = cleanup_task(&w.config, &task.id, false, w.to()).unwrap();
    assert!(matches!(
        done,
        Cleanup::Cleaned {
            remote_branch_deleted: false,
            ..
        }
    ));
    assert!(has_ref(&other, &format!("refs/heads/{}", task.branch)));
}
