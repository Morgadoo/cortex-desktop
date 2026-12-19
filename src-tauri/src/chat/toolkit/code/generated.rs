//! Files that tools make while they build or test, which a review would only show as noise:
//! bytecode, test and linter caches, installed packages. The review sets new ones apart, and a
//! commit leaves them out; what the repository's `.gitignore` covers git already hides.

use std::path::Path;

/// Only ordinary checkouts retain the local cache-tag convention. In a linked
/// worktree both the tag and the files it claims to describe are task inputs.
pub(super) fn is_generated(dir: &Path, path: &str) -> bool {
    if cortex_machines::task_shell::generated_path(path) {
        return true;
    }
    if !dir.join(".git").is_dir() {
        return false;
    }
    let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
    let Some((_, folders)) = parts.split_last() else {
        return false;
    };
    let mut at = dir.to_path_buf();
    folders.iter().any(|folder| {
        at.push(folder);
        at.join("CACHEDIR.TAG").is_file()
    })
}

/// A task is a linked checkout. Only classify paths from Git's untracked list here:
/// a project can deliberately version its distribution or other build products.
pub(super) fn untracked_output(dir: &Path, path: &str) -> bool {
    is_generated(dir, path)
        || (dir.join(".git").is_file()
            && path.rsplit_once('/').is_some_and(|(parents, _)| {
                parents.split('/').any(|p| matches!(p, "target" | "dist"))
            }))
}

/// `paths` split into those to review and those a tool made.
pub(super) fn split<'a>(
    dir: &Path,
    paths: impl Iterator<Item = &'a str>,
) -> (Vec<&'a str>, Vec<String>) {
    let mut shown = Vec::new();
    let mut generated = Vec::new();
    for path in paths {
        if untracked_output(dir, path) {
            generated.push(path.to_string());
        } else {
            shown.push(path);
        }
    }
    (shown, generated)
}

#[cfg(test)]
mod tests {
    use super::super::testing::{out, sh};
    use super::super::{changes, commit};
    use std::process::Command;

    #[test]
    fn what_tools_made_stays_out_of_the_review_and_the_commit() {
        if Command::new("git").arg("--version").output().is_err() {
            return;
        }
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let write = |path: &str, text: &str| {
            let full = dir.join(path);
            std::fs::create_dir_all(full.parent().unwrap()).unwrap();
            std::fs::write(full, text).unwrap();
        };
        sh(dir, &["init", "-q", "-b", "main"]);
        // `commit` uses the repository's own identity; CI machines have none.
        sh(dir, &["config", "user.name", "Ana"]);
        sh(dir, &["config", "user.email", "ana@example.com"]);
        write("calc.py", "def soma(a, b):\n    return a - b\n");
        write(".gitignore", "*.log\n");
        sh(dir, &["add", "."]);
        sh(dir, &["commit", "-q", "-m", "first"]);
        write("calc.py", "def soma(a, b):\n    return a + b\n");
        write("test_new.py", "import calc\n");
        write("__pycache__/calc.cpython-315.pyc", "\0bytes");
        write(".pytest_cache/v/cache/lastfailed", "{}");
        write("node_modules/left-pad/index.js", "module.exports = 1;\n");
        write(
            "build/target/CACHEDIR.TAG",
            "Signature: 8a477f597d28d172789f06886806bc55\n",
        );
        write("build/target/debug/calc", "\0elf");
        // A source folder named like a cache, without the tag, is the user's.
        write("target/notes.md", "mine\n");
        write("run.log", "ignored by .gitignore\n");

        let c = changes(dir.to_str().unwrap()).unwrap();
        let mut shown: Vec<&str> = c.files.iter().map(|f| f.path.as_str()).collect();
        shown.sort_unstable();
        assert_eq!(shown, ["calc.py", "target/notes.md", "test_new.py"]);
        let mut generated = c.generated.clone();
        generated.sort();
        assert_eq!(
            generated,
            [
                ".pytest_cache/v/cache/lastfailed",
                "__pycache__/calc.cpython-315.pyc",
                "build/target/CACHEDIR.TAG",
                "build/target/debug/calc",
                "node_modules/left-pad/index.js",
            ]
        );
        assert!(!c.diff.contains("__pycache__") && !c.diff.contains("node_modules"));

        commit(dir.to_str().unwrap(), "Fix soma").unwrap();
        let committed = out(dir, &["show", "--name-only", "--format=", "HEAD"]);
        let mut committed: Vec<&str> = committed.lines().collect();
        committed.sort_unstable();
        assert_eq!(committed, ["calc.py", "target/notes.md", "test_new.py"]);
        // They are still there, untracked, and still set apart.
        assert_eq!(changes(dir.to_str().unwrap()).unwrap().generated.len(), 5);
    }
}
