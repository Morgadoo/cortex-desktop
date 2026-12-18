//! Files that tools make while they build or test, which a review would only show as noise:
//! bytecode, test and linter caches, installed packages. The review sets new ones apart, and a
//! commit leaves them out; what the repository's `.gitignore` covers git already hides.

use std::path::Path;

/// Folders that only tools write, by name, wherever they are.
const FOLDERS: &[&str] = &[
    "__pycache__",
    ".pytest_cache",
    ".mypy_cache",
    ".ruff_cache",
    ".hypothesis",
    ".tox",
    ".nox",
    ".venv",
    "node_modules",
    ".next",
    ".turbo",
    ".parcel-cache",
    ".gradle",
];

/// Files that only tools write, by name.
const FILES: &[&str] = &[".DS_Store", ".coverage"];

/// Endings of compiled files that are never sources.
const ENDINGS: &[&str] = &[".pyc", ".pyo"];

/// Whether `path`, relative to the worktree `dir`, is a file a tool made. Besides the names
/// above, any folder that says it is a cache with a `CACHEDIR.TAG` file (Cargo's `target`, among
/// others) counts, so a source folder that happens to be called `target` still shows.
pub(super) fn is_generated(dir: &Path, path: &str) -> bool {
    let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
    let Some((name, folders)) = parts.split_last() else {
        return false;
    };
    if FILES.contains(name) || ENDINGS.iter().any(|e| name.ends_with(e)) {
        return true;
    }
    let mut at = dir.to_path_buf();
    folders.iter().any(|folder| {
        at.push(folder);
        FOLDERS.contains(folder) || at.join("CACHEDIR.TAG").is_file()
    })
}

/// `paths` split into those to review and those a tool made.
pub(super) fn split<'a>(
    dir: &Path,
    paths: impl Iterator<Item = &'a str>,
) -> (Vec<&'a str>, Vec<String>) {
    let mut shown = Vec::new();
    let mut generated = Vec::new();
    for path in paths {
        if is_generated(dir, path) {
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

        let c = changes(dir.to_str().unwrap());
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
        assert_eq!(changes(dir.to_str().unwrap()).generated.len(), 5);
    }
}
