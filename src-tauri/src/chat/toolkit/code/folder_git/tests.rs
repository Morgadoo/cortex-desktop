//! What Git sees where it opens the files of a folder, and that all it did there it still does.

use std::ffi::OsString;
use std::os::unix::fs::symlink;
use std::os::unix::process::CommandExt;
use std::process::Output;
use std::sync::atomic::{AtomicBool, Ordering};

use super::super::testing::{opened, out, sh, World};
use super::super::{checkpoints, commit_at, integration, workspace, worktrees};
use super::*;

/// A project beside a folder that is not part of it, where Git runs isolated.
fn world() -> Option<World> {
    if isolation().is_none() {
        assert_ne!(
            std::env::var("CORTEX_REQUIRE_BWRAP").as_deref(),
            Ok("1"),
            "Bubblewrap required but unavailable"
        );
        eprintln!("SKIP: bubblewrap unavailable");
        return None;
    }
    let w = World::new(false)?;
    let outside = w.base.path().join("outside");
    std::fs::create_dir(&outside).unwrap();
    std::fs::write(outside.join("a.txt"), OUTSIDE).unwrap();
    Some(w)
}

const OUTSIDE: &str = "outside of the project\n";

fn outside(w: &World) -> PathBuf {
    w.base.path().canonicalize().unwrap().join("outside")
}

/// The person's own Git settings, for the rest of the test.
fn person(w: &World, settings: &str) {
    let file = w.base.path().join("gitconfig");
    std::fs::write(&file, settings).unwrap();
    task_shell::PERSON.set(Some(file));
}

fn script(path: &Path, body: &str) {
    cortex_machines::testing::program(path, &format!("#!/bin/sh\n{body}\n"));
}

/// What `line` prints where `git` was to run, in its place.
fn in_place_of(git: &Command, line: &str) -> String {
    let mut args: Vec<OsString> = git.get_args().map(OsString::from).collect();
    args.truncate(args.iter().position(|a| a == "--").unwrap() + 1);
    let mut there = Command::new(git.get_program());
    there.args(args).args(["sh", "-c", line]).env_clear();
    for (name, value) in git.get_envs() {
        there.env(name, value.unwrap());
    }
    // What `git` has open for bubblewrap, under the same numbers.
    let args: Vec<_> = git.get_args().map(|a| a.to_string_lossy()).collect();
    let open: Vec<i32> = args
        .windows(2)
        .filter(|pair| {
            ["bind-fd", "bind-data"]
                .iter()
                .any(|end| pair[0].ends_with(end))
        })
        .map(|pair| pair[1].parse().unwrap())
        .collect();
    // SAFETY: only `fcntl`, on descriptors that `git` keeps open meanwhile.
    unsafe {
        there.pre_exec(move || {
            for file in &open {
                libc::fcntl(*file, libc::F_SETFD, 0);
            }
            Ok(())
        });
    }
    let said = there.output().unwrap();
    let errors = String::from_utf8_lossy(&said.stderr).into_owned();
    format!("{}{errors}", String::from_utf8_lossy(&said.stdout))
}

fn text(run: &Output) -> String {
    assert!(run.status.success(), "{run:?}");
    String::from_utf8_lossy(&run.stdout).into_owned()
}

#[test]
fn git_sees_the_repository_s_files_and_no_others() {
    let Some(w) = world() else { return };
    let task = w.task(&w.add(), "Look");
    let away = outside(&w);
    for folder in [w.repo.as_path(), Path::new(&task.worktree)] {
        symlink(&away, folder.join("link")).unwrap();
        for args in [
            &["status"][..],
            &["add", "-A"],
            &["update-index", "--add", "--", "a.txt"],
            &["diff-index", "HEAD"],
            &["checkout-index", "-a"],
            &["apply", "--cached"],
        ] {
            let git = git_in(folder, args, &[]).unwrap();
            let seen = in_place_of(
                &git,
                &format!("cat a.txt; cat link/a.txt {}/a.txt", away.display()),
            );
            assert!(seen.starts_with("one\ntwo\nthree\n"), "{args:?}: {seen}");
            assert!(!seen.contains(OUTSIDE.trim()), "{args:?}: {seen}");
            // The Git folder is for Git: not where it was, nor where anyone could look for it.
            let seen = in_place_of(&git, "ls .git/ /git; ls $GIT_DIR/HEAD | wc -l");
            assert!(!seen.contains("HEAD\n") && seen.contains("1\n"), "{seen}");
            // It cannot be told anything for the next time.
            let line = "for f in config hooks/pre-commit; do echo x >> $GIT_DIR/$f; done";
            in_place_of(&git, line);
            let config = std::fs::read_to_string(w.repo.join(".git/config")).unwrap();
            assert!(!config.ends_with("x\n"));
            assert!(!w.repo.join(".git/hooks/pre-commit").exists());
            // Files are changed only by what writes them.
            in_place_of(&git, "echo new > made");
            let made = std::fs::remove_file(folder.join("made")).is_ok();
            assert_eq!(made, args[0] == "checkout-index", "{args:?}");
            let line =
                "for f in /proc/self /sys/class/net/lo $HOME; do test -e $f && echo $f; done";
            assert_eq!(in_place_of(&git, line), "", "{args:?}");
        }
        std::fs::remove_file(folder.join("link")).unwrap();
    }
}

/// The project's name is another folder's when Git starts: it works in the project it was made
/// for, where bubblewrap takes that open, and writes nothing into the other one.
#[test]
fn git_works_in_the_folder_it_was_prepared_for() {
    let Some(w) = world() else { return };
    let run = |args| Run {
        dir: &w.repo,
        args,
        base: "HEAD",
        env: &[],
        ui_text: &str::to_string,
    };
    let bwrap = isolation().unwrap();
    let ready = |args, mounts_open| {
        let run = run(args);
        let bwrap = Bubblewrap {
            mounts_open,
            ..bwrap
        };
        let repo = inside::Repository::of(&run).unwrap();
        repo.git(bwrap, &run, None).unwrap().unwrap()
    };
    // By their paths, as where bubblewrap takes nothing open.
    std::fs::remove_file(w.repo.join("a.txt")).unwrap();
    let mut by_path = ready(&["checkout-index", "-a"], false);
    assert!(!by_path.get_args().any(|a| a == "--bind-fd"));
    text(&by_path.output().unwrap());
    assert!(w.repo.join("a.txt").exists());
    if !bwrap.mounts_open {
        return;
    }
    std::fs::remove_file(w.repo.join("a.txt")).unwrap();
    let mut git = ready(&["checkout-index", "-a"], true);
    let (moved, other) = (w.base.path().join("moved"), outside(&w));
    std::fs::rename(&w.repo, &moved).unwrap();
    std::fs::rename(&other, &w.repo).unwrap();
    text(&git.output().unwrap());
    let read = |dir: &Path| std::fs::read_to_string(dir.join("a.txt")).unwrap();
    assert!(read(&moved).starts_with("one\n"));
    assert_eq!(read(&w.repo), OUTSIDE);
    assert_eq!(std::fs::read_dir(&w.repo).unwrap().count(), 1);
}

/// Commits are compared, listed and merged from Git's own objects: also the attributes of the
/// files, which Git would take from the folder.
#[test]
fn what_runs_outside_the_view_opens_no_file() {
    let Some(w) = world() else { return };
    std::fs::create_dir(w.repo.join("sub")).unwrap();
    std::fs::write(w.repo.join("sub/.gitattributes"), "*.txt text\n").unwrap();
    w.commit(&w.repo, ".gitattributes", "*.txt text\n", "attributes");
    let lines = |first, last| format!("{first}\ntwo\nthree\nfour\n{last}\n");
    w.commit(&w.repo, "a.txt", &lines("one", "five"), "a");
    let task = w.task(&w.add(), "Look");
    let folder = Path::new(&task.worktree);
    w.commit(folder, "a.txt", &lines("1", "five"), "a");
    w.commit(folder, "sub/b.txt", "new\n", "b");
    // Both changed it, so a merge looks at how it is merged.
    w.commit(&w.repo, "a.txt", &lines("one", "5"), "a");
    let since = format!("{}...HEAD", task.base_commit);
    for args in [
        &["diff", "--numstat", "-z", "-M", &since][..],
        &["diff", "--name-status", "-z", "HEAD~1", "HEAD"],
        &["diff", "-M", "HEAD~2", "HEAD"],
        &["diff", "--cached", "--raw", "-z"],
        &["diff-index", "--cached", "--raw", "-z", "HEAD"],
        &["ls-files", "--stage", "-z"],
        &["ls-tree", "-r", "HEAD"],
        &["log", "-1", "--format=%h"],
        &["show", "HEAD:a.txt"],
        &["cat-file", "-p", "HEAD:a.txt"],
        &["rev-list", "--count", &since],
        &["read-tree", "HEAD"],
        &["write-tree"],
        &["fetch", w.repo.to_str().unwrap(), "main"],
    ] {
        assert!(!opens_files(args), "{args:?}");
        let files = opened(folder, || drop(run(folder, args, &[]).unwrap()));
        assert!(files.is_empty(), "{args:?}: {files:?}");
    }
    let files = opened(folder, || {
        workspace::branch_changes(&task.worktree, &task.base_commit).unwrap();
    });
    assert!(files.is_empty(), "{files:?}");
    let [ours, theirs] = ["main", &task.branch].map(|b| out(&w.repo, &["rev-parse", b]));
    let files = opened(&w.repo, || {
        let tree = integration::merge_tree(&w.repo, &ours, &theirs, &str::to_string).unwrap();
        assert!(tree.is_some());
    });
    assert!(files.is_empty(), "{files:?}");
    // That this would show it.
    let patch = out(folder, &["diff", "HEAD~2", "HEAD"]) + "\n";
    let files = opened(folder, || {
        let undo = ["apply", "--cached", "-R", "-"];
        worktrees::run_input(folder, &undo, &[], Some(patch.as_bytes())).unwrap();
    });
    assert_eq!(files, [".gitattributes"]);
    assert!(opens_files(&["apply", "--cached"]));
}

/// While folders of a project change places with links, over and over, what the app stores and
/// writes stays in the project.
#[test]
fn files_come_from_the_folder_and_go_to_it_whatever_changes_meanwhile() {
    let Some(w) = world() else { return };
    let task = w.task(&w.add(), "Trade");
    let folder = PathBuf::from(&task.worktree);
    let away = outside(&w);
    std::fs::write(folder.join(".gitignore"), "l*\n").unwrap();
    let pairs: Vec<_> = (0..40)
        .map(|n| (folder.join(format!("w{n}")), folder.join(format!("l{n}"))))
        .collect();
    for (own, link) in &pairs {
        std::fs::create_dir(own).unwrap();
        std::fs::write(own.join("a.txt"), "of the project\n").unwrap();
        symlink(&away, link).unwrap();
    }
    let point = checkpoints::capture(&folder).unwrap();
    let foreign = out(
        &w.repo,
        &["hash-object", away.join("a.txt").to_str().unwrap()],
    );
    let stop = AtomicBool::new(false);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            use rustix::fs::{renameat_with, RenameFlags, CWD};
            let mut round = 0_u64;
            while !stop.load(Ordering::Relaxed) {
                for (own, link) in &pairs {
                    let _ = renameat_with(CWD, own, CWD, link, RenameFlags::EXCHANGE);
                }
                round += 1;
                std::thread::sleep(std::time::Duration::from_micros(round * 397 % 2000));
            }
        });
        let wrong = (0..40).find_map(|n| {
            // A run may fail, for a name that is a link then.
            if let Ok(tree) = checkpoints::capture(&folder) {
                let files = out(&w.repo, &["ls-tree", "-r", &tree]);
                if files.contains(&foreign) {
                    return Some(format!("stored in run {n}"));
                }
            }
            let names: Vec<_> = (0..40).map(|n| format!("w{n}/a.txt")).collect();
            let names: Vec<_> = names.iter().map(String::as_str).collect();
            let _ = checkpoints::write_from(&folder, &point, &names);
            let there = std::fs::read_to_string(away.join("a.txt")).unwrap();
            (there != OUTSIDE).then(|| format!("written in run {n}"))
        });
        stop.store(true, Ordering::Relaxed);
        assert_eq!(wrong, None);
    });
    assert_eq!(std::fs::read_dir(&away).unwrap().count(), 1);
}

/// The layouts a repository can have, each with the folder to work in.
fn layouts(w: &World) -> Vec<(&'static str, PathBuf)> {
    let root = w.base.path().canonicalize().unwrap();
    let at = |name: &str| root.join(name);
    let of = |name: &str| at(name).to_str().unwrap().to_string();
    let main = w.repo.to_str().unwrap();
    std::fs::create_dir_all(w.repo.join("sub/deep")).unwrap();
    w.commit(&w.repo, "sub/deep/b.txt", "b\n", "sub");
    sh(
        &w.repo,
        &["worktree", "add", "-q", "-b", "side", &of("linked")],
    );
    sh(&root, &["clone", "-q", "--shared", main, &of("lent")]);
    sh(&root, &["init", "-q", "-b", "main", &of("fresh")]);
    std::fs::write(at("fresh").join("a.txt"), "new\n").unwrap();
    sh(&root, &["clone", "-q", main, &of("sparse")]);
    sh(&at("sparse"), &["sparse-checkout", "set", "nothing"]);
    sh(&w.repo, &["config", "uploadpack.allowFilter", "true"]);
    let (from, partial) = (format!("file://{main}"), of("partial"));
    sh(
        &root,
        &["clone", "-q", "--filter=blob:none", &from, &partial],
    );
    // One with a submodule, and its worktree, where the submodule has a Git folder of its own.
    sh(&root, &["clone", "-q", main, &of("whole")]);
    let file = ["-c", "protocol.file.allow=always"];
    let add = [&file[..], &["submodule", "-q", "add", main, "vendor/part"]].concat();
    sh(&at("whole"), &add);
    sh(&at("whole"), &["commit", "-qm", "submodule"]);
    sh(
        &at("whole"),
        &["worktree", "add", "-q", "-b", "side", &of("side")],
    );
    let update = [&file[..], &["submodule", "-q", "update", "--init"]].concat();
    sh(&at("side"), &update);
    let made = [
        "linked", "lent", "fresh", "sparse", "partial", "whole", "side",
    ]
    .map(|name| (name, at(name)));
    let inside = ("the submodule", at("whole").join("vendor/part"));
    [("main", w.repo.clone())]
        .into_iter()
        .chain(made)
        .chain([inside])
        .collect()
}

/// In every layout, what the app reads, stores and commits is what Git does without isolation.
#[test]
fn every_kind_of_repository_works_as_without_it() {
    let Some(w) = world() else { return };
    for (name, folder) in layouts(&w) {
        works_as_without_it(&w, name, &folder);
    }
}

fn works_as_without_it(w: &World, name: &str, folder: &Path) {
    sh(folder, &["config", "user.name", "Ana"]);
    sh(folder, &["config", "user.email", "ana@example.com"]);
    std::fs::write(folder.join("new é.txt"), "new\n").unwrap();
    std::fs::write(folder.join("a.txt"), "changed\n").unwrap();
    std::fs::write(folder.join(".gitignore"), "left*\n").unwrap();
    std::fs::write(folder.join("left.txt"), "left out\n").unwrap();
    // Another repository, and a worktree of one, are no part of this one.
    sh(folder, &["init", "-q", "other"]);
    let own = folder.join("own");
    sh(
        &w.repo,
        &["worktree", "add", "-q", "--detach", own.to_str().unwrap()],
    );
    for args in [
        &["status", "--porcelain"][..],
        &["diff", "HEAD"],
        &["diff", "--stat"],
        &[
            "ls-files",
            "--cached",
            "--others",
            "--exclude-standard",
            "a.txt",
            "new é.txt",
        ],
    ] {
        let plain = task_shell::worktree_git(folder, args).output().unwrap();
        let inside = git_in(folder, args, &[]).unwrap();
        assert_eq!(
            inside.get_program(),
            isolation().unwrap().program,
            "{name}: {args:?}"
        );
        let inside = { inside }.output().unwrap();
        assert_eq!(inside.stdout, plain.stdout, "{name}: {args:?}: {inside:?}");
        assert_eq!(inside.stderr, plain.stderr, "{name}: {args:?}");
        assert_eq!(inside.status, plain.status, "{name}: {args:?}: {inside:?}");
    }
    // Nothing is stored yet in a repository without a commit.
    let new = untracked(folder).unwrap();
    let new: Vec<_> = new.iter().filter(|new| *new != "a.txt").collect();
    assert_eq!(new, [".gitignore", "new é.txt", "other/", "own/"], "{name}");

    // The same tree as Git makes of it by itself.
    let tree = checkpoints::capture(folder).unwrap();
    let index = w.base.path().canonicalize().unwrap().join("index");
    let _ = std::fs::remove_file(&index);
    let env = [("GIT_INDEX_FILE", index.as_os_str())];
    let git = |args: &[&str]| {
        let mut git = task_shell::worktree_git(folder, args);
        text(&git.envs(env).output().unwrap())
    };
    if name != "fresh" {
        git(&["read-tree", "HEAD"]);
    }
    let left = ["other", "own"].map(|name| format!(":(exclude,literal){name}"));
    git(&["add", "-A", "--", &left[0], &left[1]]);
    assert_eq!(git(&["write-tree"]).trim(), tree, "{name}");

    // And back to it.
    std::fs::write(folder.join("a.txt"), "again\n").unwrap();
    std::fs::remove_file(folder.join("new é.txt")).unwrap();
    checkpoints::write_from(folder, &tree, &["a.txt", "new é.txt"]).unwrap();
    let read = |file: &str| std::fs::read_to_string(folder.join(file)).unwrap();
    assert_eq!(
        (read("a.txt"), read("new é.txt")),
        ("changed\n".into(), "new\n".into())
    );

    sh(
        &w.repo,
        &["worktree", "remove", "--force", own.to_str().unwrap()],
    );
    std::fs::remove_dir_all(folder.join("other")).unwrap();
    commit_at(
        folder.to_str().unwrap(),
        "all of it",
        "HEAD",
        &str::to_string,
    )
    .unwrap();
    assert_eq!(out(folder, &["rev-parse", "HEAD^{tree}"]), tree, "{name}");
    // Without a look at any file, Git still knows them all.
    assert_eq!(out(folder, &["diff-files"]), "", "{name}");

    // Moving a checkout forward, as a merge on this computer does.
    let old = out(folder, &["rev-parse", "--verify", "-q", "HEAD^^{tree}"]);
    let old = if old.is_empty() { &tree } else { &old };
    let ahead = ["commit-tree", old, "-p", "HEAD", "-m", "ahead"];
    let ahead = run(folder, &ahead, &[]).unwrap().trim().to_string();
    run(folder, &["merge", "--ff-only", "-q", &ahead], &[]).unwrap();
    assert_eq!(out(folder, &["rev-parse", "HEAD"]), ahead, "{name}");
    assert_eq!(out(folder, &["diff", "HEAD", "--stat"]), "", "{name}");
}

/// `[filter "own"]`, for `*.txt` in the project.
fn with_a_filter(w: &World, clean: &str, smudge: &str) -> String {
    w.commit(
        &w.repo,
        ".gitattributes",
        "*.txt filter=own\n",
        "attributes",
    );
    the_filter(clean, smudge)
}

fn the_filter(clean: &str, smudge: &str) -> String {
    format!("[filter \"own\"]\n\tclean = {clean}\n\tsmudge = {smudge}\n")
}

#[test]
fn the_person_s_filters_run_there() {
    let Some(w) = world() else { return };
    let up = w.base.path().join("up");
    script(&up, "exec tr a-z A-Z");
    let settings = with_a_filter(&w, up.to_str().unwrap(), "tr A-Z a-z");
    let task = w.task(&w.add(), "Filter");
    person(&w, &settings);
    let folder = Path::new(&task.worktree);
    std::fs::write(folder.join("a.txt"), "small\n").unwrap();
    let tree = checkpoints::capture(folder).unwrap();
    assert_eq!(
        out(folder, &["cat-file", "-p", &format!("{tree}:a.txt")]),
        "SMALL"
    );
    std::fs::write(folder.join("a.txt"), "other\n").unwrap();
    checkpoints::apply_tree(folder, "HEAD", &tree).unwrap();
    let back = std::fs::read_to_string(folder.join("a.txt")).unwrap();
    assert_eq!(back, "small\n");
    commit_at(&task.worktree, "small", "HEAD", &str::to_string).unwrap();
    assert_eq!(out(folder, &["cat-file", "-p", "HEAD:a.txt"]), "SMALL");
}

/// With the real Git LFS, where it is installed: set up by the person, and by the repository as
/// `git lfs install --local` does.
#[test]
fn git_lfs_keeps_and_brings_back_its_files() {
    let version = Command::new("git-lfs").arg("version").output();
    if !version.is_ok_and(|out| out.status.success()) {
        eprintln!("SKIP: git-lfs is not installed");
        return;
    }
    let parts = [
        ("clean", "git-lfs clean -- %f"),
        ("smudge", "git-lfs smudge -- %f"),
        ("process", "git-lfs filter-process"),
        ("required", "true"),
    ];
    let large = "a large file\n".repeat(100_000);
    for by_the_person in [true, false] {
        let Some(w) = world() else { return };
        let attributes = "*.bin filter=lfs diff=lfs merge=lfs -text\n";
        w.commit(&w.repo, ".gitattributes", attributes, "attributes");
        let task = w.task(&w.add(), "Large");
        if by_the_person {
            let lines: String = parts.map(|(k, v)| format!("\t{k} = {v}\n")).concat();
            person(&w, &format!("[filter \"lfs\"]\n{lines}"));
        } else {
            for (part, value) in parts {
                sh(&w.repo, &["config", &format!("filter.lfs.{part}"), value]);
            }
        }
        let pointer = |folder: &Path, of: &str| {
            let stored = out(folder, &["cat-file", "-p", &format!("{of}:a.bin")]);
            stored.starts_with("version https://git-lfs") && stored.contains("size 1300000")
        };
        let read = |folder: &Path| std::fs::read_to_string(folder.join("a.bin")).unwrap();
        // Git LFS has no folder yet, in the repository that the worktree is of.
        let folder = Path::new(&task.worktree);
        std::fs::write(folder.join("a.bin"), &large).unwrap();
        let point = checkpoints::capture(folder).unwrap();
        assert!(pointer(folder, &point), "{by_the_person}");
        std::fs::write(folder.join("a.bin"), "changed\n").unwrap();
        checkpoints::apply_tree(folder, "HEAD", &point).unwrap();
        assert!(read(folder) == large, "{by_the_person}");
        commit_at(&task.worktree, "large", "HEAD", &str::to_string).unwrap();
        assert!(pointer(folder, "HEAD"));
        assert_eq!(super::super::changes(&task.worktree).unwrap().files, []);

        // The main checkout takes the commit, and the file with it.
        let merge = ["merge", "-q", "--ff-only", &task.branch];
        text(&git_in(&w.repo, &merge, &[]).unwrap().output().unwrap());
        assert!(read(&w.repo) == large, "{by_the_person}");
        std::fs::write(w.repo.join("a.bin"), "changed\n").unwrap();
        let point = checkpoints::capture(&w.repo).unwrap();
        assert!(!pointer(&w.repo, &point));

        // Content that is not on this computer cannot come: nothing is written, and it is said.
        std::fs::remove_dir_all(w.repo.join(".git/lfs/objects")).unwrap();
        let back = checkpoints::apply_tree(&w.repo, &point, "HEAD").unwrap_err();
        let back = String::from(back);
        assert!(back.contains("cortex.unconfined"), "{back}");
        assert_eq!(read(&w.repo), "changed\n");
    }
}

/// A filter that needs another file of the computer fails, and nothing is stored or written
/// without it; the person can let that repository's Git use the whole computer.
#[test]
fn a_filter_that_needs_more_says_what_to_do() {
    let Some(w) = world() else { return };
    let key = outside(&w).join("a.txt");
    let with_key = format!("cat {} -", key.display());
    let mut settings = with_a_filter(&w, &with_key, "sed 1d");
    let task = w.task(&w.add(), "Key");
    person(&w, &settings);
    let folder = Path::new(&task.worktree);
    std::fs::write(folder.join("a.txt"), "text\n").unwrap();
    let name = w.repo.to_str().unwrap();
    let way_out = format!("git config --global --add cortex.unconfined '{name}'");
    let head = out(folder, &["rev-parse", "HEAD"]);
    let said = String::from(checkpoints::capture(folder).unwrap_err());
    assert!(said.contains(&way_out), "{said}");
    let said = commit_at(&task.worktree, "text", "HEAD", &str::to_string).unwrap_err();
    assert!(String::from(said).contains(&way_out));
    assert_eq!(out(folder, &["rev-parse", "HEAD"]), head);

    // The repository cannot say it of itself.
    sh(&w.repo, &["config", "cortex.unconfined", "*"]);
    assert!(checkpoints::capture(folder).is_err());
    settings.push_str(&format!("[cortex]\n\tunconfined = {name}\n"));
    person(&w, &settings);
    let tree = checkpoints::capture(folder).unwrap();
    let stored = out(folder, &["cat-file", "-p", &format!("{tree}:a.txt")]);
    assert_eq!(stored, format!("{OUTSIDE}text"));

    // Files are not half written either.
    person(&w, &the_filter("cat", &with_key));
    let before = std::fs::read_to_string(folder.join("a.txt")).unwrap();
    std::fs::write(folder.join("new.md"), "new\n").unwrap();
    let back = checkpoints::apply_tree(folder, &tree, "HEAD");
    assert!(String::from(back.unwrap_err()).contains(&way_out));
    assert_eq!(
        std::fs::read_to_string(folder.join("a.txt")).unwrap(),
        before
    );
}

/// A filter that the person has not installed is no reason to stop, as in Git.
#[test]
fn a_filter_that_is_not_installed_is_as_none() {
    let Some(w) = world() else { return };
    let settings = with_a_filter(&w, "cortex-no-such-program", "cortex-no-such-program");
    person(&w, &settings);
    std::fs::write(w.repo.join("a.txt"), "text\n").unwrap();
    let tree = checkpoints::capture(&w.repo).unwrap();
    let stored = out(&w.repo, &["cat-file", "-p", &format!("{tree}:a.txt")]);
    assert_eq!(stored, "text");
}

/// The person's own list of files to ignore counts, wherever it is.
#[test]
fn what_the_person_ignores_stays_out() {
    let Some(w) = world() else { return };
    let list = w.base.path().join("my ignored files");
    std::fs::write(&list, "*.log\n").unwrap();
    person(
        &w,
        &format!("[core]\n\texcludesFile = {}\n", list.display()),
    );
    std::fs::write(w.repo.join("a.log"), "log\n").unwrap();
    std::fs::write(w.repo.join("b.txt"), "b\n").unwrap();
    assert_eq!(untracked(&w.repo).unwrap(), ["b.txt"]);
    // One that the repository names has to be such a list.
    sh(
        &w.repo,
        &[
            "config",
            "core.excludesFile",
            outside(&w).join("a.txt").to_str().unwrap(),
        ],
    );
    let said = String::from(untracked(&w.repo).unwrap_err());
    assert!(said.contains("list of ignored files"), "{said}");
}

#[test]
fn a_repository_with_parts_elsewhere_is_refused_with_the_way_out() {
    let Some(w) = world() else { return };
    let said = |w: &World| String::from(checkpoints::capture(&w.repo).unwrap_err());
    let away = outside(&w);
    sh(
        &w.repo,
        &["config", "core.worktree", away.to_str().unwrap()],
    );
    let refused = String::from(untracked(&w.repo).unwrap_err());
    assert!(!refused.is_empty());
    sh(
        &w.repo,
        &["config", "core.worktree", w.base.path().to_str().unwrap()],
    );
    let refused = said(&w);
    assert!(refused.contains("keeps its files in"), "{refused}");
    assert!(refused.contains("cortex.unconfined"), "{refused}");
    sh(&w.repo, &["config", "--unset", "core.worktree"]);
    checkpoints::capture(&w.repo).unwrap();

    let info = w.repo.join(".git/info");
    std::fs::rename(&info, away.join("info")).unwrap();
    symlink(away.join("info"), &info).unwrap();
    let refused = said(&w);
    assert!(
        refused.contains(".git/info") && refused.contains("cortex.unconfined"),
        "{refused}"
    );
    // It is what a turn without a restore point says, in the person's language.
    let told = |said: &str, text: Text<'_>| {
        super::super::what_to_do(&w.repo, &["add"], said, text).unwrap()
    };
    assert_eq!(told(&refused, &str::to_string), refused);
    crate::chat::ui_language::remember_shown(&w.config, "pt");
    let theirs = super::super::in_their_words(&w.config, ChatError::Invalid(refused));
    let theirs = String::from(theirs);
    let place = info.canonicalize().unwrap();
    assert!(!theirs.contains("another place") && !theirs.contains("Here Git"));
    assert!(theirs.contains("cortex.unconfined") && !place.starts_with(&w.repo));
    assert!(theirs.contains(&format!("{} é uma ligação", info.display())));
    let shown = crate::chat::ui_language::shown_text(&w.config);
    assert_eq!(told(&theirs, &shown), theirs);
}

/// A commit takes what is staged, signed with the person's own keys, and reads no file.
#[test]
fn a_commit_is_the_person_s_own_and_opens_no_file() {
    let Some(w) = World::new(false) else { return };
    let noted = w.base.path().join("noted");
    let sign = w.base.path().join("sign");
    script(
        &sign,
        &format!(
            "cat > /dev/null; echo signed >> {}\necho '[GNUPG:] SIG_CREATED D 1 8 00 1 X' >&2\n\
             printf -- '-----BEGIN PGP SIGNATURE-----\\n\\nbWFkZQ==\\n-----END PGP SIGNATURE-----\\n'",
            noted.display()
        ),
    );
    let clean = format!("tee -a {}", noted.display());
    let filter = with_a_filter(&w, &clean, "cat");
    // Of the same length and time as what was staged, so that only its content can tell.
    sh(&w.repo, &["config", "core.trustctime", "false"]);
    let then = std::time::SystemTime::now() - std::time::Duration::from_secs(60);
    let written = |path: &str| {
        let file = std::fs::File::open(w.repo.join(path)).unwrap();
        file.set_modified(then).unwrap();
    };
    std::fs::write(w.repo.join("a.txt"), "staged\n").unwrap();
    written("a.txt");
    sh(&w.repo, &["add", "a.txt"]);
    std::fs::write(w.repo.join("a.txt"), "chance\n").unwrap();
    written("a.txt");
    written(".git/index");
    let signing = format!(
        "[commit]\n\tgpgSign = true\n[gpg]\n\tprogram = {}\n",
        sign.display()
    );
    person(&w, &format!("{filter}{signing}"));
    let nowhere = tempfile::tempdir().unwrap();
    let args = ["commit", "-q", "-m", "message"];
    let index = checkpoints::TempIndex::copy(&w.repo).unwrap();
    let commit = || {
        let mut commit = committing(&w.repo, &args, "HEAD", nowhere.path())?;
        text(&commit.envs(index.env()).output().unwrap());
        Ok(())
    };
    index.unseen(commit).unwrap();
    index.keep(&w.repo).unwrap();
    task_shell::PERSON.set(None);
    assert_eq!(std::fs::read_to_string(&noted).unwrap(), "signed\n");
    assert!(out(&w.repo, &["cat-file", "-p", "HEAD"]).contains("gpgsig"));
    assert_eq!(out(&w.repo, &["cat-file", "-p", "HEAD:a.txt"]), "staged");
    assert_eq!(out(&w.repo, &["status", "--porcelain"]), "M a.txt");
}

/// A worktree is deleted with nothing beyond it, and not when Git itself would refuse.
#[test]
fn deleting_a_worktree_keeps_what_its_links_lead_to_and_git_s_refusals() {
    let Some(w) = World::new(false) else { return };
    let away = w.base.path().join("away");
    std::fs::create_dir(&away).unwrap();
    std::fs::write(away.join("a.txt"), OUTSIDE).unwrap();
    let task = w.task(&w.add(), "Gone");
    let folder = Path::new(&task.worktree);
    symlink(&away, folder.join("link")).unwrap();
    let name = task.worktree.as_str();
    sh(&w.repo, &["worktree", "lock", name]);
    let said = worktrees::delete_worktree(&w.repo, folder, true).unwrap_err();
    assert!(String::from(said).contains("locked") && folder.exists());
    sh(&w.repo, &["worktree", "unlock", name]);
    let own = PathBuf::from(out(folder, &["rev-parse", "--absolute-git-dir"]));
    std::fs::create_dir_all(own.join("modules/part")).unwrap();
    let said = worktrees::delete_worktree(&w.repo, folder, false).unwrap_err();
    assert!(String::from(said).contains("submodules") && folder.exists());
    std::fs::remove_dir_all(own.join("modules")).unwrap();
    let said = worktrees::delete_worktree(&w.repo, folder, false).unwrap_err();
    assert!(String::from(said).contains("New changes") && folder.exists());
    let said = worktrees::delete_worktree(&w.repo, &w.repo, true).unwrap_err();
    assert!(String::from(said).contains("worktree") && w.repo.exists());
    worktrees::delete_worktree(&w.repo, folder, true).unwrap();
    assert!(!folder.exists() && !own.exists());
    assert_eq!(
        std::fs::read_to_string(away.join("a.txt")).unwrap(),
        OUTSIDE
    );
}

/// In the view the Git folder is at another place, where a condition of the settings can hold, and a
/// path or a link can lead to another file. The settings are those that were read outside.
#[test]
fn settings_in_the_view_are_those_that_were_read() {
    let Some(w) = world() else { return };
    w.commit(&w.repo, ".gitattributes", "*.txt filter=own\n", "rules");
    let more = w.repo.canonicalize().unwrap().join("more");
    std::fs::write(
        &more,
        "[filter \"own\"]\n\tclean = \"cat; echo filtered\"\n",
    )
    .unwrap();
    let more = more.to_str().unwrap();
    let climbs = format!("../..{more}");
    symlink(&climbs, w.repo.join(".git/link")).unwrap();
    for (key, path) in [
        ("includeIf.gitdir:/git/**.path", more),
        ("include.path", &climbs),
        ("include.path", "link"),
    ] {
        sh(&w.repo, &["config", key, path]);
        let text = format!("{key} {path}");
        std::fs::write(w.repo.join("a.txt"), &text).unwrap();
        commit_at(w.repo.to_str().unwrap(), "changed", "HEAD", &str::to_string).unwrap();
        assert_eq!(out(&w.repo, &["show", "HEAD:a.txt"]), text);
        sh(&w.repo, &["config", "--unset", key]);
    }
    // The same for the file of settings that each worktree can have.
    sh(&w.repo, &["config", "extensions.worktreeConfig", "true"]);
    sh(&w.repo, &["config", "--worktree", "include.path", &climbs]);
    std::fs::write(w.repo.join("a.txt"), "of the worktree\n").unwrap();
    commit_at(w.repo.to_str().unwrap(), "changed", "HEAD", &str::to_string).unwrap();
    assert_eq!(out(&w.repo, &["show", "HEAD:a.txt"]), "of the worktree");
    // What others who share the repository need goes in as well.
    sh(&w.repo, &["config", "core.sharedRepository", "0666"]);
    // In a folder that Git makes for it now: one that an earlier object made stays as it was.
    let new = (0..).find(|n| {
        std::fs::write(w.repo.join("a.txt"), format!("for all of us {n}\n")).unwrap();
        let id = out(&w.repo, &["hash-object", "--no-filters", "a.txt"]);
        !w.repo.join(".git/objects").join(&id[..2]).exists()
    });
    assert!(new.is_some());
    commit_at(w.repo.to_str().unwrap(), "shared", "HEAD", &str::to_string).unwrap();
    let id = out(&w.repo, &["rev-parse", "HEAD:a.txt"]);
    let made = w.repo.join(".git/objects").join(&id[..2]);
    let mode = std::os::unix::fs::PermissionsExt::mode(&made.metadata().unwrap().permissions());
    assert_eq!(mode & 0o002, 0o002, "{mode:o}");
}

/// Of how a repository says that it is stored, the view takes what stays in its Git folder.
#[test]
fn a_repository_stored_elsewhere_is_refused_by_the_name_of_the_setting() {
    let Some(w) = world() else { return };
    let away = format!("files://{}", outside(&w).display());
    let status = |dir: &Path| git_in(dir, &["status", "--porcelain"], &[]);
    for (version, key, value) in [
        ("0", "extensions.madeUp", "x"),
        ("1", "extensions.refStorage", away.as_str()),
    ] {
        sh(
            &w.repo,
            &["config", "core.repositoryFormatVersion", version],
        );
        sh(&w.repo, &["config", key, value]);
        let said = String::from(status(&w.repo).unwrap_err());
        assert!(said.contains(&key.to_lowercase()), "{said}");
        assert!(said.contains("cortex.unconfined"), "{said}");
        let config = w.repo.join(".git/config");
        sh(
            w.base.path(),
            &["config", "-f", config.to_str().unwrap(), "--unset", key],
        );
    }
    // Git stops at this one before the app can look, and it is named all the same.
    let config = w.repo.join(".git/config");
    let usual = std::fs::read_to_string(&config).unwrap();
    let unknown = format!("{usual}[extensions]\n\tmadeUp = x\n");
    std::fs::write(&config, unknown).unwrap();
    let said = String::from(status(&w.repo).unwrap_err());
    assert!(
        said.contains("the setting extensions.madeup, which"),
        "{said}"
    );
    std::fs::write(&config, usual).unwrap();
    for format in [&["--object-format=sha256"][..], &["--ref-format=reftable"]] {
        let dir = w.base.path().join(&format[0][2..]);
        let init = [&["init", "-q", dir.to_str().unwrap()][..], format].concat();
        sh(w.base.path(), &init);
        sh(&dir, &["config", "extensions.partialClone", "origin"]);
        std::fs::write(dir.join("a.txt"), "a\n").unwrap();
        assert_eq!(text(&status(&dir).unwrap().output().unwrap()), "?? a.txt\n");
    }
}

/// A merge that is to look at signatures does it with the person's program or not at all.
#[test]
fn signatures_are_not_checked_with_another_program_than_the_person_s() {
    let Some(w) = world() else { return };
    let ran = w.repo.join("ran");
    let gpg = w.base.path().join("gpg");
    script(&gpg, &format!("echo mine >> '{}'; exit 1", ran.display()));
    let head = out(&w.repo, &["rev-parse", "HEAD"]);
    let tree = out(&w.repo, &["rev-parse", "HEAD^{tree}"]);
    let by = "a <a@example.invalid> 1 +0000";
    let signed = format!("tree {tree}\nparent {head}\nauthor {by}\ncommitter {by}\ngpgsig -----BEGIN PGP SIGNATURE-----\n \n YQ==\n -----END PGP SIGNATURE-----\n\nsigned\n");
    let file = w.base.path().join("signed");
    std::fs::write(&file, signed).unwrap();
    let store = ["hash-object", "-t", "commit", "-w", file.to_str().unwrap()];
    let tip = out(&w.repo, &store);
    let merge = || git_in(&w.repo, &["merge", "--ff-only", "-q", &tip], &[]);
    let whole = w.repo.canonicalize().unwrap();
    let asks = format!(
        "[merge]\n\tverifySignatures = true\n[gpg]\n\tprogram = {}\n",
        gpg.display()
    );
    person(&w, &asks);
    let said = String::from(merge().unwrap_err());
    assert!(said.contains("merge.verifysignatures"), "{said}");
    assert!(
        said.contains("cortex.unconfined") && !ran.exists(),
        "{said}"
    );
    // The way out that it names runs the person's.
    person(
        &w,
        &format!("{asks}[cortex]\n\tunconfined = {}\n", whole.display()),
    );
    assert!(!merge().unwrap().output().unwrap().status.success());
    assert!(ran.exists());
    // What the person asks for, the repository does not take back.
    person(&w, &asks);
    sh(&w.repo, &["config", "merge.verifySignatures", "false"]);
    let said = String::from(merge().unwrap_err());
    assert!(said.contains("merge.verifysignatures"), "{said}");
    // Nor does it ask for what the person does not want, and an option counts like the setting.
    person(&w, "[merge]\n\tverifySignatures = false\n");
    sh(&w.repo, &["config", "merge.verifySignatures", "true"]);
    let flag = ["merge", "--verify-signatures", "--ff-only", "-q", &tip];
    let said = String::from(git_in(&w.repo, &flag, &[]).unwrap_err());
    assert!(said.contains("--verify-signatures"), "{said}");
    text(&merge().unwrap().output().unwrap());
    assert_eq!(out(&w.repo, &["rev-parse", "HEAD"]), tip);
    task_shell::PERSON.set(None);
}
