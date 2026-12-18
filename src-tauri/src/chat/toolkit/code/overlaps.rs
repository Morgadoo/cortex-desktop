//! Two code tasks of one repository that changed the same file (change
//! `parallel-work-clarity`): the Changes panel of one says so, calmly, before the user merges
//! work that will conflict. It never blocks: each task keeps its own worktree and branch, and
//! the user decides which goes in first.

use std::collections::BTreeSet;
use std::path::Path;

use serde::Serialize;

use super::{git, list_tasks, CodeTask, TaskState};

/// Another active task of the same repository and the files both changed since their bases.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TaskOverlap {
    pub task_id: String,
    pub title: String,
    /// Paths relative to the repository, sorted.
    pub files: Vec<String>,
}

/// The files the worktree at `dir` changed since `base`: committed, uncommitted and new ones,
/// as paths relative to the repository. `None` when git cannot tell.
pub(crate) fn changed_files(dir: &Path, base: &str) -> Option<BTreeSet<String>> {
    let mut files: BTreeSet<String> = git(dir, &["diff", "--name-only", "-z", base, "--"])?
        .split('\0')
        .filter(|f| !f.is_empty())
        .map(str::to_string)
        .collect();
    let untracked = git(dir, &["ls-files", "-z", "--others", "--exclude-standard"])?;
    files.extend(
        untracked
            .split('\0')
            .filter(|f| !f.is_empty())
            .map(str::to_string),
    );
    Some(files)
}

/// The other active tasks of `task`'s repository that changed a file `task` changed too.
pub(crate) fn overlaps(config_dir: &Path, task: &CodeTask) -> Vec<TaskOverlap> {
    let Some(mine) = changed_files(Path::new(&task.worktree), &task.base_commit) else {
        return Vec::new();
    };
    if mine.is_empty() {
        return Vec::new();
    }
    let mut out: Vec<TaskOverlap> = list_tasks(config_dir, Some(&task.repo_id))
        .into_iter()
        .filter(|other| other.id != task.id && other.state == TaskState::Active)
        .filter_map(|other| {
            let theirs = changed_files(Path::new(&other.worktree), &other.base_commit)?;
            let files: Vec<String> = mine.intersection(&theirs).cloned().collect();
            (!files.is_empty()).then_some(TaskOverlap {
                task_id: other.id,
                title: other.title,
                files,
            })
        })
        .collect();
    out.sort_by(|a, b| a.title.cmp(&b.title));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    fn run(dir: &Path, args: &[&str]) {
        let ok = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .env("GIT_AUTHOR_NAME", "t")
            .env("GIT_AUTHOR_EMAIL", "t@example.invalid")
            .env("GIT_COMMITTER_NAME", "t")
            .env("GIT_COMMITTER_EMAIL", "t@example.invalid")
            .status()
            .expect("git runs")
            .success();
        assert!(ok, "git {args:?}");
    }

    #[test]
    fn changed_files_are_committed_uncommitted_and_new_ones() {
        let tmp = tempfile::tempdir().expect("temp dir");
        let dir = tmp.path();
        run(dir, &["init", "-q"]);
        std::fs::write(dir.join("a.py"), "a\n").expect("write");
        std::fs::write(dir.join("b.py"), "b\n").expect("write");
        run(dir, &["add", "."]);
        run(dir, &["commit", "-qm", "base"]);
        let base = git(dir, &["rev-parse", "HEAD"]).expect("head");
        let base = base.trim();
        assert_eq!(changed_files(dir, base), Some(BTreeSet::new()));
        std::fs::write(dir.join("a.py"), "a2\n").expect("write");
        run(dir, &["commit", "-qam", "edit a"]);
        std::fs::write(dir.join("b.py"), "b2\n").expect("write");
        std::fs::write(dir.join("new file.py"), "n\n").expect("write");
        let files = changed_files(dir, base).expect("files");
        assert_eq!(
            files.into_iter().collect::<Vec<_>>(),
            vec!["a.py", "b.py", "new file.py"]
        );
    }
}
