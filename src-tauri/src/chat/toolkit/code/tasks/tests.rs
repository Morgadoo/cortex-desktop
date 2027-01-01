//! Repositories and code tasks against real, temporary git repositories.

use super::*;
use crate::chat::code::{admitted, changes, Lost};
use crate::tools::session_scope::RootOrigin;
use std::process::Command;

/// Git in `dir` with an identity, so commits work anywhere; asserts it succeeded.
pub(in crate::chat::toolkit::code) fn sh(dir: &Path, args: &[&str]) {
    let status = cortex_machines::task_shell::host_git_at(dir)
        .args(args)
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@t")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@t")
        .status()
        .unwrap();
    assert!(status.success(), "git {args:?}");
}

/// The output of git in `dir`, trimmed.
fn out(dir: &Path, args: &[&str]) -> String {
    let o = cortex_machines::task_shell::host_git_at(dir)
        .args(args)
        .output()
        .unwrap();
    String::from_utf8_lossy(&o.stdout).trim().to_string()
}

/// A temporary place with a repository `app` (one commit on `main`), the app's config folder and
/// its `worktrees` folder, and the repository approved for Code work.
pub(in crate::chat::toolkit::code) struct World {
    pub(in crate::chat::toolkit::code) base: tempfile::TempDir,
    pub(in crate::chat::toolkit::code) repo: PathBuf,
    pub(in crate::chat::toolkit::code) config: PathBuf,
    pub(in crate::chat::toolkit::code) worktrees: PathBuf,
    pub(in crate::chat::toolkit::code) approved: Vec<AllowedFolder>,
}

impl World {
    pub(in crate::chat::toolkit::code) fn new() -> Option<Self> {
        Command::new("git").arg("--version").output().ok()?;
        let base = tempfile::tempdir().unwrap();
        let root = base.path().canonicalize().unwrap();
        let repo = root.join("projects").join("app");
        std::fs::create_dir_all(&repo).unwrap();
        sh(&repo, &["init", "-q", "-b", "main"]);
        std::fs::write(repo.join("a.txt"), "a").unwrap();
        sh(&repo, &["add", "."]);
        sh(&repo, &["commit", "-qm", "first"]);
        let config = root.join("config");
        let worktrees = root.join("local-data").join("worktrees");
        std::fs::create_dir_all(&config).unwrap();
        Some(Self {
            base,
            approved: vec![repo.clone().into()],
            repo,
            config,
            worktrees,
        })
    }

    pub(in crate::chat::toolkit::code) fn add(&self) -> Repo {
        add_repo(
            &self.config,
            &self.approved,
            &PickedFolders::default(),
            self.repo.to_str().unwrap(),
        )
        .unwrap()
    }

    pub(in crate::chat::toolkit::code) fn task(&self, repo: &Repo, title: &str) -> CodeTask {
        create_task(
            &self.config,
            &self.worktrees,
            &self.approved,
            &repo.id,
            title,
        )
        .unwrap()
    }
}

#[test]
fn nested_task_leaves_outer_branches_and_worktrees_unchanged() {
    let Some(w) = World::new() else { return };
    let outer = w.base.path();
    sh(outer, &["init", "-q", "-b", "outer"]);
    sh(outer, &["commit", "--allow-empty", "-qm", "outer"]);
    let snapshot = || {
        (
            out(outer, &["branch", "--list"]),
            out(outer, &["worktree", "list", "--porcelain"]),
        )
    };
    let before = snapshot();
    assert!(before.0.contains("outer") && before.1.contains("refs/heads/outer"));
    let task = w.task(&w.add(), "nested");
    assert!(out(&w.repo, &["worktree", "list", "--porcelain"]).contains(&task.branch));
    assert_eq!(snapshot(), before);

    // The former leak: a plain directory still has a repository above it.
    let plain = w.repo.parent().unwrap();
    assert!(crate::chat::code::create_worktree(plain, &w.worktrees, "x", "HEAD").is_err());
    assert_eq!(snapshot(), before);
}

#[test]
fn activity_prefers_a_linked_repository_over_a_folder_match() {
    let Some(w) = World::new() else {
        return;
    };
    let repo = w.add();
    let projects: Vec<store::Project> = serde_json::from_value(serde_json::json!([
        {"id":"folder", "name":"Folder", "sources":[
            {"kind":"folder", "target":repo.path, "added":Utc::now()}
        ]},
        {"id":"linked", "name":"Linked", "repoIds":["other", repo.id]}
    ]))
    .unwrap();
    assert_eq!(
        repo_project(&projects[..1], &repo).as_deref(),
        Some("folder")
    );
    store::save_projects(&w.config, &projects).unwrap();
    w.task(&repo, "Change");
    cortex_store::activity_days::change(&w.config, |h| {
        assert_eq!(h.events[0].project.as_deref(), Some("linked"));
        ((), false)
    })
    .unwrap();
}

#[test]
fn activity_days_deduplicates_merge_notifications_and_ignores_cleanup() {
    let Some(w) = World::new() else {
        return;
    };
    let mut t = w.task(&w.add(), "Change");
    let before = t.clone();
    t.merged = Some(super::super::Merged {
        at: Utc::now(),
        via: super::super::MergeVia::Local,
        commit: "tip".into(),
        result: Some("result".into()),
        into: "main".into(),
    });
    save_task(&w.config, &mut t).unwrap();
    record_activity(&w.config, Some(&before), &t);
    t.state = TaskState::Archived;
    save_task(&w.config, &mut t).unwrap();
    cortex_store::activity_days::change(&w.config, |h| {
        assert_eq!(h.events.len(), 2);
        assert!(matches!(
            h.events[1].source,
            cortex_store::activity_days::Source::Merge { .. }
        ));
        ((), false)
    })
    .unwrap();
}

#[test]
fn a_repository_is_added_once_with_what_git_says() {
    let Some(w) = World::new() else {
        return;
    };
    let with_password = format!("https://ana:secret@example.com/{}", "ana/app.git");
    sh(&w.repo, &["remote", "add", "origin", &with_password]);
    let repo = w.add();
    assert_eq!(repo.name, "app");
    assert_eq!(Path::new(&repo.path), w.repo);
    assert_eq!(repo.default_branch.as_deref(), Some("main"));
    assert_eq!(
        repo.remote.as_deref(),
        Some("https://example.com/ana/app.git"),
        "no password kept"
    );
    // Again, or from a folder inside it: the same record.
    let inner = w.repo.join("src");
    std::fs::create_dir_all(&inner).unwrap();
    assert_eq!(w.add(), repo);
    let from_inside = add_repo(
        &w.config,
        &w.approved,
        &PickedFolders::default(),
        inner.to_str().unwrap(),
    )
    .unwrap();
    assert_eq!(from_inside, repo);
    assert_eq!(list_repos(&w.config).len(), 1);
    assert!(!repo.skip_dependencies);
    set_dependencies(&w.config, &repo.id, false).unwrap();
    assert!(find_repo(&w.config, &repo.id).unwrap().skip_dependencies);
    std::fs::create_dir(w.repo.join("node_modules")).unwrap();
    std::fs::write(w.repo.join(".gitignore"), "node_modules/\n").unwrap();
    let task = w.task(&repo, "no dependencies");
    assert!(!Path::new(&task.worktree).join("node_modules").exists());
    assert_eq!(
        task_repository(&w.config, Path::new(&task.worktree)),
        Some((w.repo.clone(), task.branch, task.base_commit))
    );
}

#[test]
fn only_approved_or_picked_main_checkouts_are_added() {
    let Some(w) = World::new() else {
        return;
    };
    let none = PickedFolders::default();
    let repo = w.repo.to_str().unwrap();
    // Never approved, never picked.
    assert!(add_repo(&w.config, &[], &none, repo).is_err());
    // Picked in this run: accepted without an earlier approval.
    let chosen = PickedFolders::default();
    chosen.remember(repo);
    assert!(add_repo(&w.config, &[], &chosen, repo).is_ok());
    // Approved but no repository.
    let plain = w.base.path().join("plain");
    std::fs::create_dir_all(&plain).unwrap();
    assert!(add_repo(
        &w.config,
        &[plain.clone().into()],
        &none,
        plain.to_str().unwrap()
    )
    .is_err());
    // Approving a parent alone does not select a linked checkout.
    let tree = w.base.path().join("by-hand");
    sh(&w.repo, &["worktree", "add", "-q", tree.to_str().unwrap()]);
    let wide = [w.base.path().into()];
    assert!(add_repo(&w.config, &wide, &none, tree.to_str().unwrap()).is_err());
    assert_eq!(list_repos(&w.config).len(), 1);
    let approved = [tree.clone().into()];
    sh(
        &w.repo,
        &[
            "symbolic-ref",
            "refs/remotes/origin/HEAD",
            "refs/remotes/origin/main",
        ],
    );
    let linked = add_repo(&w.config, &approved, &none, tree.to_str().unwrap()).unwrap();
    let task = create_task(
        &w.config,
        &w.worktrees,
        &approved,
        &linked.id,
        "Check linked",
    )
    .unwrap();
    assert_eq!(task.base_branch.as_deref(), Some("by-hand"));
    assert!(admitted(&approved, repo).is_none());
    assert_eq!(
        admitted(&approved, &task.worktree),
        Some(RootOrigin::Worktree)
    );
    assert!(Path::new(&task.worktree).join(".git").is_file());
    let tree = Path::new(&task.worktree);
    let (root, branch, base) = task_repository(&w.config, tree).unwrap();
    assert_eq!(root, w.repo);
    cortex_machines::task_shell::Linked::prepare(&root, tree, &branch, &base, &w.config).unwrap();
}

/// Report 08's promise for parallel work: two tasks in one repository never cross files.
#[test]
fn two_tasks_in_one_repository_have_their_own_branch_and_folder() {
    let Some(w) = World::new() else {
        return;
    };
    let repo = w.add();
    let head = out(&w.repo, &["rev-parse", "HEAD"]);
    let login = w.task(&repo, "Add a login page");
    let footer = w.task(&repo, "Fix the footer");
    assert_eq!(login.branch, "cortex/add-a-login-page");
    assert_eq!(footer.branch, "cortex/fix-the-footer");
    assert_ne!(login.worktree, footer.worktree);
    for task in [&login, &footer] {
        assert_eq!(task.base_commit, head);
        assert_eq!(task.base_branch.as_deref(), Some("main"));
        assert_eq!(task.state, TaskState::Active);
        assert_eq!(
            out(
                Path::new(&task.worktree),
                &["rev-parse", "--abbrev-ref", "HEAD"]
            ),
            task.branch
        );
        // Its chat exists, works in the worktree and points back at the task.
        let chat = store::load_conversation(&w.config, &task.conversations[0]).unwrap();
        assert_eq!(chat.workdir.as_deref(), Some(task.worktree.as_str()));
        assert_eq!(chat.code_task_id.as_deref(), Some(task.id.as_str()));
        assert_eq!(chat.title, task.title);
        assert_eq!(
            admitted(&w.approved, &task.worktree),
            Some(RootOrigin::Worktree)
        );
    }
    // A change in one task's folder is in no other folder.
    std::fs::write(Path::new(&login.worktree).join("login.html"), "<form>").unwrap();
    assert!(!Path::new(&footer.worktree).join("login.html").exists());
    assert!(!w.repo.join("login.html").exists());
    assert!(changes(&footer.worktree).unwrap().files.is_empty());
    assert_eq!(changes(&login.worktree).unwrap().files.len(), 1);
    let listed = list_tasks(&w.config, Some(&repo.id));
    assert_eq!(listed.len(), 2);
    assert_eq!(load_task(&w.config, &login.id).unwrap(), login);
}

/// A save puts a copy beside the record for a moment, and a crash can leave it there.
#[test]
fn a_task_that_is_being_saved_is_listed_once() {
    let Some(w) = World::new() else {
        return;
    };
    let repo = w.add();
    let task = w.task(&repo, "Add a login page");
    let path = task_path(&w.config, &repo.id, &task.id).unwrap();
    for copy in ["json.tmp", "tmp"] {
        std::fs::copy(&path, path.with_extension(copy)).unwrap();
    }
    let listed = list_tasks(&w.config, None);
    assert_eq!(listed, [task]);
}

#[test]
fn task_worktrees_live_in_the_app_folder() {
    let Some(w) = World::new() else {
        return;
    };
    let repo = w.add();
    let projects = w.repo.parent().unwrap();
    let before: Vec<_> = std::fs::read_dir(projects).unwrap().collect();
    let task = w.task(&repo, "Tidy up");
    let tree = Path::new(&task.worktree);
    assert!(tree.starts_with(&w.worktrees), "{}", task.worktree);
    assert_eq!(tree.file_name().unwrap(), "tidy-up");
    assert!(tree
        .parent()
        .unwrap()
        .file_name()
        .unwrap()
        .to_string_lossy()
        .starts_with("app-"));
    // Nothing new inside the repository or beside it.
    assert!(!tree.starts_with(&w.repo));
    assert_eq!(std::fs::read_dir(projects).unwrap().count(), before.len());
    assert_eq!(out(&w.repo, &["status", "--porcelain"]), "");
}

#[test]
fn a_task_is_not_created_in_a_repository_no_longer_approved() {
    let Some(w) = World::new() else {
        return;
    };
    let repo = w.add();
    let made = create_task(&w.config, &w.worktrees, &[], &repo.id, "Sneak in");
    assert!(matches!(made, Err(ChatError::Invalid(_))));
    assert!(!w.worktrees.exists());
    assert_eq!(out(&w.repo, &["branch", "--list", "cortex/*"]), "");
    assert!(list_tasks(&w.config, None).is_empty());
    assert!(create_task(&w.config, &w.worktrees, &w.approved, &repo.id, "  ").is_err());
}

#[test]
fn archiving_keeps_the_branch_and_restoring_brings_the_work_back() {
    let Some(w) = World::new() else {
        return;
    };
    let repo = w.add();
    let task = w.task(&repo, "Feature");
    let tree = PathBuf::from(&task.worktree);
    std::fs::write(tree.join("feature.txt"), "done").unwrap();
    sh(&tree, &["add", "."]);
    sh(&tree, &["commit", "-qm", "the feature"]);
    let tip = out(&tree, &["rev-parse", "HEAD"]);
    std::fs::write(tree.join("a.txt"), "edited").unwrap();
    std::fs::write(tree.join("draft.txt"), "half done").unwrap();
    // Unsaved work: nothing happens until the user confirms.
    assert_eq!(
        archive_task(&w.config, &task.id, false).unwrap(),
        Removal::AtRisk {
            uncommitted: 2,
            unpushed: 1,
            branch: task.branch.clone(),
            loose: 0,
            lost: Lost::default(),
        }
    );
    assert!(tree.join("draft.txt").exists());
    assert_eq!(
        load_task(&w.config, &task.id).unwrap().state,
        TaskState::Active
    );
    let Removal::Removed {
        snapshot: Some(snapshot),
        ..
    } = archive_task(&w.config, &task.id, true).unwrap()
    else {
        panic!("archived with a snapshot");
    };
    assert!(!tree.exists());
    assert_eq!(
        out(&w.repo, &["rev-parse", "refs/heads/cortex/feature"]),
        tip
    );
    let archived = load_task(&w.config, &task.id).unwrap();
    assert_eq!(archived.state, TaskState::Archived);
    assert_eq!(archived.snapshot.as_deref(), Some(snapshot.as_str()));
    assert!(
        archive_task(&w.config, &task.id, true).is_err(),
        "only once"
    );

    let restored = restore_task(&w.config, &w.worktrees, &w.approved, &task.id).unwrap();
    assert_eq!(restored.state, TaskState::Active);
    assert_eq!(restored.snapshot, None);
    assert_eq!(Path::new(&restored.worktree), tree);
    assert_eq!(out(&tree, &["rev-parse", "HEAD"]), tip);
    assert_eq!(
        std::fs::read_to_string(tree.join("feature.txt")).unwrap(),
        "done"
    );
    assert_eq!(
        std::fs::read_to_string(tree.join("a.txt")).unwrap(),
        "edited"
    );
    assert_eq!(
        std::fs::read_to_string(tree.join("draft.txt")).unwrap(),
        "half done"
    );
    // Uncommitted again, as they were: one edit, one new file.
    assert_eq!(out(&tree, &["diff", "--name-only"]), "a.txt");
    assert_eq!(
        out(&tree, &["diff", "--cached", "--name-only"]),
        "",
        "nothing staged"
    );
    assert_eq!(
        out(&tree, &["ls-files", "--others", "--exclude-standard"]),
        "draft.txt"
    );
    let chat = store::load_conversation(&w.config, &task.conversations[0]).unwrap();
    assert_eq!(chat.workdir.as_deref(), Some(restored.worktree.as_str()));
    assert_eq!(
        admitted(&w.approved, &restored.worktree),
        Some(RootOrigin::Worktree)
    );
    assert!(
        restore_task(&w.config, &w.worktrees, &w.approved, &task.id).is_err(),
        "only archived ones"
    );
}

#[test]
fn a_worktree_deleted_by_hand_archives_and_a_deleted_branch_does_not_restore() {
    let Some(w) = World::new() else {
        return;
    };
    let repo = w.add();
    let gone = w.task(&repo, "Gone");
    std::fs::remove_dir_all(&gone.worktree).unwrap();
    assert_eq!(
        archive_task(&w.config, &gone.id, false).unwrap(),
        Removal::Removed {
            snapshot: None,
            kept: None
        }
    );
    let listed = out(&w.repo, &["worktree", "list", "--porcelain"]);
    assert!(!listed.contains("gone"), "{listed}");
    // Its branch deleted by hand too: nothing to restore from.
    sh(&w.repo, &["branch", "-D", "cortex/gone"]);
    let restored = restore_task(&w.config, &w.worktrees, &w.approved, &gone.id);
    assert!(matches!(restored, Err(ChatError::Invalid(m)) if m.contains("cortex/gone")));
    assert_eq!(
        load_task(&w.config, &gone.id).unwrap().state,
        TaskState::Archived
    );
    assert!(!Path::new(&gone.worktree).exists());
}

/// The build of an archived task goes, that of an active one stays.
#[test]
fn what_an_archived_task_built_is_deleted() {
    let Some(w) = World::new() else {
        return;
    };
    let repo = w.add();
    let (done, active) = (w.task(&repo, "Done"), w.task(&repo, "Active"));
    let cache = w.base.path().join("cache");
    // Where a command of the task has its `target`, seen from outside the sandbox.
    let built_in = |key: &str, task: &CodeTask| {
        let env = cortex_machines::task_shell::environment(Path::new(&task.worktree));
        let target = env.iter().find(|(name, _)| name == "CARGO_TARGET_DIR");
        let inside = Path::new(&target.unwrap().1).strip_prefix("/").unwrap();
        let inside = inside.strip_prefix("cache").unwrap();
        ["container", "bubblewrap"].map(|isolation| {
            let project = cache.join("task-shell/projects").join(key);
            project.join(isolation).join(inside)
        })
    };
    let built = |task: &CodeTask| built_in("0123", task);
    // Another project, with a folder of the same last two names.
    let other = built_in("4567", &done);
    let all = |task: &CodeTask, there: bool| built(task).iter().all(|at| at.exists() == there);
    let forget = || crate::tools::connectors::bash::remove_built(&cache, &w.config);
    forget();
    for at in [built(&done), built(&active), other.clone()].concat() {
        std::fs::create_dir_all(at.join("debug")).unwrap();
    }
    let says = |key: &str, path: &str| {
        std::fs::write(
            cache.join("task-shell/projects").join(key).join("folder"),
            path,
        )
        .unwrap();
    };
    says("0123", &repo.path);
    says("4567", "/elsewhere/app");
    forget();
    assert!(all(&done, true) && all(&active, true));
    archive_task(&w.config, &done.id, true).unwrap();
    // A repository can be added by a linked worktree of it: the caches name its main checkout.
    let linked = w.base.path().canonicalize().unwrap().join("linked");
    let to = linked.to_str().unwrap();
    sh(&w.repo, &["worktree", "add", "-q", "--detach", to]);
    let mut repos = list_repos(&w.config);
    repos[0].path = to.into();
    let file = store::chat_dir(&w.config).join("repos.json");
    let as_added = std::fs::read(&file).unwrap();
    store::write_json(&file, &repos).unwrap();
    let (_, gone) = super::super::task_folders(&w.config, Path::new(&repo.path));
    assert_eq!(gone, [Path::new(&done.worktree)]);
    std::fs::write(&file, as_added).unwrap();
    // Also when the repository is not there any more.
    std::fs::rename(&w.repo, w.base.path().join("moved")).unwrap();
    forget();
    assert!(all(&done, false) && all(&active, true));
    assert!(other.iter().all(|at| at.exists()));
}

#[test]
fn a_repository_with_active_tasks_is_not_removed() {
    let Some(w) = World::new() else {
        return;
    };
    let repo = w.add();
    let one = w.task(&repo, "One");
    let two = w.task(&repo, "Two");
    let refused = remove_repo(&w.config, &repo.id);
    assert!(matches!(refused, Err(ChatError::Invalid(m)) if m.contains("2 active tasks")));
    assert_eq!(list_repos(&w.config).len(), 1);
    for task in [&one, &two] {
        archive_task(&w.config, &task.id, true).unwrap();
    }
    let files_before = out(&w.repo, &["ls-files"]);
    remove_repo(&w.config, &repo.id).unwrap();
    assert!(list_repos(&w.config).is_empty());
    assert!(list_tasks(&w.config, None).is_empty());
    // The repository is as it was, archived branches included.
    assert_eq!(out(&w.repo, &["ls-files"]), files_before);
    assert_eq!(out(&w.repo, &["status", "--porcelain"]), "");
    assert_eq!(
        out(
            &w.repo,
            &["branch", "--list", "cortex/*", "--format=%(refname:short)"]
        ),
        "cortex/one\ncortex/two"
    );
    // The task's chat stays, as an ordinary Code chat.
    let chat = store::load_conversation(&w.config, &one.conversations[0]).unwrap();
    assert!(task_of(&w.config, &chat).is_none());
}

#[test]
fn a_chat_in_a_task_worktree_joins_that_task() {
    let Some(w) = World::new() else {
        return;
    };
    let repo = w.add();
    let task = w.task(&repo, "Shared");
    let mut second = Conversation::new("second".into(), None, None);
    super::super::set_workdir(&w.config, &mut second, Some(&task.worktree));
    assert_eq!(second.code_task_id.as_deref(), Some(task.id.as_str()));
    let joined = load_task(&w.config, &task.id).unwrap();
    assert_eq!(
        joined.conversations,
        [task.conversations[0].clone(), "second".into()]
    );
    assert_eq!(list_tasks(&w.config, None).len(), 1);
}

#[test]
fn without_credentials_keeps_everything_but_the_user_and_password() {
    assert_eq!(
        without_credentials("https://u:p@github.com/a/b.git"),
        "https://github.com/a/b.git"
    );
    assert_eq!(
        without_credentials("git@github.com:a/b.git"),
        "github.com:a/b.git"
    );
    assert_eq!(without_credentials("ssh://git@host/a@b"), "ssh://host/a@b");
    // A folder has no user name.
    for path in ["/srv/me@here/a:b", "me@here/a:b", "./me@here:a", "me@here"] {
        assert_eq!(without_credentials(path), path);
    }
    // The host ends here for Git, so the rest is no user name.
    for url in [
        "https://h.invalid?@github.com/a",
        "https://h.invalid#@github.com/a",
    ] {
        assert_eq!(without_credentials(url), url);
    }
}

/// Private asks with the address without its user name, and that changes no answer.
#[test]
fn a_user_name_does_not_say_whether_an_address_is_this_computer() {
    use crate::chat::egress::on_this_computer;
    for host in ["localhost", "127.0.0.1", "h.invalid", "10.0.0.1"] {
        for url in [
            format!("me@{host}:a/b"),
            format!("me@{host}:22/a"),
            format!("ssh://me@{host}/a"),
        ] {
            let without = without_credentials(&url);
            assert!(!without.contains('@'));
            assert_eq!(on_this_computer(&without), on_this_computer(&url), "{url}");
        }
    }
}
