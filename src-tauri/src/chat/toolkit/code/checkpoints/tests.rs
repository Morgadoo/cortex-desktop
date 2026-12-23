//! Restore points against real, temporary git repositories: a main checkout and a task's linked
//! worktree.

use super::*;
use crate::chat::code::{add_repo, create_task, PickedFolders};
use std::process::Command;

const KEY: &str = "task-1";

/// Git in `dir` with an identity, so commits work anywhere; asserts it succeeded.
fn sh(dir: &Path, args: &[&str]) {
    let status = cortex_machines::task_shell::host_git_at(dir)
        .args(args)
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@t")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@t")
        .status()
        .unwrap();
    assert!(status.success(), "git {args:?}");
}

/// The output of git in `dir`, trimmed.
fn out(dir: &Path, args: &[&str]) -> String {
    let o = cortex_machines::task_shell::host_git_at(dir)
        .args(args)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .output()
        .unwrap();
    String::from_utf8_lossy(&o.stdout).trim().to_string()
}

fn read(dir: &Path, path: &str) -> Option<String> {
    std::fs::read_to_string(dir.join(path)).ok()
}

fn write(dir: &Path, path: &str, text: &str) {
    let full = dir.join(path);
    std::fs::create_dir_all(full.parent().unwrap()).unwrap();
    std::fs::write(full, text).unwrap();
}

/// What must not move: HEAD, the branch, the index file's bytes, and `git status`.
fn untouched(dir: &Path) -> (String, String, Vec<u8>, String) {
    let index = git_dir(dir).unwrap().join("index");
    (
        out(dir, &["rev-parse", "HEAD"]),
        out(dir, &["rev-parse", "refs/heads/cortex/t"]),
        std::fs::read(index).unwrap_or_default(),
        out(dir, &["status", "--porcelain"]),
    )
}

/// A repository `app` with two commits on `main`, and a linked worktree on `cortex/t`.
struct World {
    _base: tempfile::TempDir,
    main: PathBuf,
    tree: PathBuf,
}

impl World {
    fn new() -> Option<Self> {
        Command::new("git").arg("--version").output().ok()?;
        let base = tempfile::tempdir().unwrap();
        let root = base.path().canonicalize().unwrap();
        let main = root.join("app");
        std::fs::create_dir_all(&main).unwrap();
        sh(&main, &["init", "-q", "-b", "main"]);
        write(&main, ".gitignore", "build/\n");
        write(&main, "a.txt", "one\n");
        write(&main, "b.txt", "bee\n");
        sh(&main, &["add", "."]);
        sh(&main, &["commit", "-qm", "first"]);
        let tree = root.join("wt");
        sh(
            &main,
            &[
                "worktree",
                "add",
                "-q",
                "-b",
                "cortex/t",
                tree.to_str().unwrap(),
            ],
        );
        Some(Self {
            _base: base,
            main,
            tree,
        })
    }
}

#[test]
fn a_point_captures_everything_and_moves_nothing() {
    let Some(w) = World::new() else {
        return;
    };
    let dir = &w.tree;
    write(dir, "a.txt", "one changed\n");
    write(dir, "staged.txt", "staged\n");
    sh(dir, &["add", "staged.txt"]);
    write(dir, "new/untracked.txt", "fresh\n");
    write(dir, "build/out.bin", "ignored\n");
    let before = untouched(dir);
    let made = create(dir, KEY, CheckpointKind::Turn, Some(3), Some("chat-9")).unwrap();
    assert!(made.created);
    assert_eq!(
        before,
        untouched(dir),
        "index, HEAD, branch and status as before"
    );
    let p = &made.checkpoint;
    let show = |path: &str| out(dir, &["show", &format!("{}:{path}", p.commit)]);
    assert_eq!(show("a.txt"), "one changed");
    assert_eq!(show("staged.txt"), "staged");
    assert_eq!(show("new/untracked.txt"), "fresh");
    assert_eq!(show("b.txt"), "bee");
    assert!(
        out(dir, &["ls-tree", "-r", "--name-only", &p.commit])
            .lines()
            .all(|l| !l.starts_with("build/")),
        "ignored files are not captured"
    );
    // On no branch, under the task's refs, and the temporary index is gone.
    assert_eq!(out(dir, &["branch", "--all", "--contains", &p.commit]), "");
    assert_eq!(
        out(dir, &["rev-parse", "refs/cortex/checkpoints/task-1/1"]),
        p.commit
    );
    let leftovers: Vec<_> = std::fs::read_dir(git_dir(dir).unwrap())
        .unwrap()
        .filter_map(Result::ok)
        .filter(|e| e.file_name().to_string_lossy().starts_with("cortex-index"))
        .collect();
    assert!(leftovers.is_empty());
    assert_eq!(
        (p.n, p.kind, p.turn, p.conversation.as_deref()),
        (1, CheckpointKind::Turn, Some(3), Some("chat-9"))
    );
}

#[test]
fn a_point_is_not_made_again_and_the_list_is_newest_first() {
    let Some(w) = World::new() else {
        return;
    };
    let dir = &w.tree;
    let first = create(dir, KEY, CheckpointKind::Turn, Some(1), None).unwrap();
    let again = create(dir, KEY, CheckpointKind::Manual, None, None).unwrap();
    assert!(!again.created);
    assert_eq!(again.checkpoint, first.checkpoint);
    write(dir, "a.txt", "two\n");
    let second = create(dir, KEY, CheckpointKind::Manual, None, None).unwrap();
    assert!(second.created);
    let points = list(dir, KEY).unwrap();
    assert_eq!(
        points.iter().map(|p| (p.n, p.kind)).collect::<Vec<_>>(),
        [(2, CheckpointKind::Manual), (1, CheckpointKind::Turn)]
    );
    // Another task's points are apart.
    assert!(list(dir, "task-2").unwrap().is_empty());
}

#[test]
fn going_back_restores_the_files_and_can_be_undone() {
    let Some(w) = World::new() else {
        return;
    };
    let dir = &w.tree;
    write(dir, "untracked.txt", "kept\n");
    let first = create(dir, KEY, CheckpointKind::Turn, Some(1), None).unwrap();
    // Turn 2: a change, a removal, new files in a new folder.
    write(dir, "a.txt", "turn two\n");
    std::fs::remove_file(dir.join("b.txt")).unwrap();
    std::fs::remove_file(dir.join("untracked.txt")).unwrap();
    write(dir, "deep/er/new.txt", "added\n");
    write(dir, "build/cache", "ignored\n");
    sh(dir, &["add", "a.txt"]);
    let main_before = (
        out(&w.main, &["rev-parse", "HEAD"]),
        out(&w.main, &["status", "--porcelain"]),
        read(&w.main, "a.txt"),
    );
    let (head, branch, index, _) = untouched(dir);

    let undo = restore(dir, KEY, first.checkpoint.n).unwrap();
    assert!(undo.created);
    assert_eq!(undo.checkpoint.kind, CheckpointKind::Undo);
    assert_eq!(read(dir, "a.txt").as_deref(), Some("one\n"));
    assert_eq!(read(dir, "b.txt").as_deref(), Some("bee\n"));
    assert_eq!(read(dir, "untracked.txt").as_deref(), Some("kept\n"));
    assert!(
        !dir.join("deep").exists(),
        "new files and their folders are gone"
    );
    assert_eq!(read(dir, "build/cache").as_deref(), Some("ignored\n"));
    let (head2, branch2, index2, _) = untouched(dir);
    assert_eq!((head, branch, index), (head2, branch2, index2));
    assert_eq!(
        main_before,
        (
            out(&w.main, &["rev-parse", "HEAD"]),
            out(&w.main, &["status", "--porcelain"]),
            read(&w.main, "a.txt"),
        ),
        "the main checkout is untouched"
    );

    // Undo: back to the point made just before going back.
    restore(dir, KEY, undo.checkpoint.n).unwrap();
    assert_eq!(read(dir, "a.txt").as_deref(), Some("turn two\n"));
    assert!(!dir.join("b.txt").exists());
    assert_eq!(read(dir, "deep/er/new.txt").as_deref(), Some("added\n"));
    assert!(restore(dir, KEY, 99).is_err());
}

#[test]
fn a_file_goes_back_to_a_point_head_or_away() {
    let Some(w) = World::new() else {
        return;
    };
    let dir = &w.tree;
    write(dir, "a.txt", "at the point\n");
    let point = create(dir, KEY, CheckpointKind::Turn, Some(1), None).unwrap();
    write(dir, "a.txt", "later\n");
    write(dir, "b.txt", "later bee\n");
    write(dir, "c.txt", "new\n");
    let head = untouched(dir).0;

    revert_file(dir, KEY, "a.txt", &point.checkpoint.commit).unwrap();
    assert_eq!(read(dir, "a.txt").as_deref(), Some("at the point\n"));
    assert_eq!(
        read(dir, "b.txt").as_deref(),
        Some("later bee\n"),
        "others stay"
    );
    revert_file(dir, KEY, "b.txt", "HEAD").unwrap();
    assert_eq!(read(dir, "b.txt").as_deref(), Some("bee\n"));
    // Not in the point: removed.
    revert_file(dir, KEY, "c.txt", &point.checkpoint.commit).unwrap();
    assert!(!dir.join("c.txt").exists());
    assert_eq!(untouched(dir).0, head);
    // Each revert left an undo point; the first holds the file as it was.
    let undo = list(dir, KEY).unwrap();
    assert!(undo.len() >= 2);
    assert!(revert_file(dir, KEY, "../escape", "HEAD").is_err());
}

/// The folder of the file becomes a link to another place just before the file is removed.
#[cfg(target_os = "linux")]
#[test]
fn removing_a_file_stays_in_the_folder_when_it_changes() {
    use crate::support::folder::testing::before_opening;
    let base = tempfile::tempdir().unwrap();
    let (root, elsewhere) = (base.path().join("tree"), base.path().join("elsewhere"));
    write(&root, "d/a.txt", "ours");
    write(&elsewhere, "a.txt", "theirs");
    let (d, away) = (root.join("d"), elsewhere.clone());
    let changing = before_opening(move |path| {
        if path.ends_with("tree/d") && !d.is_symlink() {
            std::fs::rename(&d, d.with_extension("moved")).unwrap();
            std::os::unix::fs::symlink(&away, &d).unwrap();
        }
    });
    let removed = remove(&root, "d/a.txt");
    drop(changing);
    assert!(root.join("d").is_symlink(), "nothing changed");
    assert!(removed.is_err());
    assert_eq!(read(&elsewhere, "a.txt").as_deref(), Some("theirs"));
}

#[test]
fn hunk_restore_ignores_task_and_global_attributes() {
    // Give only this test process a fake global config; other tests also run Git.
    const CHILD: &str = "CORTEX_TEST_HUNK_FILTER";
    if std::env::var_os(CHILD).is_none() {
        let home = tempfile::tempdir().unwrap();
        let global = home.path().join("config");
        write(home.path(), "attributes", "b.txt filter=probe\n");
        write(
            home.path(),
            "config",
            "[filter \"probe\"]\n clean = \"touch ran; cat\"\n smudge = \"touch ran; cat\"\n",
        );
        assert!(cortex_machines::task_shell::host_git_at(home.path())
            .arg("config")
            .arg("--file")
            .arg(&global)
            .arg("core.attributesFile")
            .arg(home.path().join("attributes"))
            .status()
            .unwrap()
            .success());
        let out = Command::new(std::env::current_exe().unwrap())
            .arg("hunk_restore_ignores_task_and_global_attributes")
            .env(CHILD, global)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stdout)
        );
        return;
    }
    let w = World::new().unwrap();
    let dir = &w.tree;
    write(dir, ".gitattributes", "a.txt filter=probe\n");
    for (file, original) in [("a.txt", "one"), ("b.txt", "bee")] {
        write(dir, file, "edited\n");
        let _ = std::fs::remove_file(dir.join("ran"));
        let hunk = format!("@@ -1 +1 @@\n-{original}\n+edited\n");
        revert_hunk(dir, KEY, file, &["HEAD"], &hunk).unwrap();
        assert_eq!(read(dir, file).unwrap(), format!("{original}\n"));
        assert!(!dir.join("ran").exists(), "filter ran for {file}");
    }
}

#[test]
fn one_hunk_goes_back_and_a_stale_one_is_refused() {
    let Some(w) = World::new() else {
        return;
    };
    let dir = &w.tree;
    let lines: Vec<String> = (1..=20).map(|i| format!("line {i}")).collect();
    write(dir, "long.txt", &(lines.join("\n") + "\n"));
    sh(dir, &["add", "long.txt"]);
    sh(dir, &["commit", "-qm", "long"]);
    let mut changed = lines.clone();
    changed[1] = "line two".into();
    changed[17] = "line eighteen".into();
    write(dir, "long.txt", &(changed.join("\n") + "\n"));
    let diff = out(dir, &["diff", "HEAD", "--", "long.txt"]);
    let at = diff.rfind("\n@@").unwrap() + 1;
    let second = &diff[at..];

    // A hunk the diff does not have: nothing changes, no point is made.
    let stale = second.replace("line eighteen", "line 18 changed");
    assert!(revert_hunk(dir, KEY, "long.txt", &["HEAD"], &stale).is_err());
    assert!(list(dir, KEY).unwrap().is_empty());
    assert_eq!(read(dir, "long.txt").unwrap(), changed.join("\n") + "\n");

    let undo = revert_hunk(dir, KEY, "long.txt", &["HEAD"], second).unwrap();
    assert!(undo.created);
    let now = read(dir, "long.txt").unwrap();
    assert!(now.contains("line two\n"), "the first hunk stays");
    assert!(now.contains("line 18\n") && !now.contains("line eighteen"));
    // The index was not used.
    assert_eq!(out(dir, &["diff", "--cached", "--name-only"]), "");
}

#[test]
fn a_hunk_goes_back_to_a_point() {
    let Some(w) = World::new() else {
        return;
    };
    let dir = &w.tree;
    let point = create(dir, KEY, CheckpointKind::Turn, Some(1), None).unwrap();
    write(dir, "a.txt", "one\ntwo\n");
    write(dir, "fresh.txt", "brand new\n");
    let now = capture(dir).unwrap();
    let commit = point.checkpoint.commit.clone();
    let diff = out(dir, &["diff", &commit, &now, "--", "a.txt"]);
    let hunk = &diff[diff.find("@@").unwrap()..];
    revert_hunk(dir, KEY, "a.txt", &[&commit, &now], hunk).unwrap();
    assert_eq!(read(dir, "a.txt").as_deref(), Some("one\n"));
    assert_eq!(read(dir, "fresh.txt").as_deref(), Some("brand new\n"));
}

#[test]
fn old_points_are_pruned() {
    let Some(w) = World::new() else {
        return;
    };
    let dir = &w.tree;
    for i in 0..7 {
        write(dir, "a.txt", &format!("{i}\n"));
        create(dir, KEY, CheckpointKind::Turn, Some(i + 1), None).unwrap();
    }
    prune(dir, KEY, 5).unwrap();
    let left: Vec<u32> = list(dir, KEY).unwrap().iter().map(|p| p.n).collect();
    assert_eq!(left, [7, 6, 5, 4, 3]);
    // Numbers are not reused.
    write(dir, "a.txt", "again\n");
    assert_eq!(
        create(dir, KEY, CheckpointKind::Manual, None, None)
            .unwrap()
            .checkpoint
            .n,
        8
    );
}

#[test]
fn the_number_kept_stays_within_bounds() {
    let config = tempfile::tempdir().unwrap();
    assert_eq!(checkpoint_settings(config.path()).keep, DEFAULT_KEEP);
    save_checkpoint_settings(config.path(), 1).unwrap();
    assert_eq!(checkpoint_settings(config.path()).keep, MIN_KEEP);
    save_checkpoint_settings(config.path(), 10_000).unwrap();
    assert_eq!(checkpoint_settings(config.path()).keep, MAX_KEEP);
    save_checkpoint_settings(config.path(), 50).unwrap();
    assert_eq!(checkpoint_settings(config.path()).keep, 50);
}

#[test]
fn only_a_code_task_s_chat_has_points() {
    let Some(w) = World::new() else {
        return;
    };
    let config = w.main.parent().unwrap().join("config");
    let worktrees = w.main.parent().unwrap().join("worktrees");
    std::fs::create_dir_all(&config).unwrap();
    let approved = vec![w.main.clone().into()];
    let repo = add_repo(
        &config,
        &approved,
        &PickedFolders::default(),
        w.main.to_str().unwrap(),
    )
    .unwrap();
    let task = create_task(&config, &worktrees, &approved, &repo.id, "Fix it").unwrap();
    let chat = &task.conversations[0];
    let folder = PathBuf::from(&task.worktree);
    write(&folder, "a.txt", "edited\n");
    let made = make_point(&config, chat, Some(1)).unwrap();
    assert_eq!(made.checkpoint.kind, CheckpointKind::Turn);
    write(&folder, "a.txt", "edited again\n");
    let since = changes_since(&config, chat, made.checkpoint.n).unwrap();
    assert_eq!(
        since
            .files
            .iter()
            .map(|f| f.path.as_str())
            .collect::<Vec<_>>(),
        ["a.txt"]
    );
    go_back(&config, chat, made.checkpoint.n).unwrap();
    assert_eq!(read(&folder, "a.txt").as_deref(), Some("edited\n"));
    revert_file_to(&config, chat, "a.txt", RevertTo::Base).unwrap();
    assert_eq!(read(&folder, "a.txt").as_deref(), Some("one\n"));
    assert_eq!(list_points(&config, chat).unwrap().len(), 3);

    // A chat in the main checkout, outside any task: refused, and the checkout is untouched.
    let mut plain = crate::chat::store::Conversation::new("plain-chat".into(), None, None);
    plain.workdir = Some(w.main.to_string_lossy().into_owned());
    crate::chat::store::save_conversation(&config, &plain).unwrap();
    let status = out(&w.main, &["status", "--porcelain"]);
    assert!(make_point(&config, "plain-chat", None).is_err());
    assert!(list_points(&config, "plain-chat").is_err());
    assert_eq!(out(&w.main, &["status", "--porcelain"]), status);
    assert_eq!(
        out(&w.main, &["for-each-ref", "refs/cortex/checkpoints/"])
            .lines()
            .count(),
        3
    );
}

#[test]
fn a_hunk_patch_is_the_header_and_that_hunk() {
    let diff = "diff --git a/f b/f\nindex 1..2 100644\n--- a/f\n+++ b/f\n@@ -1 +1 @@\n-a\n+b\n@@ -9 +9 @@\n-y\n+z\n";
    assert_eq!(
        hunk_patch(diff, "@@ -9 +9 @@\n-y\n+z").as_deref(),
        Some("diff --git a/f b/f\nindex 1..2 100644\n--- a/f\n+++ b/f\n@@ -9 +9 @@\n-y\n+z\n")
    );
    assert!(hunk_patch(diff, "@@ -9 +9 @@\n-y\n+q").is_none());
    assert!(
        hunk_patch(diff, "@@ -1 +1 @@\n-a").is_none(),
        "a whole hunk only"
    );
}

#[test]
fn going_back_to_files_that_need_a_filter_left_out_changes_nothing() {
    let Some(w) = World::new() else {
        return;
    };
    let dir = &w.tree;
    write(dir, ".gitattributes", "a.txt filter=own\n");
    sh(dir, &["add", "."]);
    sh(dir, &["commit", "-qm", "attributes"]);
    write(dir, "a.txt", "at the point\n");
    let point = create(dir, KEY, CheckpointKind::Turn, None, None).unwrap();
    sh(dir, &["checkout", "-q", "--", "a.txt"]);
    write(dir, "since.md", "made since\n");
    // Older than the index, the file is known to be as committed without reading it.
    let file = std::fs::File::options().write(true).open(dir.join("a.txt"));
    let before = std::time::SystemTime::now() - std::time::Duration::from_secs(60);
    file.unwrap().set_modified(before).unwrap();
    sh(dir, &["update-index", "-q", "--refresh"]);
    let ran = w.main.with_file_name("ran");
    let filter = format!("touch {}; cat", ran.display());
    sh(dir, &["config", "filter.own.smudge", &filter]);

    let n = point.checkpoint.n;
    for error in [
        restore(dir, KEY, n).unwrap_err(),
        revert_file(dir, KEY, "a.txt", &point.checkpoint.commit).unwrap_err(),
    ] {
        let error = String::from(error);
        assert!(error.contains("filter “own” that this project"), "{error}");
        assert_eq!(read(dir, "a.txt").as_deref(), Some("one\n"));
        assert_eq!(read(dir, "since.md").as_deref(), Some("made since\n"));
    }
    assert!(!ran.exists());
    // A file without the filter goes back, and so does all of it with nothing left out.
    write(dir, "b.txt", "changed\n");
    revert_file(dir, KEY, "b.txt", "HEAD").unwrap();
    assert_eq!(read(dir, "b.txt").as_deref(), Some("bee\n"));
    sh(dir, &["config", "--remove-section", "filter.own"]);
    restore(dir, KEY, n).unwrap();
    assert_eq!(read(dir, "a.txt").as_deref(), Some("at the point\n"));
    assert!(!dir.join("since.md").exists());
}
