//! A new worktree's build folders (change `dogfood-fixes-1`): git gives a worktree only the
//! tracked files, so it has no `node_modules`, no `target` and no `.venv`, and the task's sandbox
//! has no network to fetch them. In the dogfood the project's checks could not run, and the
//! model wrote its own build shim instead. These folders are copied from the main checkout, as
//! clones where the file system has them (Btrfs, XFS, APFS): instant, and no disk is used until a
//! file changes. Rust build output is never walked.
//!
//! Only folders git ignores in the main checkout are copied, and only into a worktree that does
//! not have them: tracked files are never touched. Their contents come from the user's own
//! checkout, so nothing new is trusted. Commands may be changing that checkout meanwhile, so each
//! part is held open from the moment it is looked at, and what is looked at is what is copied.

use std::ffi::OsStr;
use std::io;
use std::path::{Component, Path, PathBuf};

use crate::chat::error::ChatError;
use crate::support::folder::Folder;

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
    path.to_str().is_some_and(|path| {
        crate::chat::code::git_in(repo, &["check-ignore", "-q", "--", path], &[])
            .is_ok_and(|mut git| git.status().is_ok_and(|s| s.success()))
    })
}

/// Use only the personal exclude files here. A project .gitignore on the whole
/// dependency folder otherwise masks private rules on individual files inside it.
pub(super) fn private(repo: &Path, path: &Path) -> bool {
    let Some(path) = path.to_str() else {
        return true;
    };
    let Ok(files) = cortex_machines::task_shell::private_excludes(&repo.join(".git")) else {
        return true;
    };
    // Given one by one, as Git may not see those files from here. The last that matches counts.
    let mut rules = Vec::new();
    for file in files.into_iter().rev() {
        let Ok(text) = std::fs::read(file) else {
            return true;
        };
        let text = String::from_utf8_lossy(&text);
        rules.extend(patterns(&text).map(|rule| format!("--exclude={rule}")));
    }
    if rules.is_empty() {
        return false;
    }
    let mut args = vec!["ls-files", "--ignored", "--others"];
    args.extend(rules.iter().map(String::as_str));
    args.extend(["--", path]);
    crate::chat::code::git_in(repo, &args, &[])
        .and_then(|mut git| git.output().map_err(ChatError::internal))
        .map_or(true, |out| !out.status.success() || !out.stdout.is_empty())
}

/// The patterns in the text of an exclude file, as Git reads them from it.
fn patterns(text: &str) -> impl Iterator<Item = &str> {
    text.trim_start_matches('\u{feff}')
        .split('\n')
        .map(|line| {
            let line = line.strip_suffix('\r').unwrap_or(line);
            let short = line.trim_end_matches(' ');
            // A space after a backslash is part of the name.
            match short.ends_with('\\') && short.len() < line.len() {
                true => &line[..=short.len()],
                false => short,
            }
        })
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
}

/// Never in a worktree: a repository of its own, and what can hold a secret.
fn stays_behind(name: &OsStr) -> bool {
    matches!(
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
    )
}

/// Whether the link at `relative` in the checkout `root`, which says `link`, may be copied. A
/// copied link must not let a later host-side setup command write back into the checkout.
/// Keep relative links within the repository (including npm's .bin), and system Python interpreters.
fn may_link(root: &Path, relative: &Path, link: &Path) -> bool {
    let Some(parent) = relative.parent() else {
        return false;
    };
    let Ok(real) = root.join(parent).join(link).canonicalize() else {
        return false;
    };
    let mut depth = parent.components().count();
    let stays = link.components().all(|part| match part {
        Component::ParentDir if depth == 0 => false,
        Component::ParentDir => {
            depth -= 1;
            true
        }
        Component::Normal(_) => {
            depth += 1;
            true
        }
        _ => true,
    });
    link.is_relative() && stays && real.starts_with(root) && !real.starts_with(root.join(".git"))
        || !link.starts_with(root) && real.starts_with("/usr/bin") && real.is_file()
}

/// Fills the empty folder `to` with what is in the folder at `relative` in the checkout. Fails
/// where something in it may not go; what was copied by then is left there.
#[cfg(unix)]
fn copy(repo: &Folder, relative: &Path, to: &Path) -> io::Result<()> {
    let from = repo.hold(relative)?;
    for entry in std::fs::read_dir(from.at())? {
        let entry = entry?;
        let name = entry.file_name();
        let refused = |why: &str| {
            let what = relative.join(&name);
            io::Error::other(format!("{} {why}", what.display()))
        };
        if stays_behind(&name) {
            return Err(refused("stays in the checkout"));
        }
        let (inside, to) = (relative.join(&name), to.join(&name));
        let kind = entry.file_type()?;
        if kind.is_symlink() {
            let link = std::fs::read_link(from.at().join(&name))?;
            if !may_link(repo.path(), &inside, &link) {
                return Err(refused("leads to another place"));
            }
            std::os::unix::fs::symlink(link, to)?;
        } else if kind.is_dir() {
            std::fs::create_dir(&to)?;
            copy(repo, &inside, &to)?;
        } else {
            let file = repo.hold(&inside)?;
            if !file.is_file() {
                return Err(refused("is not a file"));
            }
            std::fs::copy(file.at(), &to)?;
            as_old(&file.metadata()?, &to)?;
        }
    }
    let meta = from.metadata()?;
    std::fs::set_permissions(to, meta.permissions())?;
    as_old(&meta, to)
}

/// Gives the copy at `to` the time of `original`: Python and npm compare them.
#[cfg(unix)]
fn as_old(original: &std::fs::Metadata, to: &Path) -> io::Result<()> {
    let times = std::fs::FileTimes::new().set_modified(original.modified()?);
    std::fs::File::open(to)?.set_times(times)
}

/// Windows: ReFS block cloning is rare on desktops; a full copy is too slow and too big.
#[cfg(not(unix))]
fn copy(_: &Folder, _: &Path, _: &Path) -> io::Result<()> {
    Err(io::ErrorKind::Unsupported.into())
}

/// Copies the main checkout's ignored build folders into the new worktree; returns the ones it
/// gave, relative to the worktree (`web/node_modules`).
pub(in crate::chat) fn seed(repo: &Path, worktree: &Path) -> Vec<String> {
    let mut seeded = Vec::new();
    let checkout = match repo.canonicalize().and_then(|real| Folder::open(&real)) {
        Ok(checkout) => checkout,
        Err(e) => {
            log::info!("not copying dependencies into the task: {e}");
            return seeded;
        }
    };
    let repo = checkout.path();
    for from in candidates(repo) {
        let Ok(relative) = from.strip_prefix(repo) else {
            continue;
        };
        let to = worktree.join(relative);
        if to.symlink_metadata().is_ok()
            || !to.parent().is_some_and(|p| p.is_dir() && !p.is_symlink())
            || !ignored(repo, &from)
            || private(repo, &from)
            || std::fs::create_dir(&to).is_err()
        {
            continue;
        }
        match copy(&checkout, relative, &to) {
            Ok(()) => seeded.push(relative.to_string_lossy().replace('\\', "/")),
            Err(e) => {
                let _ = std::fs::remove_dir_all(&to);
                log::info!("not copying {} into the task: {e}", relative.display());
            }
        }
    }
    seeded
}

#[cfg(test)]
mod tests {
    use super::*;

    fn git(dir: &Path, args: &[&str]) {
        let ok = cortex_machines::task_shell::host_git_at(dir)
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
        let (r, away) = (repo.path().canonicalize().unwrap(), tempfile::tempdir());
        let (away, root) = (away.unwrap(), r.join("node_modules"));
        // What is copied when `node_modules/<name>` leads to `target`.
        let copied = |name: &str, target: &Path| {
            std::os::unix::fs::symlink(target, root.join(name)).unwrap();
            let to = away.path().join(name);
            std::fs::create_dir(&to).unwrap();
            let done = copy(&Folder::open(&r).unwrap(), Path::new("node_modules"), &to);
            done.map(|()| std::fs::read_link(to.join(name)).unwrap())
        };
        let inside = Path::new("dep/index.js");
        assert_eq!(copied("internal", inside).unwrap(), inside);
        let beside = Path::new("../app/main.rs");
        assert_eq!(copied("external", beside).unwrap(), beside);
        assert!(copied("absolute", &r.join("app/main.rs")).is_err());
        std::fs::remove_file(root.join("absolute")).unwrap();
        assert!(copied("git", Path::new("../.git/config")).is_err());
        std::fs::remove_file(root.join("git")).unwrap();
        assert!(copied("beyond", away.path()).is_err());
        std::fs::remove_file(root.join("beyond")).unwrap();
        // The system's programs, but not by a name that is in the checkout.
        let system = Path::new("/usr/bin/env");
        assert_eq!(copied("system", system).unwrap(), system);
        std::os::unix::fs::symlink(system, r.join("own")).unwrap();
        assert!(copied("by-name", &r.join("own")).is_err());
    }

    /// A folder of the checkout becomes a link to another place just before it is copied.
    #[test]
    #[cfg(target_os = "linux")]
    fn a_folder_that_changes_meanwhile_is_not_followed() {
        use crate::support::folder::testing::before_opening;
        let (repo, base) = (repo(), tempfile::tempdir().unwrap());
        let r = repo.path().canonicalize().unwrap();
        let elsewhere = base.path().join("elsewhere");
        std::fs::create_dir(&elsewhere).unwrap();
        std::fs::write(elsewhere.join("index.js"), "theirs").unwrap();
        for changes in [
            "node_modules",
            "node_modules/dep",
            "node_modules/dep/index.js",
        ] {
            let tree = base.path().join("wt");
            std::fs::create_dir(&tree).unwrap();
            let (part, away) = (r.join(changes), elsewhere.clone());
            let changing = before_opening(move |path| {
                if path == part && !part.is_symlink() {
                    std::fs::rename(&part, part.with_extension("moved")).unwrap();
                    let away = if part.ends_with("index.js") {
                        away.join("index.js")
                    } else {
                        away.clone()
                    };
                    std::os::unix::fs::symlink(away, &part).unwrap();
                }
            });
            let seeded = seed(&r, &tree);
            drop(changing);
            let part = r.join(changes);
            assert!(part.is_symlink(), "{changes} did not change");
            assert!(seeded.is_empty(), "{changes}");
            assert_eq!(std::fs::read_dir(&tree).unwrap().count(), 0, "{changes}");
            std::fs::remove_file(&part).unwrap();
            std::fs::rename(part.with_extension("moved"), &part).unwrap();
            std::fs::remove_dir(&tree).unwrap();
        }
    }

    /// Python and npm look at these times, and a program has to stay one.
    #[test]
    #[cfg(unix)]
    fn copies_keep_their_times_and_permissions() {
        use std::os::unix::fs::PermissionsExt as _;
        let (repo, tree) = (repo(), tempfile::tempdir().unwrap());
        let r = repo.path();
        let old = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000);
        let parts = [
            "node_modules/dep/index.js",
            "node_modules/dep",
            "node_modules",
        ];
        let program = std::fs::Permissions::from_mode(0o555);
        std::fs::set_permissions(r.join(parts[0]), program).unwrap();
        for part in parts {
            let times = std::fs::FileTimes::new().set_modified(old);
            let opened = std::fs::File::open(r.join(part)).unwrap();
            opened.set_times(times).unwrap();
        }
        assert_eq!(seed(r, tree.path()), ["node_modules"]);
        for part in parts {
            let copy = tree.path().join(part).metadata().unwrap();
            assert_eq!(copy.modified().unwrap(), old, "{part}");
        }
        let file = tree.path().join(parts[0]).metadata().unwrap();
        assert_eq!(file.permissions().mode() & 0o777, 0o555);
    }

    /// The person's rules are read as Git reads them from their file.
    #[test]
    fn exclusions_are_read_as_git_reads_them() {
        let repo = repo();
        let r = repo.path();
        let dir = r.join("names");
        std::fs::create_dir(&dir).unwrap();
        for name in [
            "a.key", "keep.key", "#b", "c ", "c", "d", "!e", "f.txt", "é",
        ] {
            std::fs::write(dir.join(name), "").unwrap();
        }
        let text = "\u{feff}*.key\n# d\n\n!keep.key\n\\#b\r\nc\\ \n\\!e  \n/names/f.*\né";
        let file = r.join("rules");
        std::fs::write(&file, text).unwrap();
        let listed = |rules: &[String]| {
            let out = cortex_machines::task_shell::host_git_at(r)
                .args(["ls-files", "-z", "--ignored", "--others"])
                .args(rules)
                .args(["--", "names"])
                .output()
                .unwrap();
            String::from_utf8(out.stdout).unwrap()
        };
        let from_file = listed(&[format!("--exclude-from={}", file.display())]);
        let one_by_one: Vec<_> = patterns(text).map(|p| format!("--exclude={p}")).collect();
        assert_eq!(listed(&one_by_one), from_file);
        assert_eq!(from_file.split_terminator('\0').count(), 6, "{from_file}");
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
