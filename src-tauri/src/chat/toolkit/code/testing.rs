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

/// The files of `folder` that are opened while `work` runs, without its Git folder.
#[cfg(target_os = "linux")]
pub(super) fn opened(folder: &Path, work: impl FnOnce()) -> Vec<String> {
    use rustix::fs::inotify::{add_watch, init, CreateFlags, ReadFlags, Reader, WatchFlags};
    let watch = init(CreateFlags::NONBLOCK | CreateFlags::CLOEXEC).unwrap();
    let mut folders = vec![folder.to_path_buf()];
    while let Some(folder) = folders.pop() {
        add_watch(&watch, &folder, WatchFlags::OPEN).unwrap();
        for entry in std::fs::read_dir(&folder).unwrap().map(Result::unwrap) {
            if entry.file_type().unwrap().is_dir() && entry.file_name() != ".git" {
                folders.push(entry.path());
            }
        }
    }
    work();
    let mut space = [std::mem::MaybeUninit::uninit(); 4096];
    let mut events = Reader::new(&watch, &mut space);
    let mut names = Vec::new();
    while let Ok(event) = events.next() {
        // Listing the folders above opened each of them.
        if let Some(name) = event.file_name() {
            let name = name.to_string_lossy();
            if !event.events().contains(ReadFlags::ISDIR) && name != ".git" {
                names.push(name.into_owned());
            }
        }
    }
    names.sort_unstable();
    names.dedup();
    names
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

    /// Clones the repository again without the contents of older files, as `--filter` does.
    pub(super) fn make_partial(&self) {
        let root = self.base.path().canonicalize().unwrap();
        for allow in ["uploadpack.allowFilter", "uploadpack.allowAnySHA1InWant"] {
            sh(&self.remote, &["--git-dir=.", "config", allow, "true"]);
        }
        std::fs::remove_dir_all(&self.repo).unwrap();
        let (from, here) = (self.partial_from(), self.repo.to_str().unwrap());
        sh(&root, &["clone", "-q", "--filter=blob:none", &from, here]);
        sh(&self.repo, &["config", "user.name", "Ana"]);
        sh(&self.repo, &["config", "user.email", "ana@example.com"]);
    }

    /// The address that [`World::make_partial`] clones: Git filters nothing by a plain path.
    pub(super) fn partial_from(&self) -> String {
        format!("file://{}", self.remote.display())
    }

    /// What `dir` has not got of its history, without asking the server for it.
    pub(super) fn missing(&self, dir: &Path) -> usize {
        let all = ["rev-list", "--objects", "--all", "--missing=print"];
        let all = out(dir, &all);
        all.lines().filter(|line| line.starts_with('?')).count()
    }

    /// Somebody else commits `files` to `branch`, one commit each, and `dir` pulls them: only the
    /// last of each name comes with its content.
    pub(super) fn pulls(&self, dir: &Path, branch: &str, files: &[(&str, &str)]) {
        let other = self.base.path().canonicalize().unwrap().join("other");
        let there = other.to_str().unwrap();
        sh(dir, &["push", "-q", "origin", branch]);
        let clone = ["clone", "-q", "-b", branch, &self.partial_from(), there];
        sh(self.base.path(), &clone);
        for (name, text) in files {
            self.commit(&other, name, text, "Theirs");
        }
        sh(&other, &["push", "-q"]);
        sh(dir, &["pull", "-q", "--ff-only", "origin", branch]);
    }

    /// The one address that a push goes to, as the person agreed.
    pub(super) fn to(&self) -> Vec<String> {
        vec![self.remote.to_str().unwrap().into()]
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
        let path = self.base.path().join(name);
        cortex_machines::testing::program(&path, &format!("#!/bin/sh\n{body}\n"));
        path
    }

    /// Forges whose CLIs do not exist.
    pub(super) fn no_forges(&self) -> Forges {
        Forges {
            gh: "/nonexistent/gh".into(),
            glab: "/nonexistent/glab".into(),
            may: None,
        }
    }
}
