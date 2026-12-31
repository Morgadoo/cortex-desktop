//! Pushes of files that Git LFS keeps, to a remote that is a folder: with `git-lfs` where it is
//! installed, and with a stand-in for it everywhere.

use std::cell::RefCell;
use std::path::PathBuf;

use sha2::{Digest, Sha256};

use super::super::testing::{out, sh, World};
use super::super::{push, CodeTask};
use super::*;

// The `git-lfs` of a test, on its thread.
thread_local!(pub(super) static PROGRAM: RefCell<Option<PathBuf>> = const { RefCell::new(None) });

fn programs() -> Vec<PathBuf> {
    let stand_in = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/src/chat/toolkit/code/lfs/stand-in.sh"
    );
    let mut programs = vec![PathBuf::from(stand_in)];
    let version = Command::new("git-lfs").arg("version").output();
    if version.is_ok_and(|out| out.status.success()) {
        programs.push("git-lfs".into());
    } else {
        eprintln!("skipped with the real git-lfs: it is not installed");
    }
    programs
}

/// Where Git LFS keeps `content`, under a repository's `lfs/objects`.
fn place(content: &str) -> (String, String) {
    let id = format!("{:x}", Sha256::digest(content));
    (format!("{}/{}/{id}", &id[..2], &id[2..4]), id)
}

struct Lfs {
    w: World,
    task: CodeTask,
    tree: PathBuf,
}

impl Lfs {
    /// A task in a repository with Git LFS as `git lfs install --local` sets it up. Its filter
    /// never runs here: the tests write the pointers themselves.
    fn new(program: &Path, set_up: bool) -> Option<Self> {
        PROGRAM.set(Some(program.into()));
        let w = World::new(true)?;
        if set_up {
            sh(
                &w.repo,
                &["config", "filter.lfs.clean", "git-lfs clean -- %f"],
            );
        }
        let task = w.task(&w.add(), "Large files");
        let tree = PathBuf::from(&task.worktree);
        Some(Self { w, task, tree })
    }

    /// Commits the pointer of `content` as `name`, with the content here unless it is `lost`.
    fn add(&self, name: &str, content: &str, lost: bool) {
        let (path, id) = place(content);
        if !lost {
            let here = self.w.repo.join(".git/lfs/objects").join(path);
            std::fs::create_dir_all(here.parent().unwrap()).unwrap();
            std::fs::write(here, content).unwrap();
        }
        let pointer = format!(
            "version https://git-lfs.github.com/spec/v1\noid sha256:{id}\nsize {}\n",
            content.len()
        );
        self.w.commit(&self.tree, name, &pointer, name);
    }

    fn on_server(&self, content: &str) -> bool {
        self.w
            .remote
            .join("lfs/objects")
            .join(place(content).0)
            .is_file()
    }

    fn push(&self) -> Result<(), String> {
        push(&self.w.config, &self.task.id)
            .map(drop)
            .map_err(String::from)
    }

    /// Whether the server's branch is at the task's.
    fn arrived(&self) -> bool {
        let tip = out(&self.tree, &["rev-parse", "HEAD"]);
        let at = format!("refs/heads/{}", self.task.branch);
        out(&self.w.remote, &["--git-dir=.", "rev-parse", &at]) == tip
    }
}

#[test]
fn a_task_s_push_takes_its_files_and_those_an_earlier_push_left() {
    for program in programs() {
        let Some(lfs) = Lfs::new(&program, true) else {
            return;
        };
        lfs.add("one.bin", "one\n", false);
        // As the app pushed before: no hooks, so no content.
        sh(&lfs.tree, &["push", "-q", "origin", &lfs.task.branch]);
        assert!(!lfs.on_server("one\n"));
        lfs.add("two files é.bin", "two\n", false);
        lfs.push().unwrap();
        assert!(lfs.on_server("one\n") && lfs.on_server("two\n") && lfs.arrived());
        // Nothing new to send, and what the server lost still goes.
        std::fs::remove_dir_all(lfs.w.remote.join("lfs")).unwrap();
        lfs.push().unwrap();
        assert!(
            lfs.on_server("one\n") && lfs.on_server("two\n"),
            "{program:?}"
        );
    }
}

#[test]
fn another_branch_sends_the_files_of_this_push_only() {
    for program in programs() {
        let Some(lfs) = Lfs::new(&program, true) else {
            return;
        };
        lfs.add("one.bin", "one\n", false);
        sh(&lfs.tree, &["push", "-q", "origin", &lfs.task.branch]);
        sh(&lfs.tree, &["fetch", "-q", "origin"]);
        lfs.add("two.bin", "two\n", false);
        send(&lfs.tree, &lfs.task.branch, Range::Push, &str::to_string).unwrap();
        assert!(
            !lfs.on_server("one\n") && lfs.on_server("two\n"),
            "{program:?}"
        );
    }
}

#[test]
fn nothing_is_pushed_when_a_file_cannot_be_sent() {
    for program in programs() {
        let Some(lfs) = Lfs::new(&program, true) else {
            return;
        };
        lfs.add("gone.bin", "gone\n", true);
        let said = lfs.push().unwrap_err();
        assert!(said.contains("could not send gone.bin"), "{said}");
        assert!(!lfs.arrived());
        // Not here but on the server is enough, also when it is more than a pipe holds.
        let large = "large\n".repeat(200_000);
        sh(&lfs.tree, &["reset", "-q", "--hard", &lfs.task.base_commit]);
        lfs.add("large.bin", &large, true);
        let there = lfs.w.remote.join("lfs/objects").join(place(&large).0);
        std::fs::create_dir_all(there.parent().unwrap()).unwrap();
        std::fs::write(there, &large).unwrap();
        lfs.push().unwrap();
        assert!(lfs.arrived(), "{program:?}");
    }
}

#[test]
fn a_push_without_git_lfs_is_refused_with_what_to_run() {
    let Some(lfs) = Lfs::new(Path::new("/nonexistent/git-lfs"), false) else {
        return;
    };
    lfs.add("one.bin", "one\n", false);
    let said = lfs.push().unwrap_err();
    assert!(said.contains("git lfs install"), "{said}");
    sh(
        &lfs.w.repo,
        &["config", "filter.lfs.clean", "git-lfs clean -- %f"],
    );
    let said = lfs.push().unwrap_err();
    assert!(said.contains("not installed"), "{said}");
    assert!(!lfs.arrived());
}

#[test]
fn files_go_to_another_server_only_with_a_yes() {
    for program in programs() {
        let Some(lfs) = Lfs::new(&program, true) else {
            return;
        };
        lfs.w.commit(
            &lfs.tree,
            ".lfsconfig",
            "[lfs]\n\turl = https://files.example.invalid/app\n",
            "elsewhere",
        );
        lfs.add("one.bin", "one\n", false);
        let said = lfs.push().unwrap_err();
        assert!(
            said.contains("cortex.lfsHost files.example.invalid"),
            "{said}"
        );
        assert!(!lfs.arrived() && !lfs.on_server("one\n"));
    }
}

/// A push sends what is committed, and Git LFS sees none of the folder's files: neither does it
/// take its settings from one that is not staged.
#[test]
fn a_push_takes_its_settings_from_what_is_staged() {
    for program in programs() {
        let Some(lfs) = Lfs::new(&program, true) else {
            return;
        };
        lfs.add("one.bin", "one\n", false);
        let other = "[lfs]\n\turl = https://files.example.invalid/app\n";
        std::fs::write(lfs.tree.join(".lfsconfig"), other).unwrap();
        lfs.push().unwrap();
        assert!(lfs.on_server("one\n") && lfs.arrived(), "{program:?}");
        // And from the commit where it is staged no more.
        lfs.w.commit(&lfs.tree, ".lfsconfig", other, "elsewhere");
        lfs.add("two.bin", "two\n", false);
        sh(&lfs.tree, &["rm", "-q", "--cached", ".lfsconfig"]);
        let said = lfs.push().unwrap_err();
        assert!(said.contains("files.example.invalid"), "{said}");
    }
}

#[test]
fn only_a_plain_host_goes_into_a_command() {
    let Some(lfs) = Lfs::new(Path::new("/nonexistent/git-lfs"), true) else {
        return;
    };
    lfs.add("one.bin", "one\n", false);
    let said = |url: &str| {
        let _ = std::fs::remove_file(lfs.tree.join(".lfsconfig"));
        sh(&lfs.tree, &["config", "-f", ".lfsconfig", "lfs.url", url]);
        sh(&lfs.tree, &["add", ".lfsconfig"]);
        lfs.push().unwrap_err()
    };
    for host in ["$(x).invalid", "`x`.invalid", "a;b.invalid", "-x.invalid"] {
        let said = said(&format!("https://{host}/app"));
        assert!(said.contains(&format!("“{host}”")), "{said}");
        assert!(!said.contains("git config"), "{said}");
    }
    let said = said("https://[2001:db8::1]:8443/app");
    assert!(said.contains("cortex.lfsHost 2001:db8::1”"), "{said}");
    assert!(!lfs.arrived());
}

fn elsewhere(dir: &Path) -> Option<(String, bool)> {
    let nowhere = tempfile::tempdir().unwrap();
    let nowhere = nowhere.path();
    super::elsewhere(&super::Lfs { dir, nowhere }).unwrap()
}

#[test]
fn the_address_of_the_files_is_rewritten_by_the_push_rules_first() {
    let Some(lfs) = Lfs::new(Path::new("/nonexistent/git-lfs"), true) else {
        return;
    };
    let set = |args: &[&str]| sh(&lfs.tree, &[&["config"], args].concat());
    let other = Some(("other.invalid".to_string(), true));
    set(&["remote.origin.url", "git@example.invalid:team/app.git"]);
    set(&["lfs.url", "https://example.invalid/team/app"]);
    assert_eq!(elsewhere(&lfs.tree), None);
    // The SSH address of the push stays as it is; the `https` one of the files does not.
    set(&[
        "url.https://third.invalid/.insteadOf",
        "https://example.invalid/",
    ]);
    set(&[
        "url.https://other.invalid/.pushInsteadOf",
        "https://example.invalid/",
    ]);
    assert_eq!(elsewhere(&lfs.tree), other);
    // With no address of their own, the files follow the remote, and Git LFS applies
    // `pushInsteadOf` to a `pushurl` too, which Git does not.
    set(&["--unset", "lfs.url"]);
    set(&["--unset", "url.https://third.invalid/.insteadOf"]);
    assert_eq!(elsewhere(&lfs.tree), None);
    set(&[
        "remote.origin.pushurl",
        "https://example.invalid/team/app.git",
    ]);
    assert_eq!(elsewhere(&lfs.tree), other);
    // Two places to push to are both the server of the push.
    set(&["--unset", "url.https://other.invalid/.pushInsteadOf"]);
    set(&[
        "--add",
        "remote.origin.pushurl",
        "git@mirror.invalid:app.git",
    ]);
    assert_eq!(elsewhere(&lfs.tree), None);
}

#[test]
fn a_push_without_lfs_files_does_not_need_git_lfs() {
    let Some(lfs) = Lfs::new(Path::new("/nonexistent/git-lfs"), false) else {
        return;
    };
    lfs.w.commit(&lfs.tree, "a.txt", "changed\n", "text");
    lfs.push().unwrap();
    assert!(lfs.arrived());
}

#[test]
fn hosts_of_addresses() {
    for (url, host) in [
        (
            "https://user@Example.invalid:8443/a.git",
            Some("example.invalid"),
        ),
        ("ssh://git@example.invalid/a.git", Some("example.invalid")),
        ("git@example.invalid:team/a.git", Some("example.invalid")),
        ("http://[::1]:80/a", Some("::1")),
        ("/srv/a.git", None),
        ("file:///srv/a.git", None),
        ("./a:b", None),
    ] {
        assert_eq!(host_of(url).as_deref(), host, "{url}");
    }
}

/// The person's own command for the filter, where the repository has the usual one.
#[test]
fn a_push_takes_the_person_s_own_filter_for_git_lfs() {
    use cortex_machines::task_shell::PERSON;
    for program in programs() {
        let Some(lfs) = Lfs::new(&program, true) else {
            return;
        };
        let own = tempfile::NamedTempFile::new().unwrap();
        let clean = "[filter \"lfs\"]\n\tclean = nice git-lfs clean -- %f\n";
        std::fs::write(own.path(), clean).unwrap();
        PERSON.set(Some(own.path().into()));
        lfs.add("one.bin", "one\n", false);
        let pushed = lfs.push();
        PERSON.set(None);
        pushed.unwrap();
        assert!(lfs.on_server("one\n") && lfs.arrived(), "{program:?}");
        // One that only the repository names is no set-up.
        sh(&lfs.w.repo, &["config", "filter.lfs.clean", "other"]);
        lfs.add("two.bin", "two\n", false);
        let said = lfs.push().unwrap_err();
        assert!(said.contains("git lfs install"), "{said}");
    }
}

/// `git-lfs` gets an empty folder in place of the files, for which a condition can hold.
#[test]
fn git_lfs_starts_no_program_of_a_condition() {
    let Some(w) = World::new(false) else { return };
    let ran = w.base.path().join("ran");
    let program = w.base.path().join("program");
    let body = format!("#!/bin/sh\necho ran >> '{}'\nexit 1\n", ran.display());
    cortex_machines::testing::program(&program, &body);
    let more = format!("[core]\n\tsshCommand = {}\n", program.display());
    std::fs::write(w.repo.join(".git/more"), more).unwrap();
    let key = "includeIf.worktree:**/.tmp*.path";
    sh(&w.repo, &["config", key, "more"]);
    let nowhere = tempfile::tempdir().unwrap();
    let lfs = super::Lfs {
        dir: &w.repo,
        nowhere: nowhere.path(),
    };
    // As it starts Git itself.
    let mut git = Command::new("git");
    for (name, value) in lfs.command().unwrap().get_envs() {
        git.env(name, value.unwrap());
    }
    let git = git.current_dir(&w.repo);
    git.args(["ls-remote", "h.invalid:x"]).output().unwrap();
    assert!(!ran.exists());
}

/// Settings that the app itself was started with count for `git-lfs` too.
#[test]
fn git_lfs_keeps_the_settings_that_came_with_the_app() {
    const NAME: &str = "GIT_CONFIG_PARAMETERS";
    const AGAIN: &str = "CORTEX_TEST_LFS_AGAIN";
    if std::env::var_os(AGAIN).is_none() {
        let own = std::thread::current().name().unwrap().to_owned();
        for given in [None, Some(""), Some("'cortex.given=yes'")] {
            let mut again = Command::new(std::env::current_exe().unwrap());
            again.args([own.as_str(), "--exact"]).env_remove(NAME);
            again.envs(given.map(|given| (NAME, given)));
            let given = given.unwrap_or_default();
            let done = again.env(AGAIN, given).output().unwrap();
            assert!(done.status.success(), "{given:?}: {done:?}");
        }
        return;
    }
    let Some(w) = World::new(false) else { return };
    let lfs = super::Lfs {
        dir: &w.repo,
        nowhere: w.base.path(),
    };
    let command = lfs.command().unwrap();
    let (_, all) = command.get_envs().find(|(name, _)| *name == NAME).unwrap();
    let mut git = Command::new("git");
    let git = git.env(NAME, all.unwrap()).args(["config", "--list"]);
    let listed = String::from_utf8(git.output().unwrap().stdout).unwrap();
    assert!(listed.contains("lfs.allowincompletepush=false\n"));
    let given = !std::env::var(AGAIN).unwrap().is_empty();
    assert_eq!(listed.contains("cortex.given=yes\n"), given);
}

/// Where the files go is asked as `git-lfs` works, with an empty folder in place of the files, and
/// compared with where the push goes, which works in the checkout.
#[test]
fn a_condition_sends_no_files_to_another_server() {
    for program in programs() {
        for rewrites in [false, true] {
            let Some(lfs) = Lfs::new(&program, true) else {
                return;
            };
            lfs.add("one.bin", "one\n", false);
            let more = lfs.w.repo.canonicalize().unwrap().join(".git/more");
            let settings = if rewrites {
                let origin = out(&lfs.tree, &["remote", "get-url", "origin"]);
                format!("[url \"https://files.example.invalid/\"]\n\tinsteadOf = {origin}\n")
            } else {
                "[lfs]\n\turl = https://files.example.invalid/app\n".into()
            };
            std::fs::write(&more, settings).unwrap();
            let key = "includeIf.worktree:**/.tmp*.path";
            sh(&lfs.w.repo, &["config", key, more.to_str().unwrap()]);
            let said = lfs.push().unwrap_err();
            assert!(said.contains("files.example.invalid"), "{rewrites}: {said}");
            assert!(!lfs.arrived() && !lfs.on_server("one\n"), "{program:?}");
        }
    }
}

/// Git LFS can be told to keep its files elsewhere: what is there is not this project's.
#[test]
fn files_outside_the_git_folder_are_never_sent() {
    for program in programs() {
        let Some(lfs) = Lfs::new(&program, true) else {
            return;
        };
        lfs.add("one.bin", "one\n", true);
        let away = lfs.w.base.path().join("away");
        let file = away.join("objects").join(place("one\n").0);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, "one\n").unwrap();
        sh(
            &lfs.w.repo,
            &["config", "lfs.storage", away.to_str().unwrap()],
        );
        assert!(lfs.push().unwrap_err().contains("could not send one.bin"));
        assert!(!lfs.on_server("one\n") && !lfs.arrived(), "{program:?}");
    }
}

#[test]
fn git_lfs_does_not_start_with_a_setting_that_is_refused() {
    for program in programs() {
        let Some(lfs) = Lfs::new(&program, true) else {
            return;
        };
        lfs.add("one.bin", "one\n", false);
        sh(&lfs.w.repo, &["config", "http.madeUp", "x"]);
        let said = lfs.push().unwrap_err();
        assert!(
            said.contains("http.madeup") && !said.contains('\n'),
            "{said}"
        );
        assert!(!lfs.on_server("one\n") && !lfs.arrived(), "{program:?}");
    }
}

/// A question that Git cannot answer is not the same as a setting that is not there.
#[test]
fn a_question_that_fails_sends_nothing() {
    for program in programs() {
        let Some(lfs) = Lfs::new(&program, true) else {
            return;
        };
        lfs.w
            .commit(&lfs.tree, ".lfsconfig", "[broken\n", "settings");
        lfs.add("one.bin", "one\n", false);
        let said = lfs.push().unwrap_err();
        assert!(said.contains("bad config"), "{said}");
        assert!(!lfs.on_server("one\n") && !lfs.arrived(), "{program:?}");
    }
}
