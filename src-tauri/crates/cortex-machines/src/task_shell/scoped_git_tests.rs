//! Scoped task Git (plan R3.20b): inside a linked worktree's sandbox, a command sees the status
//! and diff of its own task, restores one file or one hunk, and nothing else of the host's Git.
//! Real runs under bubblewrap, skipped where it cannot run (or failing with CORTEX_REQUIRE_BWRAP).

use super::tests::unavailable;
use super::*;
use std::fs;
use std::process::{Command, Output};

/// The list in its committed order. The task wrongly sorts the first lines and appends a good
/// line at the end, far enough apart for Git to make two hunks.
const LIST: &str = "zeta\nalpha\nmu\nbeta\nn1\nn2\nn3\nn4\nn5\nn6\nn7\nn8\nlast\n";
const SORTED_AND_GOOD: &str = "alpha\nbeta\nmu\nzeta\nn1\nn2\nn3\nn4\nn5\nn6\nn7\nn8\nlast\ngood\n";
const ONLY_GOOD: &str = "zeta\nalpha\nmu\nbeta\nn1\nn2\nn3\nn4\nn5\nn6\nn7\nn8\nlast\ngood\n";

/// A main checkout with an uncommitted edit, another branch, and a linked task worktree on
/// `cortex/check` whose branch already holds one earlier commit of the task.
struct Fixture {
    _tmp: tempfile::TempDir,
    repo: PathBuf,
    tree: PathBuf,
    base: String,
    cache: tempfile::TempDir,
}

impl Fixture {
    fn new() -> Option<Self> {
        if !Command::new("bwrap")
            .args(["--ro-bind", "/", "/", "--unshare-all", "true"])
            .status()
            .is_ok_and(|s| s.success())
        {
            unavailable(std::env::var("CORTEX_REQUIRE_BWRAP").ok().as_deref());
            return None;
        }
        let tmp = tempfile::tempdir().unwrap();
        let repo = tmp.path().canonicalize().unwrap().join("main");
        fs::create_dir(&repo).unwrap();
        let tree = repo.parent().unwrap().join("task");
        let f = Self {
            _tmp: tmp,
            repo,
            tree,
            base: String::new(),
            cache: tempfile::tempdir().unwrap(),
        };
        f.host(&["init", "-q", "-b", "main"]);
        f.host(&[
            "remote",
            "add",
            "origin",
            "https://example.invalid/repo.git",
        ]);
        fs::write(f.repo.join("list.txt"), LIST).unwrap();
        fs::write(f.repo.join("earlier.txt"), "old\n").unwrap();
        fs::write(f.repo.join("notes.txt"), "notes\n").unwrap();
        f.host(&["add", "."]);
        f.host(&["commit", "-qm", "base"]);
        f.host(&["branch", "other"]);
        f.host(&["checkout", "-q", "other"]);
        fs::write(f.repo.join("other.txt"), "other branch\n").unwrap();
        f.host(&["add", "other.txt"]);
        f.host(&["commit", "-qm", "other"]);
        f.host(&["checkout", "-q", "main"]);
        let base = f.host(&["rev-parse", "main"]);
        f.host(&["worktree", "add", "-qb", "cortex/check", "../task"]);
        // The earlier, good edit of the task, already committed on its branch.
        fs::write(f.tree.join("earlier.txt"), "improved\n").unwrap();
        f.git_in(&f.tree, &["commit", "-qam", "earlier edit"]);
        // The main checkout has work of its own that the task must never see or touch.
        fs::write(f.repo.join("notes.txt"), "main checkout draft\n").unwrap();
        fs::write(f.repo.join("main-only.txt"), "untracked in main\n").unwrap();
        // The task's uncommitted work: a good edit and a list both sorted and extended.
        fs::write(f.tree.join("notes.txt"), "notes\ngood task note\n").unwrap();
        fs::write(f.tree.join("list.txt"), SORTED_AND_GOOD).unwrap();
        Some(Self { base, ..f })
    }

    fn git_in(&self, dir: &Path, args: &[&str]) -> String {
        let out = super::host_git_at(dir)
            .args(["-c", "user.name=test", "-c", "user.email=test"])
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "{args:?}: {out:?}");
        String::from_utf8(out.stdout).unwrap().trim_end().to_owned()
    }

    fn host(&self, args: &[&str]) -> String {
        self.git_in(&self.repo, args)
    }

    /// Runs `line` in the task's bubblewrap sandbox with the task Git, as a foreground command.
    fn run(&self, line: &str) -> Output {
        let spec = TaskShell {
            worktree: &self.tree,
            made_here: true,
            workdir: &self.tree,
            network: false,
            program: Program::Shell(line),
            timeout_secs: 30,
            checked: Checked::default(),
            packages: None,
        };
        let view = Linked::prepare(
            &self.repo,
            &self.tree,
            "cortex/check",
            &self.base,
            &self.repo,
        )
        .unwrap();
        let mut args = bwrap_args(
            &spec,
            spec.check(spec.worktree, self.cache.path())
                .unwrap()
                .as_ref()
                .map(KeptGit::path),
            self.cache.path(),
            system_mounts(&host_entry),
        );
        add_mounts(&mut args, view.mounts());
        let out = Command::new("bwrap")
            .env_clear()
            .envs(environment(&self.tree))
            .args(args)
            .output()
            .unwrap();
        view.finish().unwrap();
        out
    }

    /// The branches, the main checkout and the task's earlier commit are as they were.
    fn assert_host_untouched(&self, task_head: &str) {
        assert_eq!(
            self.host(&["for-each-ref", "--format=%(refname)", "refs/heads"]),
            "refs/heads/cortex/check\nrefs/heads/main\nrefs/heads/other"
        );
        assert_eq!(self.host(&["rev-parse", "main"]), self.base);
        assert_eq!(self.host(&["show", "other:other.txt"]), "other branch");
        assert_eq!(self.host(&["rev-parse", "cortex/check"]), task_head);
        assert_eq!(self.host(&["show", "cortex/check:earlier.txt"]), "improved");
        assert_eq!(
            self.host(&["status", "--porcelain"]),
            " M notes.txt\n?? main-only.txt"
        );
        assert_eq!(
            fs::read_to_string(self.repo.join("notes.txt")).unwrap(),
            "main checkout draft\n"
        );
        assert_eq!(self.host(&["symbolic-ref", "HEAD"]), "refs/heads/main");
        self.host(&["fsck", "--strict"]);
    }
}

fn text(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn status_and_diff_show_only_the_task() {
    let Some(f) = Fixture::new() else { return };
    let head = f.host(&["rev-parse", "cortex/check"]);
    let out = f.run(
        "git status --porcelain --branch; echo ===; git diff --stat; echo ===; \
         git diff HEAD~1 --name-only; echo ===; git branch -a",
    );
    assert!(out.status.success(), "{out:?}");
    let parts: Vec<_> = text(&out).split("===\n").map(str::to_owned).collect();
    assert_eq!(
        parts[0], "## cortex/check\n M list.txt\n M notes.txt\n",
        "{out:?}"
    );
    assert!(parts[1].contains("list.txt") && parts[1].contains("notes.txt"));
    assert!(!parts[1].contains("main-only") && !parts[1].contains("other.txt"));
    // The earlier commit of the task is in its history.
    assert_eq!(parts[2], "earlier.txt\nlist.txt\nnotes.txt\n");
    assert_eq!(parts[3], "* cortex/check\n");
    f.assert_host_untouched(&head);
}

#[test]
fn restores_only_the_unwanted_reordering_in_a_linked_worktree() {
    let Some(f) = Fixture::new() else { return };
    let head = f.host(&["rev-parse", "cortex/check"]);
    // The reordering is the first hunk: keep it alone and apply it in reverse, as an agent
    // without an interactive `git checkout -p` would.
    let out = f.run(
        "set -e; git diff list.txt > /tmp/all.patch; \
         awk '/^@@/{n++} n<2' /tmp/all.patch > /tmp/sort.patch; \
         git apply -R /tmp/sort.patch; git diff --stat",
    );
    assert!(out.status.success(), "{out:?}");
    assert_eq!(
        fs::read_to_string(f.tree.join("list.txt")).unwrap(),
        ONLY_GOOD
    );
    assert_eq!(
        fs::read_to_string(f.tree.join("notes.txt")).unwrap(),
        "notes\ngood task note\n"
    );
    // Restoring a whole file keeps the other file's edit and the earlier commit.
    let out =
        f.run("set -e; git restore list.txt; git checkout -- list.txt; git status --porcelain");
    assert!(out.status.success(), "{out:?}");
    assert_eq!(text(&out), " M notes.txt\n");
    assert_eq!(fs::read_to_string(f.tree.join("list.txt")).unwrap(), LIST);
    assert_eq!(
        fs::read_to_string(f.tree.join("notes.txt")).unwrap(),
        "notes\ngood task note\n"
    );
    assert_eq!(
        fs::read_to_string(f.tree.join("earlier.txt")).unwrap(),
        "improved\n"
    );
    f.assert_host_untouched(&head);
}

#[test]
fn restores_preserve_the_earlier_edit_other_branch_and_main_checkout() {
    let Some(f) = Fixture::new() else { return };
    let head = f.host(&["rev-parse", "cortex/check"]);
    // Even forceful commands stay in the task: a hard reset, a checkout of the base, and
    // attempts to move or delete the other branches only reach the command's own Git.
    let out = f.run(
        "git checkout main -- . ; git checkout other -- other.txt; git branch -D main; \
         git branch -f other HEAD; git update-ref -d refs/heads/main; \
         git reset -q --hard HEAD; git status --porcelain; true",
    );
    assert!(out.status.success(), "{out:?}");
    assert_eq!(text(&out), "");
    assert_eq!(
        fs::read_to_string(f.tree.join("earlier.txt")).unwrap(),
        "improved\n"
    );
    assert!(!f.tree.join("other.txt").exists());
    f.assert_host_untouched(&head);
}

#[test]
fn paths_outside_the_task_are_refused() {
    let Some(f) = Fixture::new() else { return };
    let head = f.host(&["rev-parse", "cortex/check"]);
    let main = f.repo.display().to_string();
    for line in [
        "git restore ../main/notes.txt".to_owned(),
        "git checkout -- /etc/hostname".to_owned(),
        "git diff -- ../main".to_owned(),
        format!("git -C {main} status"),
        format!("git --git-dir={main}/.git --work-tree={main} status"),
        format!("git --git-dir={main}/.git checkout -- notes.txt"),
        format!("cat {main}/notes.txt"),
        format!("ls -A {main}/.git"),
    ] {
        let out = f.run(&line);
        assert!(!out.status.success(), "{line}: {out:?}");
        assert!(!text(&out).contains("main checkout draft"), "{line}");
    }
    f.assert_host_untouched(&head);
    assert_eq!(
        fs::read_to_string(f.tree.join("notes.txt")).unwrap(),
        "notes\ngood task note\n"
    );
}

#[test]
fn no_general_access_to_the_host_git() {
    let Some(f) = Fixture::new() else { return };
    let head = f.host(&["rev-parse", "cortex/check"]);
    // The command's Git is a throwaway repository: its config, refs and hooks are not the host's,
    // and the shared objects are read-only.
    let out = f.run(
        "echo $GIT_DIR; git rev-parse --verify -q refs/heads/other || echo no-other; \
         git config --get remote.origin.url || echo no-remote; \
         touch /task-history/probe 2>/dev/null || echo objects-read-only; \
         git worktree list | wc -l; git stash list | wc -l",
    );
    assert!(out.status.success(), "{out:?}");
    assert_eq!(
        text(&out),
        "/task-git\nno-other\nno-remote\nobjects-read-only\n1\n0\n"
    );
    f.assert_host_untouched(&head);
}
