//! A new worktree's build folders (change `dogfood-fixes-1`): git gives a worktree only the
//! tracked files, so it has no `node_modules`, no `target` and no `.venv`, and the task's sandbox
//! has no network to fetch them. In the dogfood the project's checks could not run, and the
//! model wrote its own build shim instead. These folders are copied from the main checkout as
//! clones (a reflink on Btrfs and XFS, `clonefile` on APFS): instant, and no disk is used until a
//! file changes. Linux falls back to independent copies for dependencies. Rust build output is never walked.
//!
//! Only folders git ignores in the main checkout are cloned, and only into a worktree that does
//! not have them: tracked files are never touched. Their contents come from the user's own
//! checkout, so nothing new is trusted.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::chat::error::ChatError;

/// The folders worth cloning: dependencies that a project's checks need.
const FOLDERS: &[&str] = &["node_modules", ".venv"];

/// Where to look for them: the checkout's top, and one level down (`app/.venv`,
/// `web/node_modules`).
fn candidates(repo: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut look = |dir: &Path| {
        for name in FOLDERS {
            let path = dir.join(name);
            if path.is_dir() && !path.is_symlink() {
                found.push(path);
            }
        }
    };
    look(repo);
    if let Ok(entries) = std::fs::read_dir(repo) {
        let mut dirs: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.is_dir()
                    && !p.is_symlink()
                    && p.file_name().and_then(|n| n.to_str()).is_some_and(|n| {
                        !n.starts_with('.') && n != "target" && !FOLDERS.contains(&n)
                    })
            })
            .collect();
        dirs.sort();
        for dir in dirs {
            look(&dir);
        }
    }
    found
}

/// Whether git ignores `path` in `repo`, so cloning it cannot shadow a tracked file.
fn ignored(repo: &Path, path: &Path) -> bool {
    cortex_machines::task_shell::host_git()
        .arg("-C")
        .arg(repo)
        .args(["check-ignore", "-q", "--"])
        .arg(path)
        .status()
        .is_ok_and(|s| s.success())
}

/// Use only the personal exclude files here. A project .gitignore on the whole
/// dependency folder otherwise masks private rules on individual files inside it.
pub(super) fn private(repo: &Path, path: &Path) -> bool {
    use cortex_machines::task_shell::{host_git, private_excludes};
    let Ok(files) = private_excludes(&repo.join(".git")) else {
        return true;
    };
    if files.is_empty() {
        return false;
    }
    let mut cmd = host_git();
    cmd.arg("-C")
        .arg(repo)
        .args(["ls-files", "--ignored", "--others"]);
    for file in files.into_iter().rev() {
        cmd.arg("--exclude-from").arg(file);
    }
    cmd.arg("--")
        .arg(path)
        .output()
        .map_or(true, |out| !out.status.success() || !out.stdout.is_empty())
}

/// A copied link must not let a later host-side setup command write back into the checkout.
/// Keep relative links within the repository (including npm's .bin), and system Python interpreters.
fn safe_contents(root: &Path, dir: &Path) -> bool {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return false;
    };
    for entry in entries {
        let Ok(entry) = entry else { return false };
        let name = entry.file_name();
        if matches!(
            name.to_str(),
            Some(
                ".git"
                    | ".git-credentials"
                    | ".env"
                    | ".ssh"
                    | ".gnupg"
                    | ".npmrc"
                    | ".netrc"
                    | "credentials.toml"
            )
        ) {
            return false;
        }
        let Ok(kind) = entry.file_type() else {
            return false;
        };
        let path = entry.path();
        if kind.is_symlink() {
            let Ok(link) = path.read_link() else {
                return false;
            };
            let Ok(real) = path.canonicalize() else {
                return false;
            };
            if !(real.starts_with(root)
                && link.is_relative()
                && !real.starts_with(root.join(".git"))
                && path.parent().unwrap().strip_prefix(root).is_ok_and(|base| {
                    let mut depth = base.components().count();
                    for c in link.components() {
                        match c {
                            std::path::Component::ParentDir if depth == 0 => return false,
                            std::path::Component::ParentDir => depth -= 1,
                            std::path::Component::Normal(_) => depth += 1,
                            _ => (),
                        }
                    }
                    true
                })
                || real.starts_with("/usr/bin") && real.is_file())
            {
                return false;
            }
        } else if !(kind.is_file() || kind.is_dir() && safe_contents(root, &path)) {
            return false;
        }
    }
    true
}

/// Clones `from` to `to` sharing blocks, or fails without leaving a partial copy.
fn clone_dir(from: &Path, to: &Path) -> Result<(), ChatError> {
    let mut command = if cfg!(target_os = "macos") {
        // APFS: `-c` asks for clonefile(2), and fails where it cannot.
        let mut c = Command::new("cp");
        c.args(["-c", "-R", "-p"]);
        c
    } else if cfg!(target_os = "linux") {
        let mut c = Command::new("cp");
        c.args(["-a", "--reflink=auto"]);
        c
    } else {
        // Windows: ReFS block cloning is rare on desktops; a full copy is too slow and too big.
        return Err(ChatError::Internal(
            "this file system cannot clone folders".into(),
        ));
    };
    let status = command
        .arg(from)
        .arg(to)
        .status()
        .map_err(|e| ChatError::Internal(e.to_string()))?;
    if status.success() {
        Ok(())
    } else {
        let _ = std::fs::remove_dir_all(to);
        Err(ChatError::Internal(
            "the file system cannot clone it".into(),
        ))
    }
}

/// Clones the main checkout's ignored build folders into the new worktree; returns the ones it
/// gave, relative to the worktree (`web/node_modules`).
pub(in crate::chat) fn seed(repo: &Path, worktree: &Path) -> Vec<String> {
    let mut seeded = Vec::new();
    for from in candidates(repo) {
        let Ok(relative) = from.strip_prefix(repo) else {
            continue;
        };
        let to = worktree.join(relative);
        if to.symlink_metadata().is_ok()
            || !to.parent().is_some_and(|p| p.is_dir() && !p.is_symlink())
            || !ignored(repo, &from)
            || private(repo, &from)
            || !safe_contents(repo, &from)
        {
            continue;
        }
        match clone_dir(&from, &to) {
            Ok(()) => seeded.push(relative.to_string_lossy().replace('\\', "/")),
            Err(e) => log::info!("not cloning {} into the task: {e}", relative.display()),
        }
    }
    seeded
}

#[cfg(test)]
mod tests {
    use super::*;

    fn git(dir: &Path, args: &[&str]) {
        let ok = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .status()
            .unwrap()
            .success();
        assert!(ok, "git {args:?}");
    }

    /// A repository with an ignored `node_modules`, an ignored nested `app/target`, and a
    /// tracked `vendor/target` that must never be copied over.
    fn repo() -> tempfile::TempDir {
        let repo = tempfile::tempdir().unwrap();
        let r = repo.path();
        git(r, &["init", "-q"]);
        std::fs::write(r.join(".gitignore"), "node_modules/\napp/target/\n").unwrap();
        for (path, text) in [
            ("node_modules/dep/index.js", "module.exports = 1;"),
            ("app/target/debug/app", "binary"),
            ("app/main.rs", "fn main() {}"),
            ("vendor/target/kept.txt", "tracked"),
        ] {
            let p = r.join(path);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        }
        git(r, &["add", ".gitignore", "app/main.rs", "vendor"]);
        git(
            r,
            &[
                "-c",
                "user.email=t@t",
                "-c",
                "user.name=t",
                "commit",
                "-qm",
                "x",
            ],
        );
        repo
    }

    #[test]
    #[cfg(unix)]
    fn dependency_links_cannot_point_back_to_the_checkout() {
        let repo = repo();
        let root = repo.path().join("node_modules");
        std::os::unix::fs::symlink("dep/index.js", root.join("internal")).unwrap();
        assert!(safe_contents(&root, &root));
        std::os::unix::fs::symlink("../app/main.rs", root.join("external")).unwrap();
        assert!(safe_contents(repo.path(), &root));
        std::os::unix::fs::symlink(repo.path().join("app/main.rs"), root.join("absolute")).unwrap();
        assert!(!safe_contents(repo.path(), &root));
    }

    #[test]
    fn local_exclusions_override_project_dependency_copy() {
        let repo = repo();
        let r = repo.path();
        std::fs::write(r.join(".git/info/exclude"), "node_modules/dep/index.js\n").unwrap();
        assert!(private(r, &r.join("node_modules")));
        std::fs::write(r.join(".git/info/exclude"), "").unwrap();
        let rules = r.join("global-ignore");
        std::fs::write(&rules, "node_modules/\n").unwrap();
        git(r, &["config", "core.excludesFile", rules.to_str().unwrap()]);
        assert!(private(r, &r.join("node_modules")));
    }

    #[test]
    fn only_ignored_build_folders_are_candidates_to_clone() {
        let repo = repo();
        let r = repo.path();
        let names: Vec<_> = candidates(r)
            .iter()
            .map(|p| p.strip_prefix(r).unwrap().to_string_lossy().into_owned())
            .collect();
        assert!(names.contains(&"node_modules".to_string()), "{names:?}");
        assert!(!names.contains(&"app/target".to_string()), "{names:?}");
        assert!(ignored(r, &r.join("node_modules")));
        assert!(ignored(r, &r.join("app/target")));
        assert!(!ignored(r, &r.join("vendor/target")), "tracked");
    }

    #[test]
    fn a_new_worktree_gets_clones_where_the_file_system_can() {
        let repo = repo();
        let r = repo.path();
        let tree = r.join("wt");
        git(r, &["worktree", "add", "-q", tree.to_str().unwrap()]);
        let seeded = seed(r, &tree);
        // The tracked `vendor/target` is the worktree's own, never replaced.
        assert_eq!(
            std::fs::read_to_string(tree.join("vendor/target/kept.txt")).unwrap(),
            "tracked"
        );
        if cfg!(target_os = "linux") {
            assert!(seeded.contains(&"node_modules".to_string()));
        }
        if seeded.is_empty() {
            // tmpfs, ext4…: no clones, and nothing half-copied left behind.
            assert!(!tree.join("node_modules").exists());
            return;
        }
        assert!(!tree.join("app/target").exists());
        assert_eq!(seeded, ["node_modules"]);
        assert_eq!(
            std::fs::read_to_string(tree.join("node_modules/dep/index.js")).unwrap(),
            "module.exports = 1;"
        );
        // A second call changes nothing: the folders are there now.
        std::fs::write(tree.join("node_modules/dep/index.js"), "changed").unwrap();
        assert_eq!(
            std::fs::read_to_string(r.join("node_modules/dep/index.js")).unwrap(),
            "module.exports = 1;"
        );
        assert!(seed(r, &tree).is_empty());
    }
}
