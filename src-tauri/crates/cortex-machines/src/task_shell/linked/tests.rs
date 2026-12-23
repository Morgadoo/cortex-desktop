//! Publication tests use real Git and command-local metadata, without requiring namespaces.
use super::*;
use std::io::Write;

struct Task {
    repo: tempfile::TempDir,
    tree: PathBuf,
}
impl Task {
    fn new() -> Self {
        let repo = tempfile::tempdir().unwrap();
        let tree = repo.path().join("tree");
        for args in [
            &["init", "-q", "-b", "main"][..],
            &["config", "user.name", "test"],
            &["config", "user.email", "test"],
            &["commit", "--allow-empty", "-qm", "base"],
            &["worktree", "add", "-qb", "cortex/check", "tree"],
        ] {
            run(&mut worktree_git(repo.path(), args)).unwrap();
        }
        Self { repo, tree }
    }
    fn view(&self) -> Linked {
        let base = run(&mut worktree_git(&self.tree, &["rev-parse", "HEAD"])).unwrap();
        self.view_at(&base)
    }
    fn view_at(&self, base: &str) -> Linked {
        let view = Linked::prepare(
            self.repo.path(),
            &self.tree,
            "cortex/check",
            base,
            self.repo.path(),
        )
        .unwrap();
        fs::write(
            view.scratch.path().join("objects/info/alternates"),
            format!("{}\n", view.common.join("objects").display()),
        )
        .unwrap();
        view
    }
    fn check(&self) {
        run(&mut worktree_git(self.repo.path(), &["fsck", "--strict"])).unwrap();
        assert_eq!(
            run(&mut worktree_git(
                self.repo.path(),
                &["for-each-ref", "refs/cortex-import"]
            ))
            .unwrap(),
            ""
        );
    }
}
fn local(view: &Linked, args: &[&str]) -> String {
    run(host_git()
        .current_dir(&view.tree)
        .arg("--git-dir")
        .arg(view.scratch.path())
        .arg("--work-tree")
        .arg(&view.tree)
        .args(args))
    .unwrap()
}

#[test]
fn publication_rejects_orphans_and_rewinds() {
    let t = Task::new();
    let first = t.view();
    let base = first.old.clone();
    local(&first, &["commit", "--allow-empty", "-qm", "second"]);
    first.finish().unwrap();
    let head = run(&mut worktree_git(&t.tree, &["rev-parse", "HEAD"])).unwrap();
    for rewind in [false, true] {
        let view = t.view_at(&base);
        let target = if rewind {
            base.clone()
        } else {
            let tree = local(&view, &["write-tree"]);
            local(&view, &["commit-tree", &tree, "-m", "orphan"])
        };
        local(&view, &["update-ref", "HEAD", &target]);
        assert!(view
            .finish()
            .unwrap_err()
            .to_string()
            .contains("fast-forward"));
        assert_eq!(
            run(&mut worktree_git(&t.tree, &["rev-parse", "HEAD"])).unwrap(),
            head
        );
        t.check();
    }
}

#[test]
fn host_defaults_allow_command_overrides_without_namespaces() {
    let t = Task::new();
    run(&mut worktree_git(
        t.repo.path(),
        &["config", "extensions.worktreeConfig", "true"],
    ))
    .unwrap();
    run(&mut worktree_git(
        &t.tree,
        &["config", "--worktree", "user.name", "worktree"],
    ))
    .unwrap();
    let v = t.view();
    local(&v, &["commit", "--allow-empty", "-qm", "default"]);
    local(
        &v,
        &[
            "-c",
            "user.email=override",
            "commit",
            "--allow-empty",
            "-qm",
            "override",
        ],
    );
    assert_eq!(
        local(&v, &["log", "-2", "--format=%an %ae %ce"]),
        "worktree override override\nworktree test test"
    );
    v.finish().unwrap();
}

#[test]
fn host_review_and_staging_ignore_task_selected_global_drivers() {
    let t = Task::new();
    let home = tempfile::tempdir().unwrap();
    fs::write(home.path().join(".gitconfig"), "[filter \"probe\"]\n clean = touch ran; cat\n[diff \"probe\"]\n textconv = touch ran; cat\n").unwrap();
    fs::write(
        t.tree.join(".gitattributes"),
        "*.js filter=probe diff=probe\n",
    )
    .unwrap();
    fs::write(t.tree.join("app.js"), "visible\n").unwrap();
    for args in [
        &["diff", "--no-index", "--", "/dev/null", "app.js"][..],
        &["add", "-A"],
        &["diff", "--cached"],
    ] {
        let out = worktree_git(&t.tree, args)
            .env("HOME", home.path())
            .env("GIT_CONFIG_GLOBAL", home.path().join(".gitconfig"))
            .output()
            .unwrap();
        assert_eq!(
            out.status.code(),
            Some(i32::from(args.contains(&"--no-index"))),
            "{out:?}"
        );
        assert!(!t.tree.join("ran").exists(), "{args:?}");
    }
}

#[test]
fn rejects_attribute_changes_and_generated_additions() {
    for path in [
        "src/.gitattributes",
        "lib/node_modules/code",
        ".venv/code",
        "a.pyc",
    ] {
        let t = Task::new();
        let v = t.view();
        fs::create_dir_all(t.tree.join(path).parent().unwrap()).unwrap();
        fs::write(t.tree.join(path), "* -diff\n").unwrap();
        local(&v, &["add", "-f", path]);
        local(&v, &["commit", "-qm", "hidden"]);
        assert!(v.finish().is_err(), "{path}");
        t.check();
    }
}

#[test]
fn project_exclusions_survive_a_committed_negation() {
    let t = Task::new();
    fs::create_dir(t.tree.join("src")).unwrap();
    fs::write(t.tree.join("src/.gitignore"), "hidden\n").unwrap();
    run(&mut worktree_git(&t.tree, &["add", "."])).unwrap();
    run(&mut worktree_git(&t.tree, &["commit", "-qm", "base rules"])).unwrap();
    let v = t.view();
    fs::write(t.tree.join("src/.gitignore"), "!hidden\n").unwrap();
    let base = v.old.clone();
    local(&v, &["add", "src/.gitignore"]);
    local(&v, &["commit", "-qm", "change rules"]);
    v.finish().unwrap();
    let v = t.view_at(&base);
    fs::write(t.tree.join("src/hidden"), "hidden").unwrap();
    local(&v, &["add", "-f", "src"]);
    local(&v, &["commit", "-qm", "hidden"]);
    assert!(v.finish().is_err());
}

#[test]
fn existing_gitlink_cannot_move_or_disappear() {
    for delete in [false, true] {
        let t = Task::new();
        let link = format!("160000,{},sub", t.view().old);
        run(&mut worktree_git(
            &t.tree,
            &["update-index", "--add", "--cacheinfo", &link],
        ))
        .unwrap();
        run(&mut worktree_git(&t.tree, &["commit", "-qm", "base link"])).unwrap();
        let v = t.view();
        if delete {
            local(&v, &["update-index", "--force-remove", "sub"]);
        } else {
            local(
                &v,
                &[
                    "update-index",
                    "--cacheinfo",
                    &format!("160000,{},sub", v.old),
                ],
            );
        }
        local(&v, &["commit", "-qm", "changed link"]);
        assert!(v.finish().unwrap_err().to_string().contains("submodule"));
        t.check();
    }
}
#[test]
fn scratch_in_private_cache_rejects_oversize_even_without_a_commit() {
    let t = Task::new();
    let v = t.view();
    let root = v.scratch.path().to_owned();
    assert_eq!(root.parent(), Some(t.repo.path()));
    fs::File::create(root.join("large"))
        .unwrap()
        .set_len(257 * 1024 * 1024)
        .unwrap();
    assert!(v.finish().unwrap_err().to_string().contains("limit"));
    assert!(!root.exists());
}

#[test]
fn corrupt_loose_object_never_reaches_host() {
    let t = Task::new();
    let v = t.view();
    local(&v, &["commit", "--allow-empty", "-qm", "change"]);
    let id = local(&v, &["rev-parse", "HEAD"]);
    let obj = format!("objects/{}/{}", &id[..2], &id[2..]);
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(
        v.scratch.path().join(&obj),
        fs::Permissions::from_mode(0o600),
    )
    .unwrap();
    fs::OpenOptions::new()
        .append(true)
        .open(v.scratch.path().join(obj))
        .unwrap()
        .write_all(b"garbage")
        .unwrap();
    // Git may reject the source or repack a valid canonical object.
    let _ = v.finish();
    t.check();
}
#[test]
fn a_forced_add_cannot_bypass_host_excludes() {
    let t = Task::new();
    fs::write(t.repo.path().join(".git/info/exclude"), "private\n").unwrap();
    let v = t.view();
    fs::write(t.tree.join("private"), "fixture").unwrap();
    fs::write(t.tree.join(".gitignore"), "!private\n").unwrap();
    local(&v, &["add", "-f", "private"]);
    local(&v, &["commit", "-qm", "forced"]);
    assert!(v.finish().is_err());
    assert_eq!(
        t.view().old,
        run(&mut worktree_git(t.repo.path(), &["rev-parse", "main"])).unwrap()
    );
    t.check();
}
#[test]
fn missing_tree_prevents_publication() {
    let t = Task::new();
    let v = t.view();
    fs::write(t.tree.join("a"), "test").unwrap();
    local(&v, &["add", "a"]);
    local(&v, &["commit", "-qm", "change"]);
    let id = local(&v, &["rev-parse", "HEAD^{tree}"]);
    fs::remove_file(
        v.scratch
            .path()
            .join(format!("objects/{}/{}", &id[..2], &id[2..])),
    )
    .unwrap();
    assert!(v.finish().is_err());
    t.check();
}
#[test]
fn embedded_filter_and_gitlink_stay_out_of_host_review() {
    let t = Task::new();
    let v = t.view();
    let child = t.tree.join("child");
    fs::create_dir(&child).unwrap();
    let nested = |args: &[&str]| run(&mut worktree_git(&child, args)).unwrap();
    nested(&["init", "-q"]);
    nested(&["config", "user.name", "test"]);
    nested(&["config", "user.email", "test"]);
    fs::write(child.join("a"), "old").unwrap();
    nested(&["add", "a"]);
    nested(&["commit", "-qm", "nested"]);
    fs::write(child.join(".gitattributes"), "a filter=probe\n").unwrap();
    nested(&["config", "filter.probe.clean", "touch executed; cat"]);
    fs::write(child.join("a"), "changed").unwrap();
    local(
        &v,
        &[
            "update-index",
            "--add",
            "--cacheinfo",
            &format!("160000,{},child", nested(&["rev-parse", "HEAD"])),
        ],
    );
    local(&v, &["commit", "-qm", "link"]);
    assert!(v.finish().is_err());
    for args in [
        &["status", "--porcelain"][..],
        &["diff", "HEAD"],
        &["add", "-A"],
        &["status"],
        &["diff", "--cached"],
    ] {
        run(&mut worktree_git(&t.tree, args)).unwrap();
        assert!(!child.join("executed").exists(), "{args:?}");
    }
    t.check();
}
#[test]
fn only_an_owned_stale_lock_is_removed() {
    let t = Task::new();
    let v = t.view();
    let marker = v.admin.join("cortex-index");
    let lock = v.admin.join("index.lock");
    fs::write(&marker, "own").unwrap();
    fs::hard_link(&marker, &lock).unwrap();
    v.finish().unwrap();
    assert!(!lock.exists());
    fs::write(&marker, "own").unwrap();
    fs::write(&lock, "other").unwrap();
    t.view().finish().unwrap();
    assert_eq!(fs::read_to_string(lock).unwrap(), "other");
}
#[test]
fn conflicting_commands_preserve_the_first_commit() {
    let t = Task::new();
    let a = t.view();
    let b = t.view();
    local(&a, &["commit", "--allow-empty", "-qm", "first"]);
    local(&b, &["commit", "--allow-empty", "-qm", "second"]);
    a.finish().unwrap();
    assert!(b.finish().is_err());
    assert_eq!(
        run(&mut worktree_git(&t.tree, &["log", "-1", "--format=%s"])).unwrap(),
        "first"
    );
    t.check();
}
#[test]
fn git_is_asked_for_english_whatever_the_computers_language_is() {
    let t = Task::new();
    let mut cmd = worktree_git(&t.tree, &["rev-parse", "--verify", "nothing"]);
    let asked = ("LANGUAGE".as_ref(), Some("en".as_ref()));
    assert!(cmd.get_envs().any(|env| env == asked));
    // A computer in another language, where it has Git's translations.
    let out = cmd.env("LC_ALL", "pt_PT.UTF-8").output().unwrap();
    assert_eq!(
        String::from_utf8_lossy(&out.stderr),
        "fatal: Needed a single revision\n"
    );
}
