use super::*;

#[test]
fn pull_request_status_and_checks() {
    let gh = r#"{"number":42,"title":"Use two","url":"https://github.com/me/app/pull/42","state":"OPEN","isDraft":false,"reviewDecision":"CHANGES_REQUESTED","statusCheckRollup":[
        {"__typename":"CheckRun","name":"test","status":"COMPLETED","conclusion":"SUCCESS","detailsUrl":"https://x/1"},
        {"__typename":"CheckRun","name":"lint","status":"COMPLETED","conclusion":"FAILURE","detailsUrl":"https://x/2"},
        {"__typename":"CheckRun","name":"build","status":"IN_PROGRESS","conclusion":""},
        {"__typename":"StatusContext","context":"ci/legacy","state":"PENDING","targetUrl":"https://x/3"}]}"#;
    let pr = parse_gh_pr(gh).unwrap();
    assert_eq!(
        (pr.number, pr.state.as_str(), pr.review.as_str()),
        (42, "open", "changes requested")
    );
    let states: Vec<(&str, CheckState)> = pr
        .checks
        .iter()
        .map(|c| (c.name.as_str(), c.state))
        .collect();
    assert_eq!(
        states,
        [
            ("test", CheckState::Passed),
            ("lint", CheckState::Failed),
            ("build", CheckState::Running),
            ("ci/legacy", CheckState::Pending)
        ]
    );
    let as_json: Vec<String> = pr
        .checks
        .iter()
        .map(|c| {
            serde_json::to_value(c.state)
                .unwrap()
                .as_str()
                .unwrap()
                .to_string()
        })
        .collect();
    assert_eq!(
        as_json,
        ["passed", "failed", "running", "pending"],
        "the strings the panel reads"
    );
    let mr = parse_glab_mr(r#"{"iid":7,"title":"T","web_url":"https://gitlab.com/me/app/-/merge_requests/7","state":"merged","head_pipeline":{"status":"success","web_url":"https://gl/p"}}"#).unwrap();
    assert_eq!(
        (mr.number, mr.state.as_str(), mr.checks[0].state),
        (7, "merged", CheckState::Passed)
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let dir = tempfile::tempdir().unwrap();
        let fake = dir.path().join("gh");
        std::fs::write(&fake, format!("#!/bin/sh\ncat <<'EOF'\n{gh}\nEOF\n")).unwrap();
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
        // Running a script the test has just written can fail with "Text file busy" while another
        // test thread is between fork and exec with the write handle inherited; retry briefly.
        let got = (0..50)
            .find_map(|_| {
                pr_status_with(
                    dir.path().to_str().unwrap(),
                    fake.to_str().unwrap(),
                    "/nonexistent/glab",
                )
                .or_else(|| {
                    std::thread::sleep(std::time::Duration::from_millis(20));
                    None
                })
            })
            .expect("the fake gh runs");
        assert_eq!(got.checks.len(), 4);
        assert!(pr_status_with(
            dir.path().to_str().unwrap(),
            "/nonexistent/gh",
            "/nonexistent/glab"
        )
        .is_none());
    }
}

#[test]
fn lists_and_reads_files_inside_the_folder_only() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("src")).unwrap();
    std::fs::create_dir_all(dir.path().join("node_modules/x")).unwrap();
    crate::chat::at_rest::write(dir.path().join("src/main.rs"), "fn main() {}").unwrap();
    crate::chat::at_rest::write(dir.path().join("node_modules/x/i.js"), "x").unwrap();
    let root = dir.path().to_str().unwrap();
    let (list, truncated) = files(root);
    assert!(list.contains(&"src/main.rs".to_string()) && !truncated);
    assert!(!list.iter().any(|f| f.starts_with("node_modules")));
    assert_eq!(read_file(root, "src/main.rs").unwrap(), "fn main() {}");
    assert!(read_file(root, "../../etc/passwd").is_err());
}

fn sh(dir: &Path, args: &[&str]) {
    let ok = cortex_machines::task_shell::host_git_at(dir)
        .args(args)
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@t")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@t")
        .status()
        .unwrap();
    assert!(ok.success());
}

#[test]
fn checkout_branches_without_main() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    sh(dir, &["init", "-q", "-b", "master"]);
    sh(dir, &["commit", "-q", "--allow-empty", "-m", "seed"]);
    assert_eq!(checkout_branches(dir).1.as_deref(), Some("master"));
    sh(dir, &["checkout", "-qb", "topic"]);
    assert_eq!(checkout_branches(dir).1.as_deref(), Some("topic"));
    sh(dir, &["checkout", "-q", "--detach"]);
    assert_eq!(checkout_branches(dir), (None, Some("master".into())));
    let text = prompt(dir.to_str().unwrap());
    assert!(text.contains("detached HEAD, base/default branch `master`"));
    assert!(text.contains("Do not assume `main` exists"));
    sh(dir, &["checkout", "-q", "topic"]);
    sh(
        dir,
        &[
            "symbolic-ref",
            "refs/remotes/origin/HEAD",
            "refs/remotes/origin/stable",
        ],
    );
    assert_eq!(
        checkout_branches(dir),
        (Some("topic".into()), Some("stable".into()))
    );
}

#[test]
fn reads_repository_state_and_changes() {
    if Command::new("git").arg("--version").output().is_err() {
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    sh(dir, &["init", "-q", "-b", "main"]);
    crate::chat::at_rest::write(dir.join("a.txt"), "one\ntwo\n").unwrap();
    crate::chat::at_rest::write(dir.join("AGENTS.md"), "Run `make test` before finishing.")
        .unwrap();
    sh(dir, &["add", "."]);
    sh(dir, &["commit", "-q", "-m", "first"]);
    crate::chat::at_rest::write(dir.join("a.txt"), "one\nTWO\nthree\n").unwrap();
    crate::chat::at_rest::write(dir.join("new.txt"), "x\ny\n").unwrap();

    let text = prompt(dir.to_str().unwrap());
    assert!(text.contains("on branch `main`"));
    assert!(text.contains(" M a.txt"));
    assert!(text.contains("first"));
    assert!(text.contains("Run `make test`"));

    let c = changes(dir.to_str().unwrap()).unwrap();
    assert!(c.git);
    assert_eq!(c.branch.as_deref(), Some("main"));
    assert_eq!(
        c.files,
        vec![
            ChangedFile {
                path: "a.txt".into(),
                status: "modified".into(),
                additions: 2,
                deletions: 1,
                from: None,
                submodule: false,
            },
            ChangedFile {
                path: "new.txt".into(),
                status: "untracked".into(),
                additions: 2,
                deletions: 0,
                from: None,
                submodule: false,
            },
        ]
    );
    assert!(c.diff.contains("+TWO"));

    // Committing takes everything, untracked files included.
    sh(dir, &["config", "user.name", "t"]);
    sh(dir, &["config", "user.email", "t@t"]);
    let line = commit(dir.to_str().unwrap(), "Simplify totals").unwrap();
    assert!(line.ends_with("Simplify totals"), "{line}");
    assert!(changes(dir.to_str().unwrap()).unwrap().files.is_empty());
    assert!(commit(dir.to_str().unwrap(), "  ").is_err());

    let plain = tempfile::tempdir().unwrap();
    assert!(!changes(plain.path().to_str().unwrap()).unwrap().git);
    assert!(commit(plain.path().to_str().unwrap(), "x").is_err());
    assert!(!prompt(plain.path().to_str().unwrap()).contains("Git:"));
}

/// U2-13: the review shows a new file's whole content, a deleted file's, and where a renamed
/// file came from.
#[test]
fn new_deleted_and_renamed_files_are_shown_whole() {
    if Command::new("git").arg("--version").output().is_err() {
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    sh(dir, &["init", "-q", "-b", "main"]);
    std::fs::write(dir.join("gone.py"), "def old():\n    pass\n").unwrap();
    std::fs::write(dir.join("calc.py"), "def soma(a, b):\n    return a + b\n").unwrap();
    sh(dir, &["add", "."]);
    sh(dir, &["commit", "-q", "-m", "first"]);
    std::fs::remove_file(dir.join("gone.py")).unwrap();
    sh(dir, &["mv", "calc.py", "maths.py"]);
    std::fs::write(
        dir.join("test_calc.py"),
        "import unittest\nclass T(unittest.TestCase):\n    pass\n",
    )
    .unwrap();

    let c = changes(dir.to_str().unwrap()).unwrap();
    let file = |p: &str| c.files.iter().find(|f| f.path == p).unwrap();
    assert_eq!(file("test_calc.py").status, "untracked");
    assert_eq!(file("gone.py").status, "deleted");
    let moved = file("maths.py");
    assert_eq!(
        (moved.status.as_str(), moved.from.as_deref()),
        ("renamed", Some("calc.py"))
    );
    // The new file, whole, under its own header, as the page splits the diff.
    assert!(
        c.diff.contains("diff --git a/test_calc.py b/test_calc.py"),
        "{}",
        c.diff
    );
    for line in [
        "+import unittest",
        "+class T(unittest.TestCase):",
        "+    pass",
    ] {
        assert!(c.diff.contains(line), "{line} in {}", c.diff);
    }
    assert!(c.diff.contains("-def old():"));
    assert!(c.diff.contains("rename from calc.py"));
}

#[test]
fn reads_github_remotes() {
    assert_eq!(
        github_repo("https://github.com/acme/app.git").as_deref(),
        Some("acme/app")
    );
    assert_eq!(
        github_repo("git@github.com:acme/app.git").as_deref(),
        Some("acme/app")
    );
    assert_eq!(
        github_repo("ssh://git@github.com/acme/app").as_deref(),
        Some("acme/app")
    );
    assert_eq!(github_repo("https://gitlab.com/acme/app.git"), None);
    assert_eq!(
        branch_name("Simplify totals: use sum()!"),
        "ai/simplify-totals-use-sum"
    );
}

#[test]
fn finds_the_pull_request_page_on_other_hosts() {
    assert_eq!(
        remote_location("git@gitlab.com:group/sub/app.git"),
        Some(("gitlab.com".into(), "group/sub/app".into()))
    );
    assert_eq!(
        remote_location("ssh://git@git.example.org:2222/team/app.git"),
        Some(("git.example.org".into(), "team/app".into()))
    );
    assert_eq!(
        remote_location("https://user@bitbucket.org/team/app.git"),
        Some(("bitbucket.org".into(), "team/app".into()))
    );
    assert_eq!(remote_location("/srv/git/app.git"), None);
    assert_eq!(
        compare_page("git@github.com:acme/app.git", "main", "ai/x").as_deref(),
        Some("https://github.com/acme/app/compare/main...ai/x?expand=1")
    );
    assert_eq!(
        compare_page("https://gitlab.example.com/group/app.git", "main", "ai/x").as_deref(),
        Some("https://gitlab.example.com/group/app/-/merge_requests/new?merge_request%5Bsource_branch%5D=ai/x&merge_request%5Btarget_branch%5D=main")
    );
    assert_eq!(
        compare_page("git@bitbucket.org:team/app.git", "main", "ai/x").as_deref(),
        Some("https://bitbucket.org/team/app/pull-requests/new?source=ai/x&dest=main")
    );
    assert_eq!(
        compare_page("https://codeberg.org/me/app.git", "main", "ai/x").as_deref(),
        Some("https://codeberg.org/me/app/compare/main...ai/x")
    );
    assert_eq!(
        compare_page("https://git.example.org/me/app.git", "main", "ai/x"),
        None
    );
    let gitea = "remote: \nremote: Create a new pull request for 'ai/x':\nremote:   https://git.example.org/me/app/compare/main...ai/x\nremote: \nTo git.example.org:me/app.git";
    assert_eq!(
        link_from_push(gitea).as_deref(),
        Some("https://git.example.org/me/app/compare/main...ai/x")
    );
    assert_eq!(
        link_from_push("To /srv/git/app.git\n * [new branch] ai/x -> ai/x"),
        None
    );
}

#[test]
fn pushes_a_new_branch_for_a_pull_request() {
    if Command::new("git").arg("--version").output().is_err() {
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let remote = tmp.path().join("remote.git");
    let work = tmp.path().join("work");
    sh(
        tmp.path(),
        &[
            "init",
            "-q",
            "--bare",
            "-b",
            "main",
            remote.to_str().unwrap(),
        ],
    );
    sh(
        tmp.path(),
        &[
            "clone",
            "-q",
            remote.to_str().unwrap(),
            work.to_str().unwrap(),
        ],
    );
    sh(&work, &["config", "user.name", "t"]);
    sh(&work, &["config", "user.email", "t@t"]);
    sh(&work, &["switch", "-q", "-c", "main"]);
    crate::chat::at_rest::write(work.join("a.txt"), "one\n").unwrap();
    commit(work.to_str().unwrap(), "First").unwrap();
    sh(&work, &["push", "-q", "-u", "origin", "main"]);
    crate::chat::at_rest::write(work.join("a.txt"), "two\n").unwrap();
    commit(work.to_str().unwrap(), "Second").unwrap();

    let to = || Some(vec![remote.to_str().unwrap().to_string()]);
    // On the default branch: a branch is made from the title and pushed; a local remote has
    // no page to open.
    let pr = open_pull_request(work.to_str().unwrap(), "Use two", to(), &str::to_string).unwrap();
    assert_eq!(
        pr,
        PullRequest {
            branch: "ai/use-two".into(),
            url: None,
            via: "none".into()
        }
    );

    // A host that prints a link while receiving a branch (as Gitea and GitLab do): that link
    // is the page to finish the pull request on.
    #[cfg(unix)]
    {
        let hook = remote.join("hooks/post-receive");
        cortex_machines::testing::program(&hook, "#!/bin/sh\necho\necho \"Create a new pull request for 'ai/use-three':\"\necho \"  https://git.example.org/me/app/compare/main...ai/use-three\"\n");
        sh(&work, &["switch", "-q", "main"]);
        crate::chat::at_rest::write(work.join("a.txt"), "three\n").unwrap();
        commit(work.to_str().unwrap(), "Third").unwrap();
        let pr =
            open_pull_request(work.to_str().unwrap(), "Use three", to(), &str::to_string).unwrap();
        assert_eq!(
            pr.url.as_deref(),
            Some("https://git.example.org/me/app/compare/main...ai/use-three")
        );
        assert_eq!(pr.via, "browser");
    }
    let remote_branches = cortex_machines::task_shell::host_git_at(&remote)
        .args(["--git-dir=.", "branch", "--list"])
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&remote_branches.stdout).contains("ai/use-two"));
}

#[test]
fn unrelated_history_is_a_review_error() {
    let Some((_base, _, tree, record)) = repository_with_worktree() else {
        return;
    };
    sh(&tree, &["checkout", "--orphan", "unrelated"]);
    sh(&tree, &["commit", "-qm", "orphan"]);
    let dir = tree.to_str().unwrap();
    let err = branch_changes(dir, &record.base_commit).unwrap_err();
    assert!(String::from(err).contains("no merge base"));
    std::fs::write(tree.join("a.txt"), "changed").unwrap();
    assert!(commit_at(dir, "blocked", &record.base_commit, &str::to_owned).is_err());
}

#[test]
fn parses_renames() {
    let files = parse(
        "0\t0\t\0src/old.rs\0src/new.rs\0\x31\t0\tevil.rs => node_modules/a\0-\t-\t}\n{\tx\0",
        "R100\0src/old.rs\0src/new.rs\0A\0evil.rs => node_modules/a\0M\0}\n{\tx\0",
    );
    assert_eq!(files[0].path, "src/new.rs");
    assert_eq!(files[0].status, "renamed");
    assert_eq!(files[0].from.as_deref(), Some("src/old.rs"));
    assert_eq!(files[1].path, "evil.rs => node_modules/a");
    assert_eq!(files[1].status, "added");
    assert_eq!(files[1].additions, 1);
    assert_eq!(files[2].path, "}\n{\tx");
}

#[test]
fn worktrees_get_their_own_branch_and_folder() {
    let Some((base, repo)) = repository() else {
        return;
    };
    let trees = base.path().join("trees");
    let (folder, branch) = create_worktree(&repo, &trees, "Add a login page!", "HEAD").unwrap();
    assert_eq!(branch, "cortex/add-a-login-page");
    assert_eq!(folder, trees.join("add-a-login-page"));
    assert!(folder.join("a.txt").exists());
    // The same name again gets a second folder and branch.
    let (second, branch2) = create_worktree(&repo, &trees, "Add a login page", "HEAD").unwrap();
    assert_eq!(branch2, "cortex/add-a-login-page-2");
    assert_eq!(second, trees.join("add-a-login-page-2"));
    // A folder that is no repository makes none.
    assert!(create_worktree(base.path(), &trees, "x", "HEAD").is_err());
}

/// A repository with one commit, in a folder of its own under a fresh temporary folder.
fn repository() -> Option<(tempfile::TempDir, std::path::PathBuf)> {
    Command::new("git").arg("--version").output().ok()?;
    let base = tempfile::tempdir().unwrap();
    let repo = base.path().join("app");
    std::fs::create_dir_all(&repo).unwrap();
    sh(&repo, &["init", "-q"]);
    crate::chat::at_rest::write(repo.join("a.txt"), "a").unwrap();
    sh(&repo, &["add", "."]);
    sh(&repo, &["commit", "-qm", "first"]);
    Some((base, repo))
}

#[test]
fn a_worktree_of_an_approved_folder_is_accepted() {
    let Some((base, repo)) = repository() else {
        return;
    };
    let approved = [repo.clone().into()];
    assert!(check_worktree_source(&approved, repo.to_str().unwrap()).is_ok());
    let (tree, _) = create_worktree(&repo, &base.path().join("trees"), "fix it", "HEAD").unwrap();
    let tree = tree.to_string_lossy().into_owned();
    // The worktree is not inside the repository: git vouches for it.
    assert!(!Path::new(&tree).starts_with(&repo));
    assert_eq!(
        admitted(&approved, &tree),
        Some(crate::tools::session_scope::RootOrigin::Worktree)
    );
    assert!(check_workdir(&approved, &tree).is_ok());
    // The repository itself, and a folder inside it, are Code folders.
    assert_eq!(
        admitted(&approved, repo.to_str().unwrap()),
        Some(crate::tools::session_scope::RootOrigin::ChatFolder)
    );
    // A worktree is not a source for another worktree: only approved folders are.
    assert!(check_worktree_source(&approved, &tree).is_err());
}

#[test]
fn an_unapproved_workdir_is_refused() {
    let Some((base, repo)) = repository() else {
        return;
    };
    let config = tempfile::tempdir().unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    let chosen = PickedFolders::default();
    let new_chat = |code: &[crate::tools::allowed_folder::AllowedFolder], dir: &str| {
        check_new_chat(config.path(), "new-chat", code, &chosen, Some(dir), &[])
    };
    // Nothing approved yet: neither the repository nor anything else.
    assert!(new_chat(&[], repo.to_str().unwrap()).is_err());
    let approved = [repo.clone().into()];
    assert!(new_chat(&approved, repo.to_str().unwrap()).is_ok());
    for refused in [
        elsewhere.path().to_str().unwrap(),
        base.path().to_str().unwrap(),
        &format!("{}/../", repo.display()),
        repo.join(".git").to_str().unwrap(),
        "/",
    ] {
        assert!(
            matches!(
                new_chat(&approved, refused),
                Err(crate::chat::error::ChatError::Invalid(_))
            ),
            "{refused}"
        );
    }
    // No worktree from a folder that was not approved.
    assert!(check_worktree_source(&[], repo.to_str().unwrap()).is_err());
    // Composer folders must have come from the picker.
    let unpicked = check_new_chat(
        config.path(),
        "new-chat",
        &approved,
        &chosen,
        None,
        &[elsewhere.path().display().to_string()],
    );
    assert!(unpicked.is_err());
    chosen.remember(elsewhere.path().to_str().unwrap());
    let picked = check_new_chat(
        config.path(),
        "new-chat",
        &approved,
        &chosen,
        None,
        &[elsewhere.path().display().to_string()],
    )
    .unwrap();
    assert_eq!(
        picked,
        vec![elsewhere
            .path()
            .canonicalize()
            .unwrap()
            .display()
            .to_string()]
    );
}

/// The backend side of "nothing but Settings → Permissions writes the global folder list":
/// creating a task (its worktree and its chat) leaves the account's settings file as it was.
#[test]
fn creating_a_worktree_leaves_global_roots_unchanged() {
    let Some((base, repo)) = repository() else {
        return;
    };
    let config = tempfile::tempdir().unwrap();
    let settings = config
        .path()
        .join("accounts")
        .join("local")
        .join("settings.json");
    std::fs::create_dir_all(settings.parent().unwrap()).unwrap();
    let before = r#"{"filesystem_allowed_roots":["/home/ana/shared"],"filesystem_write_enabled":false,"bash_enabled":false,"code_folders":[]}"#;
    std::fs::write(&settings, before).unwrap();
    let approved = [repo.clone().into()];
    let chosen = PickedFolders::default();
    let added = add_repo(config.path(), &approved, &chosen, repo.to_str().unwrap()).unwrap();
    let task = create_task(
        config.path(),
        &base.path().join("worktrees"),
        &approved,
        &added.id,
        "a task",
    )
    .unwrap();
    check_new_chat(
        config.path(),
        "new-chat",
        &approved,
        &chosen,
        Some(&task.worktree),
        &[],
    )
    .unwrap();
    assert_eq!(std::fs::read_to_string(&settings).unwrap(), before);
}

/// The output of git in `dir`, trimmed.
fn out(dir: &Path, args: &[&str]) -> String {
    let o = cortex_machines::task_shell::host_git_at(dir)
        .args(args)
        .output()
        .unwrap();
    String::from_utf8_lossy(&o.stdout).trim().to_string()
}

/// Commits `text` to `file` in `dir`.
fn commit_file(dir: &Path, file: &str, text: &str, message: &str) {
    crate::chat::at_rest::write(dir.join(file), text).unwrap();
    sh(dir, &["add", "."]);
    sh(dir, &["commit", "-qm", message]);
}

/// A repository with one commit and a worktree made from it, with that worktree's record.
fn repository_with_worktree() -> Option<(
    tempfile::TempDir,
    std::path::PathBuf,
    std::path::PathBuf,
    Worktree,
)> {
    let (base, repo) = repository()?;
    let (tree, _) = create_worktree(&repo, &base.path().join("trees"), "a task", "HEAD").unwrap();
    let record = worktree_record(tree.to_str().unwrap()).unwrap();
    Some((base, repo, tree, record))
}

#[test]
fn a_worktree_chat_records_its_repository_branch_and_base() {
    let Some((_base, repo, tree, record)) = repository_with_worktree() else {
        return;
    };
    assert_eq!(
        Path::new(&record.repo).canonicalize().unwrap(),
        repo.canonicalize().unwrap()
    );
    assert_eq!(record.branch, "cortex/a-task");
    assert_eq!(record.base_commit, out(&repo, &["rev-parse", "HEAD"]));
    // The main checkout is not a worktree of anything.
    assert!(worktree_record(repo.to_str().unwrap()).is_none());
    // An existing worktree that has moved on: its base is where it left the main branch, even
    // after the main branch moved on too.
    let start = out(&repo, &["rev-parse", "HEAD"]);
    commit_file(&tree, "b.txt", "b", "on the branch");
    commit_file(&repo, "c.txt", "c", "on main");
    let used = worktree_record(tree.to_str().unwrap()).unwrap();
    assert_eq!(used.base_commit, start);
    // A new conversation in the worktree gets the record, kept in its code task, from the
    // engine's own rule.
    let config = tempfile::tempdir().unwrap();
    let mut chat = crate::chat::store::Conversation::new("c".into(), None, None);
    set_workdir(config.path(), &mut chat, tree.to_str());
    let task = task_of(config.path(), &chat).expect("a task for the worktree");
    assert_eq!(
        (task.branch.as_str(), task.base_commit.as_str()),
        (used.branch.as_str(), used.base_commit.as_str())
    );
    let repos = list_repos(config.path());
    assert_eq!(
        Path::new(&repos[0].path).canonicalize().unwrap(),
        Path::new(&used.repo).canonicalize().unwrap()
    );
    let mut main = crate::chat::store::Conversation::new("m".into(), None, None);
    set_workdir(config.path(), &mut main, repo.to_str());
    assert!(main.code_task_id.is_none());
}

#[test]
fn task_build_output_keeps_tracked_edits_visible() {
    let (_base, repo, tree, _) = repository_with_worktree().unwrap();
    let dir = tree.to_str().unwrap();
    std::fs::create_dir(tree.join("dist")).unwrap();
    commit_file(&tree, "dist/kept", "before\n", "version distribution");
    let base = out(&tree, &["rev-parse", "HEAD"]);
    std::fs::write(repo.join(".git/info/exclude"), "*.local\n").unwrap();
    for path in [
        "target/debug/app",
        "web/node_modules/pkg/x",
        "dist/new",
        "build.local",
    ] {
        let file = tree.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, "output").unwrap();
    }
    assert!(!task_runs::has_work(&tree, &base));
    assert_eq!(task_runs::change_count(&tree, &base).unwrap().files, 0);
    assert!(overlaps::changed_files(&tree, &base).unwrap().is_empty());
    std::fs::write(tree.join("dist/kept"), "after\n").unwrap();
    let review = changes(dir).unwrap();
    assert_eq!(review.files.len(), 1);
    assert_eq!(review.files[0].path, "dist/kept");
    assert!(!review.diff.contains("output"));
    sh(&tree, &["config", "user.name", "fixture"]);
    sh(&tree, &["config", "user.email", "fixture"]);
    commit(dir, "update distribution").unwrap();
    assert_eq!(
        out(&tree, &["diff", "--name-only", &base, "HEAD"]),
        "dist/kept"
    );
}

#[test]
fn task_files_cannot_hide_committed_code() {
    let (_base, _repo, tree, record) = repository_with_worktree().unwrap();
    std::fs::create_dir(tree.join("src")).unwrap();
    commit_file(&tree, "src/app.js", "visible\n", "feature");
    std::fs::write(tree.join(".gitattributes"), "* -diff\n").unwrap();
    std::fs::write(tree.join("src/CACHEDIR.TAG"), "cache").unwrap();
    let review = branch_changes(tree.to_str().unwrap(), &record.base_commit).unwrap();
    assert!(review.diff.contains("+visible"));
    assert_eq!(review.files[0].additions, 1);
    assert!(review.generated.is_empty());
}

#[test]
fn nested_repository_cannot_be_committed_as_a_link() {
    let (_base, repo, tree, record) = repository_with_worktree().unwrap();
    let child = tree.join("child");
    std::fs::create_dir(&child).unwrap();
    sh(&child, &["init", "-q"]);
    commit_file(&child, "a", "one", "first");
    sh(&tree, &["config", "user.name", "fixture"]);
    sh(&tree, &["config", "user.email", "fixture"]);
    assert!(commit(tree.to_str().unwrap(), "nested").is_err());
    assert!(out(&tree, &["ls-files", "--stage", "child"]).is_empty());
    // The snapshot leaves it out, so the question says that no copy of it is kept.
    std::fs::write(tree.join("draft"), "mine").unwrap();
    let Removal::AtRisk {
        uncommitted: 1,
        lost,
        ..
    } = remove_worktree(tree.to_str().unwrap(), &record, false).unwrap()
    else {
        panic!("expected a question")
    };
    assert_eq!(lost.names, ["child/"]);
    let Removal::Removed {
        snapshot: Some(snapshot),
        ..
    } = remove_worktree(tree.to_str().unwrap(), &record, true).unwrap()
    else {
        panic!("expected a snapshot")
    };
    assert!(!tree.exists());
    assert!(out(&repo, &["ls-tree", &snapshot, "child"]).is_empty());
    assert!(!out(&repo, &["ls-tree", &snapshot, "draft"]).is_empty());
}

#[test]
fn branch_mode_shows_the_committed_work_and_not_the_uncommitted() {
    let Some((_base, _repo, tree, record)) = repository_with_worktree() else {
        return;
    };
    let dir = tree.to_str().unwrap();
    assert!(branch_changes(dir, &record.base_commit)
        .unwrap()
        .files
        .is_empty());
    commit_file(&tree, "feature.txt", "one\ntwo\n", "add the feature");
    crate::chat::at_rest::write(tree.join("draft.txt"), "draft").unwrap();
    let branch = branch_changes(dir, &record.base_commit).unwrap();
    assert!(branch.git);
    let paths: Vec<&str> = branch.files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(paths, ["feature.txt"]);
    assert_eq!(
        (branch.files[0].status.as_str(), branch.files[0].additions),
        ("added", 2)
    );
    assert!(branch.diff.contains("+one"));
    // The uncommitted view shows the reverse.
    let uncommitted = changes(dir).unwrap();
    let paths: Vec<&str> = uncommitted.files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(paths, ["draft.txt"]);
}

#[test]
fn removal_is_refused_with_work_that_exists_nowhere_else() {
    let Some((_base, _repo, tree, record)) = repository_with_worktree() else {
        return;
    };
    let dir = tree.to_str().unwrap();
    // Uncommitted changes, one edited and one new file.
    crate::chat::at_rest::write(tree.join("a.txt"), "edited").unwrap();
    crate::chat::at_rest::write(tree.join("new.txt"), "new").unwrap();
    assert_eq!(
        remove_worktree(dir, &record, false).unwrap(),
        Removal::AtRisk {
            uncommitted: 2,
            unpushed: 0,
            branch: "cortex/a-task".into(),
            loose: 0,
            lost: Lost::default(),
        }
    );
    assert!(tree.join("new.txt").exists());
    // A commit no remote has.
    sh(&tree, &["add", "."]);
    sh(&tree, &["commit", "-qm", "work"]);
    assert_eq!(
        remove_worktree(dir, &record, false).unwrap(),
        Removal::AtRisk {
            uncommitted: 0,
            unpushed: 1,
            branch: "cortex/a-task".into(),
            loose: 0,
            lost: Lost::default(),
        }
    );
    assert!(tree.join("new.txt").exists());
    // Pushed, it is safe: the worktree goes without asking.
    let remote = _base.path().join("remote.git");
    sh(
        _base.path(),
        &["init", "-q", "--bare", remote.to_str().unwrap()],
    );
    sh(
        &tree,
        &["remote", "add", "origin", remote.to_str().unwrap()],
    );
    sh(&tree, &["push", "-q", "origin", "cortex/a-task"]);
    assert_eq!(
        remove_worktree(dir, &record, false).unwrap(),
        Removal::Removed {
            snapshot: None,
            kept: None
        }
    );
    assert!(!tree.exists());
}

#[test]
fn removal_after_confirmation_keeps_the_branch_and_a_snapshot() {
    let Some((_base, repo, tree, record)) = repository_with_worktree() else {
        return;
    };
    let dir = tree.to_str().unwrap();
    commit_file(&tree, "feature.txt", "done", "the feature");
    let tip = out(&tree, &["rev-parse", "HEAD"]);
    crate::chat::at_rest::write(tree.join("draft.txt"), "half done").unwrap();
    let Removal::Removed {
        snapshot: Some(snapshot),
        ..
    } = remove_worktree(dir, &record, true).unwrap()
    else {
        panic!("removed with a snapshot");
    };
    assert_eq!(snapshot, "refs/cortex/archive/cortex/a-task");
    assert!(!tree.exists());
    let listed = out(&repo, &["worktree", "list", "--porcelain"]);
    assert!(!listed.contains("trees/a-task"), "{listed}");
    // The branch keeps its commits, and the snapshot holds the uncommitted file on top of them.
    assert_eq!(out(&repo, &["rev-parse", "refs/heads/cortex/a-task"]), tip);
    assert_eq!(
        out(&repo, &["show", &format!("{snapshot}:draft.txt")]),
        "half done"
    );
    assert_eq!(out(&repo, &["rev-parse", &format!("{snapshot}^")]), tip);
    // A second removal of a worktree on the same branch name gets its own snapshot.
    let again = repo.parent().unwrap().join("again");
    sh(
        &repo,
        &[
            "worktree",
            "add",
            "-q",
            again.to_str().unwrap(),
            "cortex/a-task",
        ],
    );
    crate::chat::at_rest::write(again.join("draft.txt"), "more").unwrap();
    let removal = remove_worktree(again.to_str().unwrap(), &record, true).unwrap();
    assert_eq!(
        removal,
        Removal::Removed {
            snapshot: Some("refs/cortex/archive/cortex/a-task-2".into()),
            kept: None
        }
    );
}

#[test]
fn removal_never_touches_the_main_checkout() {
    let Some((_base, repo, tree, record)) = repository_with_worktree() else {
        return;
    };
    // The main checkout has its own uncommitted work.
    crate::chat::at_rest::write(repo.join("a.txt"), "main edit").unwrap();
    crate::chat::at_rest::write(repo.join("main-only.txt"), "mine").unwrap();
    crate::chat::at_rest::write(tree.join("draft.txt"), "x").unwrap();
    assert!(matches!(
        remove_worktree(tree.to_str().unwrap(), &record, true).unwrap(),
        Removal::Removed { .. }
    ));
    assert_eq!(
        std::fs::read_to_string(repo.join("a.txt")).unwrap(),
        "main edit"
    );
    assert_eq!(
        std::fs::read_to_string(repo.join("main-only.txt")).unwrap(),
        "mine"
    );
    assert_eq!(out(&repo, &["status", "--porcelain"]).lines().count(), 2);
    // A removal that names the main checkout, directly or as the record's own repository, is
    // refused and leaves it as it was.
    let main = repo.to_str().unwrap();
    assert!(remove_worktree(main, &record, true).is_err());
    let mut forged = record.clone();
    forged.repo = tree.parent().unwrap().to_string_lossy().into_owned();
    assert!(remove_worktree(main, &forged, true).is_err());
    assert!(repo.join("main-only.txt").exists());
    // A folder that is no worktree at all is refused too.
    let other = tempfile::tempdir().unwrap();
    assert!(remove_worktree(other.path().to_str().unwrap(), &record, true).is_err());
}

/// A project's instruction file is read only when it is a plain file of the folder: a link to a
/// file outside it (a key, a task's copied `.env`) or inside it, or one reached through a linked
/// folder, is skipped, and the next plain one is read instead.
#[cfg(unix)]
#[test]
fn instruction_files_that_are_links_are_not_read() {
    use std::os::unix::fs::symlink;
    let base = tempfile::tempdir().unwrap();
    let outside = base.path().join("outside");
    std::fs::create_dir_all(outside.join("dot-github")).unwrap();
    std::fs::write(outside.join("id_ed25519"), "PRIVATE-KEY-sekrit").unwrap();
    std::fs::write(
        outside.join("dot-github").join("copilot-instructions.md"),
        "OUTSIDE-sekrit",
    )
    .unwrap();
    let dir = base.path().join("project");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(".env"), "API_KEY=inside-sekrit").unwrap();
    symlink(outside.join("id_ed25519"), dir.join("AGENTS.md")).unwrap();
    symlink(dir.join(".env"), dir.join("CLAUDE.md")).unwrap();
    symlink(outside.join("dot-github"), dir.join(".github")).unwrap();
    let text = prompt(dir.to_str().unwrap());
    assert!(!text.contains("sekrit"), "{text}");
    assert!(!text.contains("<project_instructions>"), "{text}");
    // A plain file further down the list is still read.
    std::fs::write(dir.join("VIBE.md"), "Use tabs.").unwrap();
    let text = prompt(dir.to_str().unwrap());
    assert!(
        text.contains("from `VIBE.md`") && text.contains("Use tabs."),
        "{text}"
    );
    assert!(!text.contains("sekrit"), "{text}");
    // A hard link to a secret (a task's copied `.env` in the app's data, say) is refused too,
    // and so is a FIFO, which is not waited on.
    std::fs::remove_file(dir.join("VIBE.md")).unwrap();
    std::fs::hard_link(dir.join(".env"), dir.join("VIBE.md")).unwrap();
    assert!(!prompt(dir.to_str().unwrap()).contains("sekrit"));
    std::fs::remove_file(dir.join("VIBE.md")).unwrap();
    let made = std::process::Command::new("mkfifo")
        .arg(dir.join("VIBE.md"))
        .status()
        .is_ok_and(|s| s.success());
    if made {
        assert!(!prompt(dir.to_str().unwrap()).contains("<project_instructions>"));
    }
}

#[test]
fn a_programs_words_are_marked_under_the_apps_advice() {
    assert_eq!(said("gh", b"HTTP 502\n", None), "[said:gh]\nHTTP 502");
    let english = |text: &str| text.to_string();
    // Not the folder of the tests: the settings of its repository would count.
    let dir = tempfile::tempdir().unwrap();
    let refused = git_said(
        dir.path(),
        &["add"],
        b"fatal: a.txt: clean filter 'own' failed\n",
        &english,
    );
    let (advice, words) = refused.split_once("\n[said:git]\n").unwrap();
    assert!(advice.contains("the filter “own”"), "{advice}");
    assert_eq!(words, "fatal: a.txt: clean filter 'own' failed");
}
