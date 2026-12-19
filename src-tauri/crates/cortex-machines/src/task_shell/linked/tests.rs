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
        let view = Linked::prepare(self.repo.path(), &self.tree, "cortex/check").unwrap();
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
