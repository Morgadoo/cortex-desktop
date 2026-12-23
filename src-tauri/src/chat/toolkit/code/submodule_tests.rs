//! The Changes view and its commit in a repository with a submodule.

use super::testing::{out, World};
use super::*;
use std::process::Command;

/// Git as the person runs it.
fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
        .args(["-c", "protocol.file.allow=always"])
        .args(args)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .unwrap();
    assert!(out.status.success(), "{args:?}: {out:?}");
}

/// A repository whose submodule `lib` moved to a new commit that is not staged.
fn moved() -> Option<World> {
    let w = World::new(false)?;
    let lib = w.base.path().join("lib");
    std::fs::create_dir(&lib).unwrap();
    git(&lib, &["init", "-q"]);
    git(&lib, &["commit", "-q", "--allow-empty", "-m", "one"]);
    git(
        &w.repo,
        &["submodule", "add", "-q", lib.to_str().unwrap(), "lib"],
    );
    git(&w.repo, &["commit", "-qm", "lib"]);
    git(
        &w.repo.join("lib"),
        &["commit", "-q", "--allow-empty", "-m", "two"],
    );
    Some(w)
}

fn commit_in(w: &World) -> Result<String, String> {
    let dir = w.repo.to_str().unwrap();
    commit_at(dir, "message", "HEAD", &str::to_string).map_err(String::from)
}

/// The commit of `lib` in the index and in the last commit.
fn lib(w: &World) -> (String, String) {
    let id = |args: &[&str]| {
        let line = out(&w.repo, args);
        line.split_whitespace()
            .find(|word| word.len() == 40)
            .unwrap_or_default()
            .to_string()
    };
    (
        id(&["ls-files", "--stage", "--", "lib"]),
        id(&["ls-tree", "HEAD", "lib"]),
    )
}

fn index(w: &World) -> Vec<u8> {
    std::fs::read(w.repo.join(".git/index")).unwrap()
}

#[test]
fn a_moved_submodule_shows_and_stays_out_of_another_file_s_commit() {
    let Some(w) = moved() else { return };
    let changed = changes(w.repo.to_str().unwrap()).unwrap();
    assert_eq!(changed.files.len(), 1);
    assert_eq!(changed.files[0].path, "lib");
    assert!(changed.diff.contains("+Subproject commit "));
    // Marked, so the panel offers no revert, which works on files only.
    assert!(changed.files[0].submodule);
    assert_eq!(
        (changed.files[0].additions, changed.files[0].deletions),
        (1, 1)
    );
    std::fs::write(w.repo.join("a.txt"), "changed\n").unwrap();
    let before = lib(&w);
    commit_in(&w).unwrap();
    assert_eq!(out(&w.repo, &["show", "HEAD:a.txt"]), "changed");
    assert_eq!(lib(&w), before);
    assert_eq!(changes(w.repo.to_str().unwrap()).unwrap().files.len(), 1);
}

#[test]
fn a_submodule_the_person_staged_stays_staged_and_out_of_the_commit() {
    let Some(w) = moved() else { return };
    git(&w.repo, &["add", "lib"]);
    let before = lib(&w);
    assert_ne!(before.0, before.1);
    std::fs::write(w.repo.join("a.txt"), "changed\n").unwrap();
    commit_in(&w).unwrap();
    assert_eq!(out(&w.repo, &["show", "HEAD:a.txt"]), "changed");
    assert_eq!(lib(&w), before);
}

#[test]
fn what_cannot_be_committed_is_named_and_the_index_is_as_it_was() {
    let Some(w) = moved() else { return };
    for staged in [false, true] {
        if staged {
            git(&w.repo, &["add", "lib"]);
        }
        let (head, before) = (out(&w.repo, &["rev-parse", "HEAD"]), index(&w));
        let said = commit_in(&w).unwrap_err();
        assert!(said.contains("the change to lib."), "{said}");
        assert_eq!(out(&w.repo, &["rev-parse", "HEAD"]), head);
        assert_eq!(index(&w), before);
    }
    std::fs::write(w.repo.join(".gitattributes"), "*.txt text\n").unwrap();
    std::fs::write(w.repo.join("a.txt"), "changed\n").unwrap();
    let before = index(&w);
    let said = commit_in(&w).unwrap_err();
    assert!(said.contains("the change to .gitattributes."), "{said}");
    assert_eq!(index(&w), before);
    assert!(!w.repo.join(".git/index.lock").exists());
}

/// The one row of a submodule in `changed`, and that its diff shows the commit it points at.
fn pointer(changed: &Changes, status: &str, lines: (u32, u32), commit: &str) {
    let row = changed.files.iter().find(|f| f.path == "lib");
    let row = row.unwrap_or_else(|| panic!("{:?}", changed.files));
    assert!(row.submodule);
    assert_eq!(
        (row.status.as_str(), row.additions, row.deletions),
        (status, lines.0, lines.1)
    );
    let line = format!("Subproject commit {commit}");
    assert!(changed.diff.contains(&line), "{}", changed.diff);
}

#[test]
fn a_commit_that_moves_adds_or_removes_a_submodule_shows_between_commits() {
    let Some(w) = moved() else { return };
    let dir = w.repo.to_str().unwrap();
    let at = out(&w.repo.join("lib"), &["rev-parse", "HEAD"]);
    let base = out(&w.repo, &["rev-parse", "HEAD"]);
    git(&w.repo, &["commit", "-qam", "move"]);
    let branch = super::workspace::branch_changes(dir, &base).unwrap();
    assert_eq!(branch.files.len(), 1, "{:?}", branch.files);
    pointer(&branch, "modified", (1, 1), &at);
    // As the restore points compare: one tree with another.
    let between = super::workspace::diff_trees(dir, "HEAD~1", "HEAD").unwrap();
    pointer(&between, "modified", (1, 1), &at);
    let added = super::workspace::diff_trees(dir, "HEAD~2", "HEAD").unwrap();
    pointer(&added, "added", (1, 0), &at);
    let removed = super::workspace::diff_trees(dir, "HEAD", "HEAD~2").unwrap();
    pointer(&removed, "deleted", (0, 1), &at);
}

#[test]
fn a_removed_submodule_shows_and_stays_out_of_another_file_s_commit() {
    for staged in [
        &["rm", "-qf", "lib"][..],
        &["rm", "-q", "--cached", "lib"],
        &[],
    ] {
        let Some(w) = moved() else { return };
        let dir = w.repo.to_str().unwrap();
        let at = lib(&w).1;
        if staged.is_empty() {
            std::fs::remove_dir_all(w.repo.join("lib")).unwrap();
        } else {
            git(&w.repo, staged);
        }
        pointer(&changes(dir).unwrap(), "deleted", (0, 1), &at);
        if w.repo.join("lib").exists() {
            // A folder that is a repository of its own now, and not part of this one.
            continue;
        }
        std::fs::write(w.repo.join("a.txt"), "changed\n").unwrap();
        let index = lib(&w).0;
        commit_in(&w).unwrap();
        assert_eq!(out(&w.repo, &["show", "HEAD:a.txt"]), "changed");
        assert_eq!(lib(&w), (index, at.clone()));
        pointer(&changes(dir).unwrap(), "deleted", (0, 1), &at);
    }
}

#[test]
fn files_in_the_place_of_a_submodule_show_once() {
    let Some(w) = moved() else { return };
    let dir = w.repo.to_str().unwrap();
    let at = lib(&w).1;
    let base = out(&w.repo, &["rev-parse", "HEAD"]);
    git(&w.repo, &["rm", "-qf", "lib"]);
    std::fs::create_dir(w.repo.join("lib")).unwrap();
    std::fs::write(w.repo.join("lib/b.txt"), "its own\n").unwrap();
    git(&w.repo, &["add", "lib"]);
    let once = |changed: Changes| {
        pointer(&changed, "deleted", (0, 1), &at);
        assert!(changed.files.iter().any(|f| f.path == "lib/b.txt"));
        assert_eq!(changed.diff.matches("+its own").count(), 1);
    };
    once(changes(dir).unwrap());
    git(&w.repo, &["commit", "-qm", "its files"]);
    once(super::workspace::branch_changes(dir, &base).unwrap());
}

#[test]
#[cfg(unix)]
fn the_branch_view_runs_nothing_of_a_submodule() {
    let Some(w) = moved() else { return };
    let dir = w.repo.to_str().unwrap();
    let base = out(&w.repo, &["rev-parse", "HEAD"]);
    git(&w.repo, &["commit", "-qam", "move"]);
    // A filter that the submodule has for itself, on a file that only reading tells apart.
    let lib = w.repo.join("lib");
    std::fs::write(lib.join("b.txt"), "one\n").unwrap();
    git(&lib, &["add", "b.txt"]);
    git(&lib, &["commit", "-qm", "b"]);
    git(&w.repo, &["commit", "-qam", "move again"]);
    let ran = w.base.path().join("ran");
    let clean = format!("echo ran >> '{}'; cat", ran.display());
    git(&lib, &["config", "filter.own.clean", &clean]);
    let attributes = w.repo.join(".git/modules/lib/info/attributes");
    std::fs::create_dir_all(attributes.parent().unwrap()).unwrap();
    std::fs::write(attributes, "*.txt filter=own\n").unwrap();
    std::fs::write(lib.join("b.txt"), "ONE\n").unwrap();
    let file = std::fs::File::options().write(true).open(lib.join("b.txt"));
    let then = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000);
    file.unwrap().set_modified(then).unwrap();

    super::workspace::branch_changes(dir, &base).unwrap();
    super::workspace::diff_trees(dir, &base, "HEAD").unwrap();
    changes(dir).unwrap();
    assert!(!ran.exists());
    // Git by itself does.
    git(&w.repo, &["status"]);
    assert!(ran.exists());
}
