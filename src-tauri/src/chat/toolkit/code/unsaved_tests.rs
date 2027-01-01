//! What a removal must ask about because no copy of it is kept.

use super::testing::{out, sh, World};
use super::*;
use std::path::PathBuf;

/// A task whose folder has everything in the commit that `origin` has too, with `ignored` in the
/// repository's `.gitignore`.
fn pushed_task(ignored: &str) -> Option<(World, CodeTask, PathBuf)> {
    let w = World::new(true)?;
    w.commit(&w.repo, ".gitignore", ignored, "ignore");
    sh(&w.repo, &["push", "-q", "origin", "main"]);
    let task = w.task(&w.add(), "a task");
    let folder = PathBuf::from(&task.worktree);
    Some((w, task, folder))
}

fn write(folder: &Path, path: &str, text: &str) {
    let file = folder.join(path);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, text).unwrap();
}

fn lost(w: &World, folder: &Path) -> Vec<String> {
    let found = unsaved(folder, &w.repo).unwrap().lost;
    assert_eq!(found.more, 0);
    found.names
}

#[test]
fn archiving_asks_before_it_deletes_a_persons_ignored_file() {
    let Some((w, task, folder)) = pushed_task(".env\n") else {
        return;
    };
    write(&folder, ".env", "KEY=mine\n");
    let removal = archive_task(&w.config, &task.id, false).unwrap();
    let Removal::AtRisk {
        uncommitted: 0,
        unpushed: 0,
        lost,
        ..
    } = removal
    else {
        panic!("expected a question: {removal:?}")
    };
    assert_eq!(lost.names, [".env"]);
    assert_eq!(
        std::fs::read_to_string(folder.join(".env")).unwrap(),
        "KEY=mine\n"
    );
    // The answer goes ahead. A key must not end in a commit, so the snapshot leaves the file out.
    write(&folder, "draft.txt", "mine");
    let blob = |file: &str| out(&folder, &["hash-object", file]);
    let (key, draft) = (blob(".env"), blob("draft.txt"));
    assert!(matches!(
        archive_task(&w.config, &task.id, true).unwrap(),
        Removal::Removed {
            snapshot: Some(_),
            ..
        }
    ));
    assert!(!folder.exists());
    let kind = |blob: &str| out(&w.repo, &["cat-file", "-t", blob]);
    assert_eq!((kind(&key).as_str(), kind(&draft).as_str()), ("", "blob"));
}

#[test]
fn cleaning_up_a_merged_task_asks_too() {
    let Some((w, task, folder)) = pushed_task(".env\n") else {
        return;
    };
    w.commit(&folder, "b.txt", "b", "work");
    integration::merge_locally(&w.config, &task.id, MergeMethod::Merge).unwrap();
    write(&folder, ".env", "KEY=mine\n");
    let done = cleanup_task(&w.config, &task.id, false, w.to()).unwrap();
    assert!(
        matches!(&done, Cleanup::AtRisk { lost, loose: 0, .. } if lost.names == [".env"]),
        "{done:?}"
    );
    assert!(folder.join(".env").exists());
    assert!(matches!(
        cleanup_task(&w.config, &task.id, true, w.to()).unwrap(),
        Cleanup::Cleaned {
            branch_deleted: true,
            ..
        }
    ));
}

#[test]
fn the_same_file_in_the_main_checkout_is_a_copy_and_another_is_not() {
    let Some((w, _, folder)) = pushed_task(".env\nlocal/\n") else {
        return;
    };
    for place in [&w.repo, &folder] {
        write(place, ".env", "KEY=1\n");
        write(place, "local/a/b", "same\n");
    }
    assert!(lost(&w, &folder).is_empty());
    // The same length, so only the bytes tell them apart.
    write(&folder, ".env", "KEY=2\n");
    write(&folder, "local/a/c", "new\n");
    assert_eq!(lost(&w, &folder), [".env", "local/"]);
}

#[test]
fn what_tools_make_asks_nothing_and_an_ordinary_name_needs_evidence() {
    let Some((w, task, folder)) =
        pushed_task("node_modules\n.venv/\n*.pyc\ntarget/\ndist/\nbuild/\n/notes/\n")
    else {
        return;
    };
    for made in [
        "node_modules/pkg/index.js",
        "web/node_modules/pkg/index.js",
        ".venv/bin/python",
        "app/__pycache__/a.pyc",
    ] {
        write(&folder, made, "made\n");
    }
    assert!(lost(&w, &folder).is_empty());
    // Words that a person uses for a folder too.
    for name in ["target", "web/dist", "build"] {
        write(&folder, &format!("{name}/plan.md"), "mine\n");
    }
    assert_eq!(lost(&w, &folder), ["build/", "target/", "web/dist/"]);
    // A tool's file beside each says that they are output.
    for file in ["Cargo.toml", "web/package.json", "pyproject.toml"] {
        write(&folder, file, "");
    }
    assert!(lost(&w, &folder).is_empty());
    std::fs::remove_file(folder.join("Cargo.toml")).unwrap();
    assert_eq!(lost(&w, &folder), ["target/"]);
    write(&folder, "target/CACHEDIR.TAG", "a note of mine");
    assert_eq!(lost(&w, &folder), ["target/"]);
    let tag = "Signature: 8a477f597d28d172789f06886806bc55\n# made by cargo\n";
    write(&folder, "target/CACHEDIR.TAG", tag);
    assert!(lost(&w, &folder).is_empty());
    // With nothing else there, the folder goes without a question.
    for file in ["web/package.json", "pyproject.toml"] {
        std::fs::remove_file(folder.join(file)).unwrap();
    }
    std::fs::remove_dir_all(folder.join("web/dist")).unwrap();
    std::fs::remove_dir_all(folder.join("build")).unwrap();
    assert_eq!(
        archive_task(&w.config, &task.id, false).unwrap(),
        Removal::Removed {
            snapshot: None,
            kept: None
        }
    );
}

#[test]
fn the_question_names_a_few_and_counts_the_rest() {
    let Some((w, _, folder)) = pushed_task("*.own\n") else {
        return;
    };
    for n in 1..=8 {
        write(&folder, &format!("{n}.own"), "mine\n");
    }
    // A file in a new folder is listed too.
    write(&folder, "new/9.own", "mine\n");
    let found = unsaved(&folder, &w.repo).unwrap();
    assert_eq!(
        found.lost,
        Lost {
            names: (1..=5).map(|n| format!("{n}.own")).collect(),
            more: 4,
        }
    );
    assert_eq!(found.uncommitted, 0);
}

#[cfg(unix)]
#[test]
fn what_cannot_be_read_counts_as_work() {
    use std::os::unix::fs::{symlink, PermissionsExt as _};
    let Some((w, task, folder)) = pushed_task("*.own\nkeys/\nodd/\n") else {
        return;
    };
    let mode = |path: &str, mode: u32| {
        let mode = std::fs::Permissions::from_mode(mode);
        std::fs::set_permissions(folder.join(path), mode).unwrap();
    };
    for place in [&w.repo, &folder] {
        write(place, "a.own", "same\n");
        write(place, "keys/k", "same\n");
    }
    write(&folder, "unseen/f", "mine\n");
    mode("a.own", 0o000);
    if std::fs::read(folder.join("a.own")).is_ok() {
        return; // Root reads everything.
    }
    mode("keys", 0o000);
    // Git leaves this one out of its list, and says so only in a warning.
    mode("unseen", 0o000);
    symlink("/nowhere", folder.join("b.own")).unwrap();
    // Not waited on.
    std::fs::create_dir(folder.join("odd")).unwrap();
    let pipe = std::process::Command::new("mkfifo")
        .arg(folder.join("odd/pipe"))
        .status();
    assert!(pipe.unwrap().success());
    let mut names = unsaved(&folder, &w.repo).unwrap().lost.names;
    names.sort();
    assert_eq!(names, ["a.own", "b.own", "keys/", "odd/", "unseen/"]);
    assert!(matches!(
        archive_task(&w.config, &task.id, false).unwrap(),
        Removal::AtRisk { .. }
    ));
    for (path, open) in [("a.own", 0o600), ("keys", 0o700), ("unseen", 0o700)] {
        mode(path, open);
    }
}

#[test]
fn a_folder_that_git_cannot_list_stays() {
    let Some((w, task, folder)) = pushed_task(".env\n") else {
        return;
    };
    write(&folder, ".env", "KEY=mine\n");
    let index = w.repo.join(".git/worktrees");
    let index = std::fs::read_dir(index).unwrap().next().unwrap().unwrap();
    std::fs::write(index.path().join("index"), "not an index").unwrap();
    assert!(unsaved(&folder, &w.repo).is_err());
    assert!(archive_task(&w.config, &task.id, false).is_err());
    assert!(archive_task(&w.config, &task.id, true).is_err());
    assert!(folder.join(".env").exists());
}

/// A link in the main checkout that leads to the task's own file is no copy of it.
#[cfg(unix)]
#[test]
fn a_link_back_to_the_task_is_no_copy() {
    let Some((w, _, folder)) = pushed_task(".env\n") else {
        return;
    };
    write(&folder, ".env", "KEY=mine\n");
    std::os::unix::fs::symlink(folder.join(".env"), w.repo.join(".env")).unwrap();
    assert_eq!(lost(&w, &folder), [".env"]);
}
