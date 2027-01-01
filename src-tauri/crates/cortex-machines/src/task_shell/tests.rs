//! Tests of the task shell's command lines (with a fake runner and fake host entries) and real
//! runs under bubblewrap and the host's rootless Podman, each skipped where it cannot run.

use super::*;
use std::cell::RefCell;
use std::process::Command;

fn joined(args: &[OsString]) -> String {
    args.iter()
        .map(|a| a.to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join(" ")
}

fn shell<'a>(tree: &'a Path, dir: &'a Path, network: bool, line: &'a str) -> TaskShell<'a> {
    TaskShell {
        worktree: tree,
        made_here: true,
        workdir: dir,
        network,
        program: Program::Shell(line),
        timeout_secs: 30,
        checked: Checked::default(),
        packages: None,
    }
}

#[test]
fn the_container_is_locked_down_and_sees_only_the_worktree() {
    let tree = Path::new("/data/worktrees/t1");
    let dir = Path::new("/data/worktrees/t1/src");
    let git = tree.join(".git");
    let args = podman_args(
        &shell(tree, dir, false, "echo hi"),
        Some(&git),
        Path::new("/data/caches/p1/container"),
        DEFAULT_IMAGE,
        "cortex-task-x",
        Path::new("/cache/env-x"),
    );
    let text = joined(&args);
    for wanted in [
        "run --rm --init",
        "--pull=never",
        "--userns=keep-id",
        "--cap-drop=all",
        "--security-opt no-new-privileges",
        "--read-only",
        "--pids-limit 4096",
        "--http-proxy=false",
        "--log-driver none",
        "--timeout 35",
        "--name cortex-task-x",
        "--network none",
        "--volume /data/worktrees/t1:/data/worktrees/t1:z",
        "--volume /data/worktrees/t1/.git:/data/worktrees/t1/.git:ro",
        "--volume /data/caches/p1/container:/cache:z",
        "--env-file /cache/env-x",
        "--workdir /data/worktrees/t1/src",
    ] {
        assert!(text.contains(wanted), "{wanted} missing from {text}");
    }
    // Three mounts and nothing more: no home, no socket, no other host path.
    assert_eq!(args.iter().filter(|a| *a == "--volume").count(), 3);
    for never in [
        "--privileged",
        "--cap-add",
        "label=disable",
        "seccomp=unconfined",
        "--env-host",
        "podman.sock",
        "/run/user",
        "--device",
        "--mount",
        "--network host",
    ] {
        assert!(!text.contains(never), "{never} in {text}");
    }
    for never in ["--pid", "--ipc", "--uts", "--cgroupns", "--group-add"] {
        assert!(
            !args.iter().any(|a| {
                let a = a.to_string_lossy();
                a == never || a.starts_with(&format!("{never}="))
            }),
            "{never} in {text}"
        );
    }
    // The image, then the command, last; nothing after the image is an option of Podman.
    let at = args.iter().position(|a| a == DEFAULT_IMAGE).unwrap();
    assert_eq!(&args[at + 1..], ["sh", "-c", "echo hi"].map(OsString::from));
}

/// The way to the package store is three files, and without it the command lines are the same but
/// for them.
#[test]
fn a_command_gets_its_own_way_to_the_store_and_nothing_else_changes() {
    let (tree, folder) = (Path::new("/w"), Path::new("/run/user/1/cortex/x"));
    let line = |made_here, packages| {
        let spec = TaskShell {
            made_here,
            packages,
            ..shell(tree, tree, false, "npm ci")
        };
        let podman = podman_args(&spec, None, Path::new("/c"), "img", "n", Path::new("/e"));
        let bwrap = bwrap_args(&spec, None, Path::new("/c"), system_mounts(&merged_usr));
        (joined(&podman), joined(&bwrap))
    };
    let relay = "/run/cortex-packages/relay /run/cortex-packages/socket ";
    for (made_here, z) in [(true, ",z"), (false, "")] {
        let (podman, bwrap) = line(made_here, Some(folder));
        let volumes =
            [("socket", "rw"), ("relay", "ro"), ("ca.pem", "ro")].map(|(file, access)| {
                let from = folder.join(file);
                let from = from.display();
                format!("--volume {from}:/run/cortex-packages/{file}:{access}{z} ")
            });
        let mounts = [
            ("socket", "--bind"),
            ("relay", "--ro-bind"),
            ("ca.pem", "--ro-bind"),
        ];
        let mounts = mounts.map(|(file, flag)| {
            let from = folder.join(file);
            format!("{flag} {} /run/cortex-packages/{file} ", from.display())
        });
        let without = |text: String, own: &[String]| {
            own.iter().fold(text, |text, own| {
                assert_eq!(text.matches(own.as_str()).count(), 1, "{own} in {text}");
                text.replace(own.as_str(), "")
            })
        };
        let own = [volumes.as_slice(), &[relay.to_owned()]].concat();
        let podman = without(podman, &own);
        let own = [mounts.as_slice(), &[relay.to_owned()]].concat();
        let bwrap = without(bwrap, &own);
        assert_eq!((podman, bwrap), line(made_here, None));
    }
}

/// Podman would read a part of it as another mount, or as an option.
#[test]
fn the_folder_of_the_way_to_the_store_is_checked_as_the_others() {
    let tree = Path::new("/w");
    let with = |packages| TaskShell {
        packages,
        ..shell(tree, tree, false, "npm ci")
    };
    assert_eq!(with(Some(Path::new("/run/way"))).check_paths(), Ok(()));
    for odd in ["/run/a:b", "/run/a,b", "/run/a\nb", "/run/../b", "run"] {
        assert!(with(Some(Path::new(odd))).check_paths().is_err(), "{odd:?}");
    }
}

#[test]
fn the_network_follows_the_spec_and_argv_is_not_a_shell() {
    let tree = Path::new("/w");
    let script = ["-c".to_string(), "print(1)".to_string()];
    let spec = TaskShell {
        program: Program::Argv("python3", &script),
        ..shell(tree, tree, true, "")
    };
    let args = podman_args(&spec, None, Path::new("/c"), "img", "n", Path::new("/e"));
    let text = joined(&args);
    assert!(!text.contains("--network"));
    assert_eq!(args.iter().filter(|a| *a == "--volume").count(), 2);
    assert!(text.ends_with("img python3 -c print(1)"), "{text}");
}

fn merged_usr(path: &Path) -> HostEntry {
    match path.to_str().unwrap() {
        "/usr" | "/etc" | "/opt" => HostEntry::Dir,
        "/bin" => HostEntry::Link("usr/bin".into()),
        "/lib64" => HostEntry::Link("usr/lib64".into()),
        _ => HostEntry::Missing,
    }
}

#[test]
fn bubblewrap_binds_the_system_read_only_and_nothing_of_the_user() {
    let tree = Path::new("/data/worktrees/t1");
    let git = tree.join(".git");
    let args = bwrap_args(
        &shell(tree, tree, true, "make"),
        Some(&git),
        Path::new("/home/u/.cache/cortex/task-shell"),
        system_mounts(&merged_usr),
    );
    let text = joined(&args);
    for wanted in [
        "--unshare-all --unshare-user --disable-userns --die-with-parent --new-session --cap-drop ALL",
        "--ro-bind /usr /usr",
        "--ro-bind /etc /etc",
        "--ro-bind /opt /opt",
        "--symlink usr/bin /bin",
        "--symlink usr/lib64 /lib64",
        "--dev /dev --proc /proc --tmpfs /tmp --tmpfs /var/tmp --tmpfs /run",
        "--bind /data/worktrees/t1 /data/worktrees/t1",
        "--ro-bind /data/worktrees/t1/.git /data/worktrees/t1/.git",
        "--bind /home/u/.cache/cortex/task-shell /cache",
        "--chdir /data/worktrees/t1",
        "--remount-ro / -- sh -c make",
    ] {
        assert!(text.contains(wanted), "{wanted} missing from {text}");
    }
    // The network stays off even when the session allows it (abstract sockets, design D4), and
    // the root of the host is never bound.
    assert!(!text.contains("--share-net"));
    assert!(!text.contains("--ro-bind / /") && !text.contains("--bind / /"));
    assert!(!text.contains("/sbin") && !text.contains("/nix"));
    assert!(bwrap_possible(&merged_usr));
    assert!(!bwrap_possible(&|_: &Path| HostEntry::Missing));
}

#[test]
fn podman_relabels_only_a_folder_the_app_made() {
    let tree = Path::new("/data/worktrees/t1");
    let env = Path::new("/c/x.env");
    let args = |made_here| {
        let spec = TaskShell {
            made_here,
            ..shell(tree, tree, false, "make")
        };
        joined(&podman_args(
            &spec,
            None,
            Path::new("/c"),
            "img",
            "name",
            env,
        ))
    };
    let (task, theirs) = (args(true), args(false));
    assert!(task.contains("--volume /data/worktrees/t1:/data/worktrees/t1:z"));
    assert!(!task.contains("label=disable"));
    assert!(theirs.contains("--volume /data/worktrees/t1:/data/worktrees/t1:rw"));
    assert!(task.contains("--volume /c:/cache:z ") && theirs.contains("--volume /c:/cache:rw "));
    assert!(theirs.contains("--security-opt label=disable"));
}

#[test]
fn paths_that_could_escape_are_refused() {
    let base = tempfile::tempdir().unwrap();
    let tree = base.path().canonicalize().unwrap();
    let ok = shell(&tree, &tree, false, "true");
    let climbed = tree.join("..").join("other");
    let notes = tempfile::tempdir().unwrap();
    let notes = notes.path();
    assert!(shell(&tree, &climbed, false, "")
        .check(&tree, notes)
        .is_err());
    let other = Path::new("/etc");
    assert!(shell(&tree, other, false, "").check(&tree, notes).is_err());
    assert!(shell(Path::new("rel"), Path::new("rel"), false, "")
        .check(&tree, notes)
        .is_err());
    for bad in ["/w/a:b", "/w/a,b", "/w/a\nb"] {
        assert!(check_mount_path(Path::new(bad)).is_err(), "{bad:?}");
    }
    // A folder without a `.git` gets an empty one, once every path was checked.
    assert!(!tree.join(".git").exists());
    let git = |shell: &TaskShell<'_>| {
        shell
            .check(&tree, notes)
            .map(|git| git.unwrap().path().to_owned())
    };
    #[cfg(target_os = "linux")]
    for _ in 0..2 {
        let kept = ok.check(&tree, notes).unwrap().unwrap();
        assert_eq!(kept.path(), tree.join(".git"));
        assert_eq!(std::fs::read_dir(kept.path()).unwrap().count(), 0);
        drop(kept);
        assert!(!tree.join(".git").exists());
    }
    // A worktree's `.git` file is mounted read-only; a `.git` link is refused.
    std::fs::write(tree.join(".git"), "gitdir: /r/.git/worktrees/t\n").unwrap();
    assert_eq!(git(&ok), Ok(tree.join(".git")));
    #[cfg(unix)]
    {
        std::fs::remove_file(tree.join(".git")).unwrap();
        std::os::unix::fs::symlink("/etc/passwd", tree.join(".git")).unwrap();
        assert!(git(&ok).unwrap_err().contains("link"));
    }
}

#[test]
fn image_names_that_read_as_options_are_refused() {
    assert!(check_image(DEFAULT_IMAGE).is_ok());
    assert!(DEFAULT_IMAGE.contains("@sha256:"));
    for bad in ["", "--privileged", "img name", "img\n"] {
        assert!(check_image(bad).is_err(), "{bad:?}");
    }
}

/// Answers `image exists` and `pull` as told, and records what it was asked.
struct Fake {
    exists: bool,
    pull: Result<Finished, String>,
    asked: RefCell<Vec<String>>,
}

impl Runner for Fake {
    fn podman(&self, args: &[&str], _limit: Duration) -> Result<Finished, String> {
        self.asked.borrow_mut().push(args.join(" "));
        match args[0] {
            "image" => Ok(Finished {
                ok: self.exists,
                stderr: String::new(),
            }),
            _ => self.pull.clone(),
        }
    }
}

fn fake(exists: bool, pull_ok: bool) -> Fake {
    Fake {
        exists,
        pull: Ok(Finished {
            ok: pull_ok,
            stderr: "Error: unable to reach registry".into(),
        }),
        asked: RefCell::new(Vec::new()),
    }
}

#[test]
fn the_image_is_pulled_once_when_missing() {
    let present = fake(true, true);
    assert_eq!(
        ensure_image(&present, "img", &|| false),
        Ok(ImageReady::Present)
    );
    assert_eq!(*present.asked.borrow(), ["image exists img"]);

    let missing = fake(false, true);
    assert_eq!(
        ensure_image(&missing, "img", &|| false),
        Ok(ImageReady::Pulled)
    );
    assert_eq!(
        *missing.asked.borrow(),
        ["image exists img", "pull --quiet img"]
    );

    let offline = fake(false, false);
    let error = ensure_image(&offline, "img", &|| false).unwrap_err();
    assert!(error.contains("unable to reach registry"), "{error}");

    let never = fake(true, true);
    assert!(ensure_image(&never, "--privileged", &|| false).is_err());
    assert!(never.asked.borrow().is_empty());
}

/// Answers `image exists` per image name; pulls always work.
struct Images(&'static [&'static str], RefCell<Vec<String>>);

impl Runner for Images {
    fn podman(&self, args: &[&str], _limit: Duration) -> Result<Finished, String> {
        self.1.borrow_mut().push(args.join(" "));
        Ok(Finished {
            ok: args[0] != "image" || self.0.contains(&args[2]),
            stderr: String::new(),
        })
    }
}

#[test]
fn the_workbench_image_is_the_default_when_it_is_built() {
    const BENCH: &str = "localhost/cortex-workbench:abc";
    let bench = BENCH;
    let built = Images(&[BENCH, DEFAULT_IMAGE], RefCell::default());
    let chosen = choose_image(&built, None, bench, &|| false).unwrap();
    assert_eq!(
        (chosen.image.as_str(), chosen.kind),
        (bench, ImageKind::Workbench)
    );
    assert!(!chosen.pulled);
    // An empty setting is no setting.
    assert_eq!(
        choose_image(&built, Some("  "), bench, &|| false)
            .unwrap()
            .kind,
        ImageKind::Workbench
    );
    // A named image wins, and is never swapped for the workbench's.
    let named = choose_image(&built, Some(DEFAULT_IMAGE), bench, &|| false).unwrap();
    assert_eq!(named.kind, ImageKind::Configured);

    // Not built: the plain image, pulled once when missing; the workbench is never built here.
    let none = Images(&[], RefCell::default());
    let plain = choose_image(&none, None, bench, &|| false).unwrap();
    assert_eq!(
        (plain.image.as_str(), plain.kind, plain.pulled),
        (DEFAULT_IMAGE, ImageKind::Plain, true)
    );
    assert!(none
        .1
        .borrow()
        .iter()
        .all(|a| !a.contains("build") && !a.contains(&format!("pull --quiet {bench}"))));
}

#[test]
fn the_environment_has_no_home_and_no_secrets() {
    let env = environment(Path::new("/w/calc-2ce5/fix"));
    let get = |k: &str| env.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
    assert_eq!(get("HOME"), Some("/nonexistent"));
    assert_eq!(get("CARGO_HOME"), Some("/cache/cargo"));
    assert!(env
        .iter()
        .all(|(k, v)| !k.contains("KEY") && !k.contains("TOKEN") && !v.contains("/home")));
}

#[test]
fn test_tools_write_their_caches_outside_the_worktree() {
    let env = environment(Path::new("/w/calc-2ce5/fix it"));
    let get = |k: &str| env.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
    assert_eq!(get("PYTHONDONTWRITEBYTECODE"), Some("1"));
    assert_eq!(
        get("CARGO_TARGET_DIR"),
        Some("/cache/tasks/calc-2ce5-fix_it/target")
    );
    assert_eq!(
        get("PYTEST_ADDOPTS"),
        Some("-o cache_dir=/cache/tasks/calc-2ce5-fix_it/pytest")
    );
    assert_eq!(
        get("MYPY_CACHE_DIR"),
        Some("/cache/tasks/calc-2ce5-fix_it/mypy")
    );
    assert_eq!(
        get("RUFF_CACHE_DIR"),
        Some("/cache/tasks/calc-2ce5-fix_it/ruff")
    );
    // Another task has its own.
    let other = environment(Path::new("/w/calc-2ce5/other"));
    assert!(other
        .iter()
        .any(|(_, v)| v.contains("/cache/tasks/calc-2ce5-other/")));
}

/// What a task that is gone built goes; another task's stays, and so does what a link leads to.
#[test]
fn what_a_task_built_goes_with_it() {
    let base = tempfile::tempdir().unwrap();
    let (tasks, away) = (base.path().join("tasks"), base.path().join("away"));
    let trees: Vec<PathBuf> = ["done", "same", "work", "link"]
        .iter()
        .map(|name| Path::new("/w/calc-2ce5").join(name))
        .collect();
    for tree in &trees[..3] {
        std::fs::create_dir_all(tasks.join(task_key(tree)).join("target/debug")).unwrap();
    }
    std::fs::create_dir(&away).unwrap();
    std::fs::write(away.join("mine"), "x").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(&away, tasks.join(task_key(&trees[3]))).unwrap();
    let gone = [trees[0].clone(), trees[1].clone(), trees[3].clone()];
    // An archived task and an active one can have had the same folder.
    let kept = [trees[1].clone(), trees[2].clone()];
    for _ in 0..2 {
        remove_built(&tasks, &gone, &kept).unwrap();
        let left = |tree: &Path| tasks.join(task_key(tree)).symlink_metadata().is_ok();
        assert_eq!(
            trees.iter().map(|t| left(t)).collect::<Vec<_>>(),
            [false, true, true, false]
        );
        assert!(away.join("mine").exists());
    }
}

/// A worktree with a `.git` file, as `git worktree add` makes it, in a temporary folder under
/// the user's cache (so the host's Podman sees the same path from a toolbox).
pub(super) fn real_tree() -> Option<(tempfile::TempDir, PathBuf)> {
    let base = std::env::var_os("HOME").map(PathBuf::from)?.join(".cache");
    std::fs::create_dir_all(&base).ok()?;
    let dir = tempfile::Builder::new()
        .prefix("cortex-task-shell-test")
        .tempdir_in(base)
        .ok()?;
    let tree = dir.path().canonicalize().ok()?;
    std::fs::write(tree.join(".git"), "gitdir: /nowhere\n").ok()?;
    Some((dir, tree))
}

/// The probe's home and sentinel are outside the worktree and must be hidden.
const PROBE: &str = "echo in > inside.txt && echo inside-ok; \
                     echo y > /etc/cortex-y 2>/dev/null || echo etc-write-fails; \
                     echo z > .git 2>/dev/null || echo git-write-fails; \
                     touch /cache/probe && echo cache-ok";

/// [`PROBE`] for `tree`, with a sentinel file made next to it (removed when dropped).
fn probe_for(tree: &Path) -> (tempfile::TempDir, String) {
    let home = tempfile::tempdir_in(tree.parent().unwrap()).unwrap();
    std::fs::write(home.path().join("sentinel"), "hidden").unwrap();
    let probe = format!("{}; {PROBE}", home_probe(home.path()));
    (home, probe)
}

fn check_probe(output: &str, tree: &Path, home: &Path) {
    for wanted in [
        "inside-ok",
        "home-write-fails",
        "etc-write-fails",
        "git-write-fails",
        "home-hidden",
        "cache-ok",
    ] {
        assert!(output.contains(wanted), "{wanted} missing: {output}");
    }
    assert_eq!(
        std::fs::read_to_string(tree.join("inside.txt")).unwrap(),
        "in\n"
    );
    assert!(!home.join("x").exists());
    assert!(!Path::new("/etc/cortex-y").exists());
    assert_eq!(
        std::fs::read_to_string(tree.join(".git")).unwrap(),
        "gitdir: /nowhere\n"
    );
}

pub(super) fn unavailable(required: Option<&str>) {
    assert_ne!(required, Some("1"), "Bubblewrap required but unavailable");
    crate::testing::skipped("bubblewrap unavailable");
}

#[test]
#[should_panic(expected = "Bubblewrap required")]
fn required_bubblewrap_cannot_skip() {
    unavailable(Some("1"));
}

#[test]
fn a_real_bubblewrap_run_writes_only_the_worktree() {
    let Some(bwrap) = crate::detect::find_on_path("bwrap") else {
        unavailable(std::env::var("CORTEX_REQUIRE_BWRAP").ok().as_deref());
        return;
    };
    let Some((_keep, tree)) = real_tree() else {
        unavailable(std::env::var("CORTEX_REQUIRE_BWRAP").ok().as_deref());
        return;
    };
    let cache = tempfile::tempdir().unwrap();
    let (home, probe) = probe_for(&tree);
    let spec = shell(&tree, &tree, true, &probe);
    let notes = tempfile::tempdir().unwrap();
    let git = spec.check(&tree, notes.path()).unwrap();
    let args = bwrap_args(
        &spec,
        git.as_ref().map(KeptGit::path),
        cache.path(),
        system_mounts(&host_entry),
    );
    let out = Command::new(bwrap)
        .args(&args)
        .env_clear()
        .envs(environment(&tree))
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    if !out.status.success() && text.is_empty() {
        // No user namespaces here (some CI runners): the app counts bubblewrap as missing.
        unavailable(std::env::var("CORTEX_REQUIRE_BWRAP").ok().as_deref());
        eprintln!(
            "bubblewrap cannot run here: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        return;
    }
    check_probe(&text, &tree, home.path());
    assert!(cache.path().join("probe").exists());
}

#[cfg(target_os = "linux")]
#[test]
fn linked_task_commits_only_its_branch() {
    use std::process::Command;
    if !Command::new("bwrap")
        .args(["--ro-bind", "/", "/", "--unshare-all", "true"])
        .status()
        .is_ok_and(|s| s.success())
    {
        unavailable(std::env::var("CORTEX_REQUIRE_BWRAP").ok().as_deref());
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let repo = tmp.path();
    let tree = repo.join("tree");
    let git = |args: &[&str]| {
        let out = host_git_at(repo)
            .args(["-c", "user.name=test", "-c", "user.email=test"])
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
        String::from_utf8(out.stdout).unwrap()
    };
    git(&["init", "-q", "-b", "main"]);
    git(&["commit", "--allow-empty", "-qm", "base"]);
    git(&["worktree", "add", "-qb", "cortex/check", "tree"]);
    git(&["pack-refs", "--all"]);
    git(&["config", "user.name", "Host"]);
    git(&["config", "user.email", "host-default"]);
    std::fs::write(repo.join(".git/info/exclude"), "private-local\n").unwrap();
    std::fs::write(repo.join("global-ignore"), "private-global\n").unwrap();
    git(&[
        "config",
        "core.excludesFile",
        repo.join("global-ignore").to_str().unwrap(),
    ]);
    let hook = repo.join(".git/hooks/reference-transaction");
    crate::testing::program(&hook, "#!/bin/sh\nexit 1\n");
    let before = git(&["rev-parse", "main"]);
    let cache = tempfile::tempdir().unwrap();
    let spec = shell(&tree, &tree, false, "set -e; git status; touch private-local private-global; echo done > result; git add -A; git diff --cached; git commit -m done; git -c user.email=explicit commit --allow-empty -m override; git branch main; git tag private; git repack -ad; git pack-refs --all; git update-index --assume-unchanged result; echo changed > result");
    let view = Linked::prepare(repo, &tree, "cortex/check", before.trim(), repo).unwrap();
    let mut args = bwrap_args(
        &spec,
        spec.check(&tree, cache.path())
            .unwrap()
            .as_ref()
            .map(KeptGit::path),
        cache.path(),
        system_mounts(&host_entry),
    );
    add_mounts(&mut args, view.mounts());
    let out = Command::new("bwrap")
        .env_clear()
        .envs(environment(&tree))
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    assert!(!String::from_utf8_lossy(&out.stderr).contains("packed-refs.lock"));
    view.finish().unwrap();
    assert_eq!(git(&["show", "cortex/check:result"]), "done\n");
    assert_eq!(git(&["rev-parse", "main"]), before);
    assert_eq!(git(&["ls-tree", "--name-only", "cortex/check"]), "result\n");
    assert_eq!(
        git(&["log", "-2", "--format=%an %ae %ce", "cortex/check"]),
        "Host explicit explicit\nHost host-default host-default\n"
    );
    assert!(git(&["-C", "tree", "diff"]).contains("+changed"));
    assert!(git(&["tag"]).is_empty());
    git(&["fsck"]);
    assert!(Linked::prepare(repo, &tree, "cortex/other", before.trim(), repo).is_err());
}

#[cfg(target_os = "linux")]
#[test]
fn offline_cargo_builds_in_the_task_cache() {
    use std::process::Command;
    if !Command::new("bwrap")
        .args(["--ro-bind", "/", "/", "--unshare-all", "true"])
        .status()
        .is_ok_and(|s| s.success())
    {
        unavailable(std::env::var("CORTEX_REQUIRE_BWRAP").ok().as_deref());
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let tree = tmp.path();
    std::fs::write(
        tree.join("Cargo.toml"),
        "[package]\nname='sample'\nversion='0.1.0'\nedition='2021'\n[lib]\npath='lib.rs'\n",
    )
    .unwrap();
    std::fs::write(
        tree.join("lib.rs"),
        "#[test] fn works() {assert_eq!(2+2,4);}",
    )
    .unwrap();
    let cache = tempfile::tempdir().unwrap();
    let spec = shell(tree, tree, false, "cargo test --offline");
    let mut args = bwrap_args(&spec, None, cache.path(), system_mounts(&host_entry));
    add_mounts(&mut args, development_tools(tree, false));
    let out = Command::new("bwrap")
        .env_clear()
        .envs(environment(tree))
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    assert!(!tree.join("target").exists());
    assert!(cache
        .path()
        .join("tasks")
        .join(task_key(tree))
        .join("target/debug")
        .is_dir());
}

/// How to call the Podman of this computer, when it has the plain image: a test never downloads
/// one.
pub(super) fn podman_here() -> Option<Vec<OsString>> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    let prefix =
        crate::detect::podman_prefixes(&crate::detect::find_on_path, crate::detect::in_container())
            .into_iter()
            .find(|p| crate::detect::answers(p));
    let Some(prefix) = prefix else {
        crate::testing::skipped("no Podman here");
        return None;
    };
    if !PrefixRunner(&prefix)
        .podman(&["image", "exists", DEFAULT_IMAGE], EXISTS_LIMIT)
        .is_ok_and(|f| f.ok)
    {
        crate::testing::skipped("no Podman with the plain image");
        return None;
    }
    Some(prefix)
}

#[test]
fn a_real_podman_run_writes_only_the_worktree() {
    let Some(prefix) = podman_here() else {
        return;
    };
    let runner = PrefixRunner(&prefix);
    let Some((_keep, tree)) = real_tree() else {
        return;
    };
    let (home, probe) = probe_for(&tree);
    let spec = shell(&tree, &tree, false, &probe);
    let notes = tempfile::tempdir().unwrap();
    let git = spec.check(&tree, notes.path()).unwrap();
    let env_file = tree.join(".env-file-for-test");
    let lines: String = environment(&tree)
        .iter()
        .map(|(k, v)| format!("{k}={v}\n"))
        .collect();
    std::fs::write(&env_file, lines).unwrap();
    let name = format!("cortex-task-test-{}", std::process::id());
    let cache = tempfile::tempdir_in(tree.parent().unwrap()).unwrap();
    let args = podman_args(
        &spec,
        git.as_ref().map(KeptGit::path),
        cache.path(),
        DEFAULT_IMAGE,
        &name,
        &env_file,
    );
    let out = Command::new(&prefix[0])
        .args(&prefix[1..])
        .args(&args)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "podman failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    check_probe(&text, &tree, home.path());
    // `--rm`: nothing is left behind.
    let left = runner
        .podman(&["container", "exists", &name], EXISTS_LIMIT)
        .unwrap();
    assert!(!left.ok);
}

#[test]
fn with_privado_on_no_image_is_downloaded() {
    let none = Images(&[], RefCell::default());
    for named in [None, Some("example.org/image:1")] {
        let refused = choose_image(&none, named, "localhost/bench:1", &|| true);
        assert_eq!(refused.unwrap_err(), NOT_DOWNLOADED);
    }
    assert!(none.1.borrow().iter().all(|asked| !asked.contains("pull")));
    // One that is here already is used.
    let here = Images(&[DEFAULT_IMAGE], RefCell::default());
    assert!(
        !choose_image(&here, None, "localhost/bench:1", &|| true)
            .unwrap()
            .pulled
    );
}

/// Privado turned on while Podman was asked for the image: it is read again before the download.
#[test]
fn an_image_is_not_downloaded_once_privado_is_turned_on() {
    struct Turning(std::cell::Cell<bool>);
    impl Runner for Turning {
        fn podman(&self, args: &[&str], _: Duration) -> Result<Finished, String> {
            assert_eq!(args[..2], ["image", "exists"], "{args:?}");
            self.0.set(true);
            Ok(Finished {
                ok: false,
                stderr: String::new(),
            })
        }
    }
    let runner = Turning(false.into());
    let refused = ensure_image(&runner, "example.org/image:1", &|| runner.0.get());
    assert_eq!(refused.unwrap_err(), NOT_DOWNLOADED);
}
