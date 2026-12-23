//! A temporary repository for the tests of a task's PR, merge and cleanup: `app` (one commit on
//! `main`, checked out, with a git identity), a local bare remote `origin`, the app's config and
//! worktrees folders, and fake forge CLIs written as scripts.

use std::path::{Path, PathBuf};
use std::process::Command;

use super::{add_repo, create_task, CodeTask, Forges, PickedFolders, Repo};

/// Git in `dir`; asserts it succeeded.
pub(super) fn sh(dir: &Path, args: &[&str]) {
    let status = cortex_machines::task_shell::host_git_at(dir)
        .args(args)
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@t")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@t")
        .output()
        .unwrap()
        .status;
    assert!(status.success(), "git {args:?} in {}", dir.display());
}

/// Git's output in `dir`, trimmed; empty when it failed.
pub(super) fn out(dir: &Path, args: &[&str]) -> String {
    let o = cortex_machines::task_shell::host_git_at(dir)
        .args(args)
        .output()
        .unwrap();
    String::from_utf8_lossy(&o.stdout).trim().to_string()
}

pub(super) struct World {
    pub base: tempfile::TempDir,
    pub repo: PathBuf,
    pub remote: PathBuf,
    pub config: PathBuf,
    pub worktrees: PathBuf,
    pub approved: Vec<crate::tools::allowed_folder::AllowedFolder>,
}

impl World {
    /// The world, with `origin` when `remote`; `None` where git is missing.
    pub(super) fn new(remote: bool) -> Option<Self> {
        Command::new("git").arg("--version").output().ok()?;
        let base = tempfile::tempdir().unwrap();
        let root = base.path().canonicalize().unwrap();
        let repo = root.join("projects").join("app");
        std::fs::create_dir_all(&repo).unwrap();
        sh(&repo, &["init", "-q", "-b", "main"]);
        sh(&repo, &["config", "user.name", "Ana"]);
        sh(&repo, &["config", "user.email", "ana@example.com"]);
        std::fs::write(repo.join("a.txt"), "one\ntwo\nthree\n").unwrap();
        sh(&repo, &["add", "."]);
        sh(&repo, &["commit", "-qm", "first"]);
        let bare = root.join("remote.git");
        if remote {
            sh(
                &root,
                &["init", "-q", "--bare", "-b", "main", bare.to_str().unwrap()],
            );
            sh(&repo, &["remote", "add", "origin", bare.to_str().unwrap()]);
            sh(&repo, &["push", "-q", "-u", "origin", "main"]);
        }
        let config = root.join("config");
        std::fs::create_dir_all(&config).unwrap();
        Some(Self {
            base,
            approved: vec![repo.clone().into()],
            repo,
            remote: bare,
            config,
            worktrees: root.join("local-data").join("worktrees"),
        })
    }

    pub(super) fn add(&self) -> Repo {
        add_repo(
            &self.config,
            &self.approved,
            &PickedFolders::default(),
            self.repo.to_str().unwrap(),
        )
        .unwrap()
    }

    pub(super) fn task(&self, repo: &Repo, title: &str) -> CodeTask {
        create_task(
            &self.config,
            &self.worktrees,
            &self.approved,
            &repo.id,
            title,
        )
        .unwrap()
    }

    /// Writes `file` in `dir` and commits it there.
    pub(super) fn commit(&self, dir: &Path, file: &str, text: &str, message: &str) {
        std::fs::write(dir.join(file), text).unwrap();
        sh(dir, &["add", "-A"]);
        sh(dir, &["commit", "-qm", message]);
    }

    /// An executable script `name` with `body` (after `#!/bin/sh`).
    #[cfg(unix)]
    pub(super) fn script(&self, name: &str, body: &str) -> PathBuf {
        use std::os::unix::fs::PermissionsExt as _;
        let path = self.base.path().join(name);
        std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    /// Forges whose CLIs do not exist.
    pub(super) fn no_forges(&self) -> Forges {
        Forges {
            gh: "/nonexistent/gh".into(),
            glab: "/nonexistent/glab".into(),
        }
    }
}
