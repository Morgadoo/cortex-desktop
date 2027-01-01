//! External integration, closure and compatibility against real repositories.

use super::*;
use crate::chat::code::{
    resting,
    testing::{out, sh, World},
    TaskActivity,
};

fn setup(remote: bool) -> (World, Repo, CodeTask) {
    let w = World::new(remote).unwrap();
    let repo = w.add();
    let task = w.task(&repo, "Outside");
    w.commit(Path::new(&task.worktree), "feature", "first\n", "feature");
    (w, repo, task)
}

fn merged(w: &World, repo: &Repo, task: &CodeTask) {
    let before = out(&w.repo, &["show-ref", "--heads"]);
    let changed = TaskRefresh::check(&w.config, repo);
    assert_eq!(changed.len(), 1);
    assert_eq!(before, out(&w.repo, &["show-ref", "--heads"]));
    let saved = load_task(&w.config, &task.id).unwrap();
    assert_eq!(resting(&saved), TaskActivity::Merged);
    let merge = saved.merged.unwrap();
    assert_eq!(merge.via, MergeVia::Elsewhere);
    assert_eq!(merge.into, "main");
    assert_ne!(merge.commit, task.base_commit);
    assert!(TaskRefresh::check(&w.config, repo).is_empty());
}

#[test]
fn fast_forward_without_origin() {
    let (w, repo, task) = setup(false);
    sh(&w.repo, &["merge", "--ff-only", &task.branch]);
    merged(&w, &repo, &task);
}

#[test]
fn merge_commit_offline() {
    let (w, repo, task) = setup(true);
    std::fs::rename(&w.remote, w.base.path().join("offline")).unwrap();
    sh(&w.repo, &["merge", "--no-ff", "--no-edit", &task.branch]);
    merged(&w, &repo, &task);
}

#[test]
fn remote_default_only_after_fetch() {
    let (w, repo, task) = setup(true);
    // Populate the bare fixture from its side so Git cannot advance the local tracking ref.
    sh(
        &w.remote,
        &[
            "--git-dir=.",
            "fetch",
            w.repo.to_str().unwrap(),
            &format!("refs/heads/{}:refs/heads/main", task.branch),
        ],
    );
    assert_eq!(
        out(&w.repo, &["rev-parse", "origin/main"]),
        task.base_commit
    );
    merged(&w, &repo, &task);
}

#[test]
fn a_changed_default_takes_precedence_over_the_registered_branch() {
    let (w, repo, task) = setup(true);
    sh(&w.repo, &["branch", "stable"]);
    sh(
        &w.repo,
        &[
            "symbolic-ref",
            "refs/remotes/origin/HEAD",
            "refs/remotes/origin/stable",
        ],
    );
    sh(&w.repo, &["merge", "--ff-only", &task.branch]);
    assert!(super::super::integration::reconcile(&w.config).is_empty());
    assert!(TaskRefresh::check(&w.config, &repo).is_empty());
    sh(&w.repo, &["branch", "-f", "stable", &task.branch]);
    let changed = TaskRefresh::check(&w.config, &repo);
    assert_eq!(changed[0].merged.as_ref().unwrap().into, "stable");
}

#[test]
fn fetch_never_follows_a_tracking_ref_into_a_local_branch() {
    let (w, repo, task) = setup(true);
    sh(
        &w.repo,
        &[
            "symbolic-ref",
            "refs/remotes/origin/main",
            &format!("refs/heads/{}", task.branch),
        ],
    );
    let before = out(&w.repo, &["show-ref", "--heads"]);
    fetch(
        &w.repo,
        repo.default_branch.as_deref().unwrap(),
        FETCH_LIMIT,
    );
    assert_eq!(before, out(&w.repo, &["show-ref", "--heads"]));
    assert!(TaskRefresh::check(&w.config, &repo).is_empty());
}

#[test]
fn squash_patch_survives_later_edits() {
    let (w, repo, task) = setup(false);
    sh(&w.repo, &["merge", "--squash", &task.branch]);
    sh(&w.repo, &["commit", "-m", "squash"]);
    w.commit(&w.repo, "feature", "first\nlater\n", "later");
    merged(&w, &repo, &task);
}

#[test]
fn rebased_commits_all_have_to_match() {
    let (w, repo, task) = setup(false);
    w.commit(Path::new(&task.worktree), "second", "two", "two");
    w.commit(&w.repo, "unrelated", "new", "advance");
    sh(&w.repo, &["branch", "other", &task.branch]);
    sh(&w.repo, &["rebase", "main", "other"]);
    sh(&w.repo, &["checkout", "main"]);
    sh(&w.repo, &["merge", "--ff-only", "other~1"]);
    assert!(TaskRefresh::check(&w.config, &repo).is_empty());
    sh(&w.repo, &["merge", "--ff-only", "other"]);
    w.commit(&w.repo, "feature", "first\nlater\n", "later");
    merged(&w, &repo, &task);
}

#[test]
fn same_paths_after_multi_commit_squash() {
    let (w, repo, task) = setup(false);
    w.commit(Path::new(&task.worktree), "feature", "second", "second");
    std::fs::write(w.repo.join("extra"), "unrelated").unwrap();
    w.commit(&w.repo, "feature", "second", "combined");
    merged(&w, &repo, &task);
}

#[test]
fn empty_and_unmerged_tasks_stay_open_and_refresh_is_throttled() {
    let (w, repo, task) = setup(false);
    let fresh = w.task(&repo, "Fresh");
    w.commit(&w.repo, "another", "another", "another");
    let refresh = TaskRefresh::default();
    let tasks = list_tasks(&w.config, None);
    assert_eq!(refresh.due(&w.config, &tasks).len(), 1);
    assert!(refresh.due(&w.config, &tasks).is_empty());
    assert!(TaskRefresh::check(&w.config, &repo).is_empty());
    for t in [task, fresh] {
        assert_eq!(
            resting(&load_task(&w.config, &t.id).unwrap()),
            TaskActivity::Idle
        );
    }
}

#[test]
fn deleted_branch_closes_until_its_work_arrives() {
    let (w, repo, task) = setup(false);
    TaskRefresh::check(&w.config, &repo);
    let tip = out(&w.repo, &["rev-parse", &task.branch]);
    sh(&w.repo, &["worktree", "remove", &task.worktree]);
    sh(&w.repo, &["branch", "-D", &task.branch]);
    let changed = TaskRefresh::check(&w.config, &repo);
    assert_eq!(resting(&changed[0]), TaskActivity::Closed);
    sh(&w.repo, &["merge", "--ff-only", &tip]);
    merged(&w, &repo, &task);
}

#[test]
fn archived_tasks_are_left_alone() {
    let (w, repo, mut task) = setup(false);
    task.state = TaskState::Archived;
    save_task(&w.config, &mut task).unwrap();
    sh(&w.repo, &["merge", "--ff-only", &task.branch]);
    assert!(TaskRefresh::check(&w.config, &repo).is_empty());
    assert_eq!(load_task(&w.config, &task.id).unwrap(), task);
    assert_eq!(resting(&task), TaskActivity::Archived);
}

#[test]
fn a_closed_pr_only_applies_to_the_work_it_reviewed() {
    let (w, repo, mut task) = setup(false);
    task.pr = Some(super::super::TaskPr {
        forge: Forge::Github,
        number: 12,
        title: task.title.clone(),
        url: String::new(),
        state: PrState::Closed,
        checks: vec![],
        ci: super::super::CiState::None,
        head: Some(out(&w.repo, &["rev-parse", &task.branch])),
        checked_at: Utc::now(),
    });
    save_task(&w.config, &mut task).unwrap();
    let changed = TaskRefresh::check(&w.config, &repo);
    assert_eq!(resting(&changed[0]), TaskActivity::Closed);
    w.commit(Path::new(&task.worktree), "feature", "revised", "revise");
    let changed = TaskRefresh::check(&w.config, &repo);
    assert_eq!(resting(&changed[0]), TaskActivity::Idle);
}

#[test]
fn a_missing_repository_does_not_close_the_task() {
    let (w, mut repo, task) = setup(false);
    repo.path = w.base.path().join("gone").to_string_lossy().into_owned();
    assert!(TaskRefresh::check(&w.config, &repo).is_empty());
    assert_eq!(load_task(&w.config, &task.id).unwrap(), task);
}

#[test]
fn old_task_and_merge_records_deserialize() {
    let (_w, _repo, task) = setup(false);
    let mut json = serde_json::to_value(task).unwrap();
    json.as_object_mut().unwrap().remove("closed");
    let old: CodeTask = serde_json::from_value(json.clone()).unwrap();
    assert!(!old.closed && old.last_tip.is_none());
    for via in ["outside", "elsewhere"] {
        json["merged"] =
            serde_json::json!({"via":via,"commit":"abc","into":"main","at":Utc::now()});
        let task: CodeTask = serde_json::from_value(json.clone()).unwrap();
        assert_eq!(task.merged.unwrap().via, MergeVia::Elsewhere);
    }
}

#[test]
#[cfg(unix)]
fn closed_pr_from_another_branch_matches_by_commit() {
    let (w, _, task) = setup(false);
    let tip = out(&w.repo, &["rev-parse", &task.branch]);
    let mut tools = w.no_forges();
    tools.gh = w
        .script(
            "gh",
            &format!(r#"echo '[{{"state":"CLOSED","headRefName":"other","headRefOid":"{tip}"}}]'"#),
        )
        .to_string_lossy()
        .into_owned();
    let heads = forge_heads(&w.repo, "https://github.com/example/project", &tools).unwrap();
    assert_eq!(heads.get(&tip), Some(&true));
}

/// The transfer is made by a program that Git starts, which must not go on by itself either.
#[test]
fn a_fetch_that_gets_no_answer_ends_with_what_it_started() {
    use std::io::Read as _;
    let w = World::new(false).unwrap();
    let quiet = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}/x.git", quiet.local_addr().unwrap());
    sh(&w.repo, &["remote", "add", "origin", &address]);
    let server = std::thread::spawn(move || {
        let (mut asked, _) = quiet.accept().unwrap();
        // All it asks, until the other side is gone.
        let mut said = Vec::new();
        let _ = asked.read_to_end(&mut said);
        said
    });
    let start = Instant::now();
    fetch(&w.repo, "main", Duration::from_secs(2));
    assert!(start.elapsed() < Duration::from_secs(20));
    assert!(server.join().unwrap().starts_with(b"GET /x.git/info/refs"));
    // One that answers is left to finish.
    assert!(run_within(&mut Command::new("true"), Duration::from_secs(20)).is_ok());
}

/// Turned on while one forge was asked: the next one is not.
#[test]
#[cfg(unix)]
fn no_forge_is_asked_once_private_is_on() {
    let (w, _, _) = setup(false);
    let remote = "https://git.example.org/me/app";
    let asked = |name: &str, then: &str| {
        let log = w.base.path().join("asked.log");
        let body = format!("echo {name} >> '{}'\n{then}\nexit 1", log.display());
        w.script(name, &body).to_string_lossy().into_owned()
    };
    let on = w.base.path().join("on.json");
    let place = w.config.join("chat/providers.json");
    crate::chat::egress::set_private(&w.config, true);
    std::fs::rename(&place, &on).unwrap();
    crate::chat::egress::set_private(&w.config, false);
    let switch = format!("cp '{}' '{}'", on.display(), place.display());
    let forges = |gh: &str| Forges {
        gh: asked("gh", gh),
        glab: asked("glab", ""),
        ..Forges::by_itself(&w.config, remote)
    };
    let log = || {
        let log = w.base.path().join("asked.log");
        let said = std::fs::read_to_string(&log).unwrap_or_default();
        let _ = std::fs::remove_file(log);
        said
    };
    forge_heads(&w.repo, remote, &forges(""));
    assert_eq!(log(), "gh\nglab\n");
    forge_heads(&w.repo, remote, &forges(&switch));
    assert_eq!(log(), "gh\n");
    forge_heads(&w.repo, remote, &forges(""));
    assert_eq!(log(), "");
}
