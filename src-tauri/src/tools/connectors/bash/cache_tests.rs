//! That a project's caches are its own, and what is removed of them and when. Every folder and
//! volume here is made by the test, under a name of its own.

use std::cell::RefCell;
use std::os::unix::fs::{symlink, PermissionsExt as _};
use std::process::Command;
use std::rc::Rc;

use cortex_machines::task_shell::Finished;
use serde_json::{json, Value};

use super::super::isolation::Backends;
use super::super::stop_tests::{only, podman_here};
use super::super::tests::{task_scope, with_places};
use super::super::BashConnector;
use super::*;
use crate::tools::session_scope::Network;

/// Under the user's cache, so that the host's Podman sees the same paths from a toolbox.
fn world() -> (tempfile::TempDir, PathBuf) {
    let cache = PathBuf::from(std::env::var("HOME").unwrap()).join(".cache");
    fs::create_dir_all(&cache).unwrap();
    let mut dir = tempfile::Builder::new();
    let dir = dir.prefix("cortex-cache-test-").tempdir_in(cache).unwrap();
    let base = dir.path().canonicalize().unwrap();
    (dir, base)
}

fn git(dir: &Path, args: &[&str]) {
    let mut git = Command::new("git");
    git.args(["-c", "user.name=t", "-c", "user.email=t@example.com"]);
    git.args(["-c", "protocol.file.allow=always"]);
    let out = git.arg("-C").arg(dir).args(args).output().unwrap();
    assert!(out.status.success(), "{args:?}: {out:?}");
}

fn repository(path: &Path) -> PathBuf {
    fs::create_dir_all(path).unwrap();
    git(path, &["init", "-q"]);
    git(path, &["commit", "-q", "--allow-empty", "-m", "first"]);
    path.to_path_buf()
}

fn worktree(repo: &Path, path: &Path) -> PathBuf {
    git(
        repo,
        &["worktree", "add", "-q", "--detach", path.to_str().unwrap()],
    );
    path.to_path_buf()
}

fn key_of(path: &Path) -> String {
    key(&Folder::open(path).unwrap()).unwrap().0
}

#[test]
fn the_worktrees_of_a_repository_have_its_key_and_nobody_else_has() {
    let (_dir, base) = world();
    let (one, two) = (repository(&base.join("one")), repository(&base.join("two")));
    let trees = [
        worktree(&one, &base.join("t1")),
        worktree(&one, &base.join("t2")),
    ];
    let mine = key_of(&one);
    assert!(trees.iter().all(|tree| key_of(tree) == mine));
    git(
        &one,
        &["submodule", "add", "-q", two.to_str().unwrap(), "sub"],
    );
    let inside = repository(&one.join("inside"));
    fs::create_dir(one.join("src")).unwrap();
    let same_name = repository(&base.join("elsewhere/one"));
    let others = [
        two,
        one.join("sub"),
        inside,
        one.join("src"),
        same_name,
        base,
    ];
    let mut keys: Vec<_> = others.iter().map(|path| key_of(path)).collect();
    keys.push(mine);
    keys.sort();
    keys.dedup();
    assert_eq!(keys.len(), others.len() + 1);
}

#[test]
fn a_folder_that_says_it_is_of_a_repository_does_not_get_its_key() {
    let (_dir, base) = world();
    let repo = repository(&base.join("repo"));
    let tree = worktree(&repo, &base.join("tree"));
    let liar = base.join("liar");
    fs::create_dir(&liar).unwrap();
    // The file of a real worktree, and one that names an entry which is not there.
    let copied = fs::read_to_string(tree.join(".git")).unwrap();
    let made_up = format!("gitdir: {}/.git/worktrees/none\n", repo.display());
    for said in [copied, made_up] {
        fs::write(liar.join(".git"), said).unwrap();
        assert_ne!(key_of(&liar), key_of(&repo));
    }
    fs::remove_file(liar.join(".git")).unwrap();
    symlink(repo.join(".git"), liar.join(".git")).unwrap();
    assert_ne!(key_of(&liar), key_of(&repo));
}

#[test]
fn another_folder_with_the_name_of_a_project_does_not_get_its_key() {
    let (_dir, base) = world();
    let path = repository(&base.join("repo"));
    let before = key_of(&path);
    let held = Folder::open(&path).unwrap();
    fs::rename(&path, base.join("moved")).unwrap();
    repository(&path);
    assert_ne!(key_of(&path), before);
    // It is the folder that is held that counts, whatever has its name by now.
    assert_eq!(key(&held).unwrap().0, before);
    fs::remove_dir_all(&path).unwrap();
    symlink(base.join("moved"), &path).unwrap();
    assert!(Folder::open(&path).is_err());
}

fn backends() -> Vec<Backends> {
    let bwrap = crate::chat::sandbox::bubblewrap();
    let bwrap = bwrap.map(|bwrap| only(bwrap.clone()));
    let found: Vec<_> = bwrap.into_iter().chain(podman_here()).collect();
    eprintln!("backends: {}", found.len());
    found
}

async fn run(base: &Path, backends: &Backends, tree: &Path, line: &str) -> Value {
    let connector = with_places(BashConnector::new(false, Vec::new()), base);
    let scope = task_scope(tree, Network::Off);
    let input = json!({ "command": line });
    let ran = connector
        .run_task_command_with(input, &scope, backends)
        .await;
    ran.unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn what_a_command_puts_in_its_caches_is_seen_in_its_project_only() {
    let (_dir, base) = world();
    let (one, two) = (repository(&base.join("one")), repository(&base.join("two")));
    let trees = [
        worktree(&one, &base.join("t1")),
        worktree(&one, &base.join("t2")),
    ];
    let shared = shell_dir(&base.join("cache")).join("cache/npm");
    fs::create_dir_all(&shared).unwrap();
    fs::write(shared.join("old"), "").unwrap();
    for backends in backends() {
        let look = "ls -A /cache /cache/npm /cache/.. 2>/dev/null; cat /cache/npm/x; true";
        let write =
            "test -z \"$(ls -A /cache)\" && for d in npm pip uv cargo; do mkdir /cache/$d; \
                     echo mine > /cache/$d/x || exit 1; done";
        let out = run(&base, &backends, &trees[0], write).await;
        assert_eq!(out["exit_code"], 0, "{out}");
        let out = run(&base, &backends, &trees[1], look).await;
        assert!(out["stdout"].as_str().unwrap().contains("mine"), "{out}");
        let out = run(&base, &backends, &two, look).await;
        let said = out["stdout"].as_str().unwrap();
        assert!(!said.contains("mine") && !said.contains("npm"), "{out}");
        // A link left in the caches leads nowhere outside.
        let projects = projects(&base.join("cache"));
        let line = format!("ln -s '{}' /cache/way; ls /cache/way/", projects.display());
        let out = run(&base, &backends, &two, &line).await;
        assert_ne!(out["exit_code"], 0, "{out}");
    }
    assert_eq!(fs::read_dir(&shared).unwrap().count(), 1);
}

/// A background command has the caches of `run`.
#[test]
fn a_background_command_has_the_caches_of_its_project() {
    let (_dir, base) = world();
    if crate::chat::sandbox::bubblewrap().is_none() {
        return;
    }
    let repo = repository(&base.join("repo"));
    let tree = worktree(&repo, &base.join("tree"));
    let cache = base.join("cache");
    let mounts = |tree: &Path| {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let _inside = runtime.enter();
        let scope = task_scope(tree, Network::Off);
        let config = base.join("config");
        let made =
            super::super::in_task_sandbox(&scope, &config, &cache, "true", &[], None).unwrap();
        let made = made.unwrap();
        let args: Vec<_> = made.process.as_std().get_args().collect();
        let at = args.iter().position(|arg| *arg == "/cache").unwrap();
        let from = PathBuf::from(args[at - 1]);
        made.keeper.stop();
        from
    };
    let folder = Folder::open(&repo).unwrap();
    let own = of(&cache, &folder, Isolation::Bubblewrap).unwrap();
    assert_eq!(mounts(&tree), own);
    assert_ne!(mounts(&repository(&base.join("other"))), own);
}

#[test]
fn no_command_runs_isolated_in_a_folder_with_the_caches() {
    let (_dir, base) = world();
    let cache = base.join("app");
    let own = of(
        &cache,
        &Folder::open(&repository(&base.join("repo"))).unwrap(),
        Isolation::Container,
    );
    let own = own.unwrap();
    for folder in [&base, &cache, &own] {
        let folder = Folder::open(folder).unwrap();
        let refused = of(&cache, &folder, Isolation::Bubblewrap);
        let Err(ToolError::AccessDenied(why)) = refused else {
            panic!("{refused:?}");
        };
        let named = format!(" {},", shell_dir(&cache).display());
        assert!(why.contains(&named), "{why}");
    }
}

/// The app's cache folder can be its data folder too, with the worktrees of code tasks in it.
#[test]
fn a_folder_beside_the_caches_runs_isolated() {
    let (_dir, base) = world();
    for name in ["worktrees/t1", "task-shell-notes"] {
        let folder = base.join(name);
        fs::create_dir_all(&folder).unwrap();
        let folder = Folder::open(&folder).unwrap();
        let own = of(&base, &folder, Isolation::Container);
        assert!(own.is_ok_and(|own| own.is_dir()), "{name}");
    }
}

#[test]
fn caches_that_nobody_used_for_long_go() {
    let (_dir, base) = world();
    let app = base.join("app");
    let caches = |name: &str| {
        let folder = Folder::open(&repository(&base.join(name))).unwrap();
        of(&app, &folder, Isolation::Container)
    };
    let (old, new) = (caches("old").unwrap(), caches("new").unwrap());
    let day = Duration::from_secs(24 * 60 * 60);
    let now = SystemTime::now();
    let used = |path: &Path, days: u32| {
        let file = File::options()
            .write(true)
            .open(path.with_file_name(FOLDER))
            .unwrap();
        file.set_modified(now - day * days).unwrap();
    };
    // As Go leaves its modules.
    let module = old.join("go/mod/m");
    fs::create_dir_all(&module).unwrap();
    fs::write(module.join("f"), "").unwrap();
    fs::set_permissions(&module, fs::Permissions::from_mode(0o555)).unwrap();
    let (left, no_time) = (
        projects(&app).join(format!("{GOING}left")),
        projects(&app).join("odd"),
    );
    fs::create_dir_all(left.join("container")).unwrap();
    fs::create_dir(&no_time).unwrap();
    used(&old, 91);
    used(&new, 89);
    remove_unused(&app, now, true).unwrap();
    assert!(old.exists() && left.exists());
    remove_unused(&app, now, false).unwrap();
    assert!(!old.parent().unwrap().exists() && new.exists());
    // What an earlier start did not finish goes; what does not say its time stays.
    assert!(!left.exists() && no_time.exists());
    // A command makes it recent again.
    used(&new, 91);
    let folder = Folder::open(&base.join("new")).unwrap();
    of(&app, &folder, Isolation::Container).unwrap();
    remove_unused(&app, now, false).unwrap();
    assert!(new.exists());
}

/// A command that still runs can put a link where a folder was, after the folder was seen.
#[test]
fn a_link_put_in_the_place_of_a_folder_changes_nothing_outside() {
    let (_dir, base) = world();
    let (going, outside) = (base.join("going"), base.join("outside"));
    let folders = ["a", "b"].map(|name| going.join(name));
    for folder in &folders {
        fs::create_dir_all(folder).unwrap();
        fs::write(folder.join("f"), "").unwrap();
        fs::set_permissions(folder, fs::Permissions::from_mode(0o555)).unwrap();
    }
    fs::create_dir(&outside).unwrap();
    fs::set_permissions(&outside, fs::Permissions::from_mode(0o750)).unwrap();
    let (to, aside) = (outside.clone(), base.join("aside"));
    // Both were seen by the time the first is opened: the other is changed then.
    let changing = crate::support::folder::testing::before_opening(move |path| {
        let first = folders.iter().position(|folder| folder == path);
        if let Some(first) = first.filter(|_| !aside.exists()) {
            let other = &folders[1 - first];
            fs::set_permissions(other, fs::Permissions::from_mode(0o755)).unwrap();
            fs::rename(other, &aside).unwrap();
            symlink(&to, other).unwrap();
        }
    });
    remove_all(&going).unwrap();
    drop(changing);
    assert!(!going.exists() && base.join("aside/f").exists());
    assert_eq!(
        fs::metadata(&outside).unwrap().permissions().mode() & 0o777,
        0o750
    );
}

/// Podman, as it answers about one volume.
#[derive(Clone, Default)]
struct Fake {
    asked: Rc<RefCell<Vec<String>>>,
    there: bool,
    used: bool,
    broken: bool,
}

impl Runner for Fake {
    fn podman(&self, args: &[&str], _: Duration) -> Result<Finished, String> {
        self.asked.borrow_mut().push(args.join(" "));
        let ok = match args[1] {
            _ if self.broken => false,
            "exists" => self.there,
            _ => !self.used,
        };
        let stderr = if self.broken { "cannot connect" } else { "" };
        Ok(Finished {
            ok,
            stderr: stderr.into(),
        })
    }
}

const MINE: &str = "cortex-test-volume";

/// The app's cache folder with the old shared one in it, as a version before left it.
fn before(base: &Path) -> (PathBuf, PathBuf) {
    let old = shell_dir(base).join("cache");
    fs::create_dir_all(old.join("npm")).unwrap();
    fs::write(old.join("npm/x"), "").unwrap();
    (old, shell_dir(base).join("shared-cache-removed"))
}

fn remove(base: &Path, fake: &Fake, another: bool) -> Vec<String> {
    let podman = || Some(Box::new(fake.clone()) as Box<dyn Runner>);
    remove_shared(base, MINE, podman, another).unwrap();
    fake.asked.take()
}

#[test]
fn the_shared_caches_go_once() {
    let (_dir, base) = world();
    let (old, done) = before(&base);
    let fake = Fake {
        there: true,
        ..Fake::default()
    };
    let asked = remove(&base, &fake, false);
    assert_eq!(
        asked,
        [format!("volume exists {MINE}"), format!("volume rm {MINE}")]
    );
    assert!(!old.exists() && !shell_dir(&base).join("old-cache").exists() && done.exists());
    assert_eq!(remove(&base, &fake, false), [""; 0]);
}

#[test]
fn the_shared_caches_stay_while_another_cortex_is_open() {
    let (_dir, base) = world();
    let (old, done) = before(&base);
    assert_eq!(remove(&base, &Fake::default(), true), [""; 0]);
    assert!(old.join("npm/x").exists() && !done.exists());
}

/// Podman has one volume for every profile: a trial with a new one must not take it from the
/// person's own.
#[test]
fn a_new_profile_leaves_the_shared_volume() {
    let (_dir, base) = world();
    let fake = Fake {
        there: true,
        ..Fake::default()
    };
    assert_eq!(remove(&base.join("a"), &fake, false), [""; 0]);
    // Nor when a command, or a run without a window, came before the first start.
    let repo = Folder::open(&repository(&base.join("repo"))).unwrap();
    of(&base.join("b"), &repo, Isolation::Container).unwrap();
    // Nor when the folder is there with nothing in it.
    fs::create_dir_all(shell_dir(&base.join("c"))).unwrap();
    for app in ["a", "b", "c"] {
        assert_eq!(remove(&base.join(app), &fake, false), [""; 0]);
    }
    assert!(shell_dir(&base.join("c"))
        .join("shared-cache-removed")
        .exists());
}

/// Whoever looks at a new profile while it is made sees no folder without its mark.
#[test]
fn the_folder_of_a_new_profile_never_is_without_its_mark() {
    let (_dir, base) = world();
    for n in 0..200 {
        let app = base.join(n.to_string());
        let (shell, seen) = (shell_dir(&app), std::sync::Barrier::new(2));
        std::thread::scope(|scope| {
            scope.spawn(|| {
                seen.wait();
                while !shell.exists() {}
                assert!(shell.join("shared-cache-removed").exists());
            });
            seen.wait();
            assert!(make_shell_dir(&app).unwrap().exists());
        });
        // Nothing else is left beside it.
        assert_eq!(fs::read_dir(&app).unwrap().count(), 1);
    }
    // It could not be made whole: there is none, and the next try is as the first.
    let app = base.join("closed");
    fs::create_dir(&app).unwrap();
    fs::set_permissions(&app, fs::Permissions::from_mode(0o555)).unwrap();
    assert!(make_shell_dir(&app).is_err() && !shell_dir(&app).exists());
    fs::set_permissions(&app, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(make_shell_dir(&app).unwrap().exists());
}

#[test]
fn a_volume_that_cannot_be_removed_is_tried_again_at_the_next_start() {
    let (_dir, base) = world();
    let (_, done) = before(&base);
    let (there, used, broken) = (true, true, true);
    let used = Fake {
        there,
        used,
        ..Fake::default()
    };
    let broken = Fake {
        broken,
        ..Fake::default()
    };
    for fake in [&used, &broken] {
        remove(&base, fake, false);
        assert!(!done.exists());
    }
    remove_shared(&base, MINE, || None, false).unwrap();
    assert!(!done.exists());
    // It is not there any more.
    assert_eq!(remove(&base, &Fake::default(), false).len(), 1);
    assert!(done.exists());
}

#[test]
fn the_shared_folder_stays_while_a_command_has_it() {
    let Some(bwrap) = crate::chat::sandbox::bubblewrap() else {
        return;
    };
    let (_dir, base) = world();
    let (old, done) = before(&base);
    let mut command = Command::new(bwrap);
    command.args(["--ro-bind", "/", "/", "--tmpfs", "/tmp", "--bind"]);
    command.arg(&old).args(["/tmp/old", "--die-with-parent"]);
    let line = "echo in; read -r _; test -e /tmp/old/npm/x";
    let mut command = command
        .args(["sh", "-c", line])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut said = [0; 3];
    io::Read::read_exact(command.stdout.as_mut().unwrap(), &mut said).unwrap();
    let fake = Fake::default();
    assert_eq!(remove(&base, &fake, false), [""; 0]);
    assert!(!done.exists());
    // All of it is still there for the command.
    drop(command.stdin.take());
    assert!(command.wait().unwrap().success());
    remove(&base, &fake, false);
    assert!(!shell_dir(&base).join("old-cache").exists() && done.exists());
}

/// The real Podman does not remove a volume that a container has.
#[test]
fn podman_keeps_a_volume_in_use() {
    use cortex_machines::task_shell::DEFAULT_IMAGE;
    if podman_here().is_none() {
        return;
    }
    let prefix = crate::chat::workbench::podman_prefix().unwrap();
    let podman = |args: &[&str]| {
        let ran = PrefixRunner(prefix).podman(args, Duration::from_secs(60));
        ran.is_ok_and(|ran| ran.ok)
    };
    let (_dir, base) = world();
    let (_, done) = before(&base);
    let name = format!("cortex-test-{}", uuid::Uuid::new_v4().simple());
    assert!(podman(&["volume", "create", &name]));
    let mount = format!("{name}:/cache");
    let made = podman(&[
        "create",
        "--name",
        &name,
        "--volume",
        &mount,
        DEFAULT_IMAGE,
        "true",
    ]);
    let remove = || {
        let podman = || Some(Box::new(PrefixRunner(prefix)) as Box<dyn Runner>);
        remove_shared(&base, &name, podman, false).unwrap();
        (podman_has(prefix, &name), done.exists())
    };
    let in_use = remove();
    let freed = podman(&["rm", &name]);
    let after = remove();
    podman(&["volume", "rm", &name]);
    assert!(made && freed);
    assert_eq!((in_use, after), ((true, false), (false, true)));
}

fn podman_has(prefix: &[std::ffi::OsString], volume: &str) -> bool {
    let asked = ["volume", "exists", volume];
    let ran = PrefixRunner(prefix).podman(&asked, Duration::from_secs(60));
    ran.unwrap().ok
}

#[test]
fn no_test_names_the_volume_of_the_person() {
    assert!(SHARED_VOLUME.starts_with("cortex-test-"));
}
