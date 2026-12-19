//! Two code tasks of one repository that changed the same file (change
//! `parallel-work-clarity`): the Changes panel of one says so, calmly, before the user merges
//! work that will conflict. It never blocks: each task keeps its own worktree and branch, and
//! the user decides which goes in first.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::Serialize;
use serde_json::Value;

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
            .filter(|f| !f.is_empty() && !super::generated::untracked_output(dir, f))
            .map(str::to_string),
    );
    Some(files)
}

/// A catalog is keyed by the string itself. Its locale-dependent sort order need not match
/// Rust's, but duplicates and changes to the relative order of shared entries are ambiguous.
fn catalog(values: &[Value]) -> Option<BTreeMap<&str, usize>> {
    let mut positions = BTreeMap::new();
    for (index, value) in values.iter().enumerate() {
        if positions.insert(value.as_str()?, index).is_some() {
            return None;
        }
    }
    Some(positions)
}

fn same_order(values: &[Value], positions: &BTreeMap<&str, usize>) -> bool {
    values
        .iter()
        .filter_map(|v| positions.get(v.as_str()?))
        .is_sorted()
}

fn compatible_json(base: &Value, a: &Value, b: &Value) -> bool {
    match (base, a, b) {
        (Value::Object(base), Value::Object(a), Value::Object(b)) => {
            // Absence is distinct from JSON null, including when one side deleted a key.
            base.keys().chain(a.keys()).chain(b.keys()).all(|key| {
                let (old, left, right) = (base.get(key), a.get(key), b.get(key));
                left == right || left == old || right == old
            })
        }
        (Value::Array(base), Value::Array(a), Value::Array(b)) => {
            let (Some(old), Some(left), Some(_)) = (catalog(base), catalog(a), catalog(b)) else {
                return false;
            };
            same_order(a, &old) && same_order(b, &old) && same_order(b, &left)
        }
        _ => false,
    }
}

fn compatible_edits(a: &CodeTask, b: &CodeTask, path: &str) -> Option<bool> {
    if !path.ends_with(".json") || path.contains('\u{fffd}') {
        return None;
    }
    // Both text helpers replace invalid UTF-8. Never infer compatibility from a lossy read.
    let parse = |text: String| {
        if text.contains('\u{fffd}') {
            return None;
        }
        serde_json::from_str(&text).ok()
    };
    let current = |task: &CodeTask| {
        let file = Path::new(&task.worktree).join(path);
        if !file.symlink_metadata().ok()?.is_file() {
            return None;
        }
        parse(super::read_file(&task.worktree, path).ok()?)
    };
    let (left, right) = (current(a)?, current(b)?);
    let dir = Path::new(&a.worktree);
    let base = if a.base_commit == b.base_commit {
        a.base_commit.clone()
    } else {
        git(dir, &["merge-base", &a.base_commit, &b.base_commit])?
    };
    // Apply the workspace reader's limit to the Git blob too, before buffering it.
    let blob = format!("{}:{path}", base.trim());
    let size = git(dir, &["cat-file", "-s", &blob])?;
    if size.trim().parse::<u64>().ok()? > super::MAX_FILE_BYTES {
        return None;
    }
    let original = parse(git(dir, &["cat-file", "blob", &blob])?)?;
    Some(compatible_json(&original, &left, &right))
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
            let files: Vec<String> = mine
                .intersection(&theirs)
                .filter(|path| compatible_edits(task, &other, path) != Some(true))
                .cloned()
                .collect();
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
    use crate::chat::code::tasks::tests::World;
    use serde_json::json;
    use std::process::Command;

    #[test]
    fn only_incompatible_or_uncertain_files_reach_the_note() {
        let w = World::new().unwrap();
        let write = |dir: &Path, path, text: &str| std::fs::write(dir.join(path), text).unwrap();
        write(&w.repo, "labels.json", r#"{"old":null}"#);
        write(&w.repo, "list.json", r#"["a","z"]"#);
        run(&w.repo, &["add", "."]);
        run(&w.repo, &["commit", "-qm", "base"]);
        let repo = w.add();
        let a = w.task(&repo, "first");
        let b = w.task(&repo, "second");
        let (left, right) = (Path::new(&a.worktree), Path::new(&b.worktree));
        write(left, "labels.json", r#"{"old":null,"a":1}"#);
        write(left, "list.json", r#"["a","b","z"]"#);
        run(left, &["commit", "-qam", "first edits"]);
        write(right, "labels.json", r#"{"old":null,"b":2}"#);
        write(right, "list.json", r#"["a","c","z"]"#);
        assert!(overlaps(&w.config, &a).is_empty());

        write(left, "a.txt", "left");
        write(right, "a.txt", "right");
        assert_eq!(overlaps(&w.config, &a)[0].files, ["a.txt"]);
        for text in [r#"{"old":null,"a":2}"#, "{"] {
            write(right, "labels.json", text);
            assert_eq!(overlaps(&w.config, &a)[0].files, ["a.txt", "labels.json"]);
        }
        std::fs::remove_file(right.join("labels.json")).unwrap();
        assert_eq!(overlaps(&w.config, &a)[0].files, ["a.txt", "labels.json"]);
    }

    #[test]
    fn deletion_conflicts_with_an_edit_and_arrays_must_look_like_catalogs() {
        let base = json!({"a":null});
        let edit = json!({"a":1});
        assert!(!compatible_json(&base, &json!({}), &edit));
        assert!(compatible_json(&base, &edit, &edit));
        assert!(compatible_json(&base, &json!({}), &json!({"a":null,"b":2})));
        let list = json!(["a", "b"]);
        for bad in [json!(["a", "a"]), json!(["b", "a"]), json!([1]), json!({})] {
            assert!(!compatible_json(&list, &bad, &list));
        }
    }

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
