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
        let all = ["remote", "get-url", "--push", "--all", "origin"];
        let to = out(&self.tree, &all);
        let to = to.lines().map(super::super::tasks::without_credentials);
        // And to where the files go, so that what comes after the question is seen.
        let files = super::apart(&self.tree, &self.task.branch, &str::to_string)
            .ok()
            .flatten();
        let to = to.chain(files.map(|at| format!("\t{at}")));
        push(&self.w.config, &self.task.id, to.collect())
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
    let said_of = |url: &str| {
        let _ = std::fs::remove_file(lfs.tree.join(".lfsconfig"));
        sh(&lfs.tree, &["config", "-f", ".lfsconfig", "lfs.url", url]);
        sh(&lfs.tree, &["add", ".lfsconfig"]);
        lfs.push().unwrap_err()
    };
    for host in ["$(x).invalid", "`x`.invalid", "a;b.invalid", "-x.invalid"] {
        let said = said_of(&format!("https://{host}/app"));
        assert!(said.contains(&format!("“{host}”")), "{said}");
        assert!(!said.contains("git config"), "{said}");
    }
    let said = said_of("https://[2001:db8::1]:8443/app");
    assert!(
        said.contains("cortex.lfsHost [2001:db8::1]:8443”"),
        "{said}"
    );
    let said = said_of("https://[2001:db8::1]/app");
    assert!(said.contains("cortex.lfsHost 2001:db8::1”"), "{said}");
    assert!(!lfs.arrived());
}

fn elsewhere(dir: &Path) -> Option<(String, bool)> {
    let nowhere = tempfile::tempdir().unwrap();
    let nowhere = nowhere.path();
    super::destination(&super::Lfs { dir, nowhere }, &str::to_string)
        .unwrap()
        .1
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

fn server(url: &str) -> Option<Server> {
    super::server(url, "https")
}

#[test]
fn servers_of_addresses() {
    for (url, by, host, port) in [
        (
            "https://user@Example.invalid:8443/a",
            "https",
            "example.invalid",
            Some(8443),
        ),
        ("HTTPS://example.invalid", "https", "example.invalid", None),
        (
            "https://u:p%40x@example.invalid/a",
            "https",
            "example.invalid",
            None,
        ),
        (
            "https://one.invalid?@two.invalid/a",
            "https",
            "one.invalid",
            None,
        ),
        (
            "ssh://git@example.invalid:2222/a",
            "ssh",
            "example.invalid",
            Some(2222),
        ),
        (
            "git+ssh://example.invalid/a",
            "ssh",
            "example.invalid",
            None,
        ),
        (
            "git@example.invalid:22/a.git",
            "ssh",
            "example.invalid",
            None,
        ),
        (
            "git://example.invalid/a.git",
            "https",
            "example.invalid",
            None,
        ),
        ("http://[::1]/a", "http", "[::1]", None),
        ("http://[::1]:81/a", "http", "[::1]", Some(81)),
    ] {
        let (by, host) = (by.to_string(), host.to_string());
        assert_eq!(server(url), Some((by, host, port)), "{url}");
    }
    // Folders, and what Git LFS reads otherwise than Git or not at all.
    for url in [
        "/srv/a:b",
        "file:///srv/a.git",
        "../a.git",
        "ftp://example.invalid/a",
        "x::https://example.invalid/a",
        "https://%68.invalid/a",
        "https://a\\@example.invalid/a",
        "https://example.invalid:x/a",
        "https:///example.invalid/a",
        "https://example\u{ff0e}invalid/a",
        "./a:b",
    ] {
        assert_eq!(server(url), None, "{url}");
    }
}

/// The same host is not enough: files go by another port or without protection only with a yes.
#[test]
fn files_go_to_the_server_of_the_push_and_no_less_protected() {
    for (push, files, same) in [
        ("https://h.invalid/a", "https://h.invalid:443/other", true),
        ("https://h.invalid/a", "http://h.invalid/a", false),
        ("https://h.invalid/a", "https://h.invalid:8443/a", false),
        ("https://h.invalid:8443/a", "https://h.invalid:8443/a", true),
        ("https://h.invalid:8443/a", "https://h.invalid/a", false),
        ("https://h.invalid/a", "http://h.invalid:443/a", false),
        ("https://h.invalid/a", "ssh://h.invalid/a", false),
        ("git@h.invalid:a", "https://h.invalid/a", true),
        ("ssh://h.invalid:2222/a", "https://h.invalid/a", true),
        ("ssh://h.invalid:2222/a", "ssh://git@h.invalid:2222/a", true),
        ("ssh://h.invalid:2222/a", "ssh://h.invalid/a", false),
        ("git@h.invalid:a", "https://h.invalid:8443/a", false),
        ("git@h.invalid:a", "http://h.invalid/a", false),
        ("http://h.invalid/a", "http://h.invalid/a", true),
        ("http://h.invalid/a", "http://h.invalid:81/a", false),
        ("http://h.invalid:81/a", "https://h.invalid:81/a", true),
        ("http://h.invalid/a", "https://h.invalid/a", false),
        ("git://h.invalid/a", "https://h.invalid/a", true),
        ("https://h.invalid/a", "https://other.invalid/a", false),
    ] {
        let there = is_that_of(&server(files).unwrap(), &server(push).unwrap());
        assert_eq!(there, same, "{push} and {files}");
    }
}

/// A yes is for the usual ports of a protected way; the rest the person has to write.
#[test]
fn a_yes_for_a_host_covers_no_other_port_and_no_plain_http() {
    use cortex_machines::task_shell::PERSON;
    let Some(lfs) = Lfs::new(Path::new("/nonexistent/git-lfs"), true) else {
        return;
    };
    let set = |key, value| sh(&lfs.tree, &["config", key, value]);
    set("remote.origin.url", "https://example.invalid/a");
    let own = tempfile::NamedTempFile::new().unwrap();
    for (files, name) in [
        ("https://f.invalid/a", "f.invalid"),
        ("ssh://f.invalid/a", "f.invalid"),
        ("https://f.invalid:8443/a", "f.invalid:8443"),
        ("http://f.invalid/a", "http://f.invalid"),
        ("http://f.invalid:81/a", "http://f.invalid:81"),
    ] {
        set("lfs.url", files);
        for yes in [
            "f.invalid",
            "f.invalid:8443",
            "http://f.invalid",
            "http://f.invalid:81",
        ] {
            let text = format!("[cortex]\n\tlfsHost = {yes}\n");
            std::fs::write(own.path(), text).unwrap();
            PERSON.set(Some(own.path().into()));
            let refused = (yes != name).then(|| (name.to_string(), true));
            assert_eq!(elsewhere(&lfs.tree), refused, "{files} with {yes}");
        }
    }
    PERSON.set(None);
}

/// The project's file can say where a `git://` address goes by, staged or committed.
#[test]
fn a_file_of_the_project_does_not_take_the_protection_away() {
    let Some(lfs) = Lfs::new(Path::new("/nonexistent/git-lfs"), true) else {
        return;
    };
    let push = "https://example.invalid/a";
    sh(&lfs.tree, &["config", "remote.origin.pushurl", push]);
    let text = "[lfs]\n\tgitprotocol = http\n\turl = git://example.invalid/a\n";
    std::fs::write(lfs.tree.join(".lfsconfig"), text).unwrap();
    sh(&lfs.tree, &["add", ".lfsconfig"]);
    assert_eq!(elsewhere(&lfs.tree), None);
    let nowhere = tempfile::tempdir().unwrap();
    let real = |lfs: &Lfs| {
        let at = super::Lfs {
            dir: &lfs.tree,
            nowhere: nowhere.path(),
        };
        let out = at.command().unwrap().arg("env").output().ok()?;
        String::from_utf8(out.stdout).ok()
    };
    PROGRAM.set(Some("git-lfs".into()));
    let https = "Endpoint=https://example.invalid/a ";
    let says = |lfs| real(lfs).is_none_or(|said| said.contains(https));
    assert!(says(&lfs));
    sh(&lfs.tree, &["commit", "-qm", "settings"]);
    sh(&lfs.tree, &["rm", "-q", "--cached", ".lfsconfig"]);
    assert!(says(&lfs));
    // One that Git LFS ignores there hides none of the others.
    let text = "[remote \"origin\"]\n\tlfspushurl = https://example.invalid/a\n\tlfsurl = https://f.invalid/a\n";
    std::fs::write(lfs.tree.join(".lfsconfig"), text).unwrap();
    sh(&lfs.tree, &["add", ".lfsconfig"]);
    assert_eq!(elsewhere(&lfs.tree), Some(("f.invalid".into(), true)));
}

/// A folder of this computer is the push's only when it is the same one, and one that Git LFS
/// would take for a server is none.
#[test]
fn a_folder_is_the_server_of_the_push_only_when_it_is_the_same() {
    let Some(lfs) = Lfs::new(Path::new("/nonexistent/git-lfs"), true) else {
        return;
    };
    // A folder with that name does not make one of it.
    std::fs::create_dir(lfs.tree.join("ext::sh -c x")).unwrap();
    for (push, files, same) in [
        ("/srv/a", "/srv/a", true),
        ("/srv/a", "/srv/b", false),
        ("file:///srv/a", "file:///srv/a", true),
        // With no such folder, Git LFS takes this for a server.
        ("h.invalid/x:a", "h.invalid/x:a", false),
        ("ext::sh -c x", "ext::sh -c x", false),
        ("ext::sh -c /x", "ext::sh -c /x", false),
        ("https://%68.invalid/a", "https://%68.invalid/a", false),
    ] {
        sh(&lfs.tree, &["config", "remote.origin.url", push]);
        sh(&lfs.tree, &["config", "lfs.url", files]);
        assert_eq!(elsewhere(&lfs.tree).is_none(), same, "{push} and {files}");
    }
}

/// What the app takes for the server, against what `git-lfs` itself says.
#[test]
fn servers_are_those_that_git_lfs_names() {
    let Some(program) = programs().into_iter().nth(1) else {
        return;
    };
    let Some(lfs) = Lfs::new(&program, true) else {
        return;
    };
    let set = |key: &str, value: &str| sh(&lfs.tree, &["config", key, value]);
    let nowhere = tempfile::tempdir().unwrap();
    let at = super::Lfs {
        dir: &lfs.tree,
        nowhere: nowhere.path(),
    };
    set(
        "url.https://to.invalid:8443/.insteadOf",
        "https://from.invalid/",
    );
    set("url.ssh://to.invalid/.insteadOf", "short:");
    for key in ["remote.origin.url", "remote.origin.lfsurl", "lfs.url"] {
        for url in [
            "https://h.invalid/a.git",
            "https://u:p@H.invalid:8443/a",
            "http://h.invalid:81/a",
            "https://one.invalid?@two.invalid/a",
            "ssh://git@h.invalid:2222/a.git",
            "git+ssh://h.invalid/a",
            "git@h.invalid:22/a.git",
            "git://h.invalid/a",
            "git://h.invalid:99/a",
            "https://from.invalid/a",
            "short:a",
        ] {
            set(key, url);
            let ours = rewritten(&at, url.into(), &str::to_string).unwrap().0;
            let mut ours = server(&ours).unwrap();
            let said = at.command().unwrap().arg("env").output().unwrap();
            let said = String::from_utf8(said.stdout).unwrap();
            let field = |name: &str| {
                let mut lines = said.lines().map(str::trim);
                let value = lines.find_map(|line| line.strip_prefix(name))?;
                value.split(' ').next()
            };
            let theirs = field("SSH=").or_else(|| field("Endpoint=")).unwrap();
            let theirs = server(theirs).unwrap();
            if ours.0 == "ssh" {
                // It does not say the port.
                ours.2 = None;
            }
            assert_eq!(ours, theirs, "{key} {url}: {said}");
            if url.contains('?') {
                continue;
            }
            let named = key.contains("lfs");
            let asked = endpoint(
                &rewritten(&at, url.into(), &str::to_string).unwrap().0,
                "https",
                named,
            );
            let theirs = field("Endpoint=").unwrap().replace("u:p@H", "h");
            assert_eq!(asked, theirs, "{key} {url}: {said}");
        }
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

/// Both ways to push read the addresses before the files are sent, and once more after that, as
/// it can take long.
#[test]
fn files_and_branch_go_only_where_the_person_agreed() {
    for (by_task, changes) in [(true, false), (true, true), (false, false), (false, true)] {
        let Some(lfs) = Lfs::new(&programs()[0], true) else {
            return;
        };
        let other = lfs.w.base.path().join("other.git");
        let at = other.to_str().unwrap();
        sh(&lfs.w.repo, &["init", "-q", "--bare", at]);
        lfs.add("one.bin", "one\n", false);
        let mut to = lfs.w.to();
        let mut asked = at.to_string();
        if changes {
            let real = programs()[0].display().to_string();
            let config = lfs.w.repo.join(".git/config").display().to_string();
            let set = format!("git config -f '{config}' remote.origin.pushurl '{at}'");
            let program = lfs
                .w
                .script("changes", &format!("{set}\nexec '{real}' \"$@\""));
            PROGRAM.set(Some(program));
        } else {
            asked = to.remove(0);
            to.push(at.into());
        }
        let said = if by_task {
            push(&lfs.w.config, &lfs.task.id, to).map(drop)
        } else {
            let tree = lfs.tree.to_str().unwrap();
            super::super::open_pull_request(tree, "One", Some(to), &str::to_string).map(drop)
        };
        let said = String::from(said.unwrap_err());
        assert_eq!(said, format!("[push-to]\n{asked}"), "{by_task} {changes}");
        assert_eq!(out(&other, &["--git-dir=.", "for-each-ref"]), "");
        assert!(!lfs.arrived());
        assert!(changes || !lfs.on_server("one\n"), "{by_task}");
    }
}

/// Another path of the same server is another place, which the question before a push names.
#[test]
fn files_that_go_elsewhere_have_a_line_of_their_own() {
    let Some(lfs) = Lfs::new(Path::new("/nonexistent/git-lfs"), true) else {
        return;
    };
    let set = |key, value| sh(&lfs.tree, &["config", key, value]);
    let line = || super::apart(&lfs.tree, &lfs.task.branch, &str::to_string).unwrap();
    set("remote.origin.url", "https://me:secret@h.invalid/team/app");
    set("lfs.url", "https://me:secret@h.invalid/other/app");
    // Only when there are such files to send.
    assert_eq!(line(), None);
    lfs.add("one.bin", "one\n", false);
    let other = Some("https://h.invalid/other/app".to_string());
    assert_eq!(line(), other);
    assert_eq!(
        super::apart(&lfs.tree, "HEAD", &str::to_string).unwrap(),
        other
    );
    // Also one that the person chose, as it is not where the branch goes.
    for (push, files, apart) in [
        (
            "https://h.invalid/a.git",
            "https://h.invalid/a.git/info/lfs",
            None,
        ),
        (
            "https://h.invalid/a",
            "https://H.invalid/a.git/info/lfs/",
            None,
        ),
        (
            "git@h.invalid:a.git",
            "https://h.invalid/a.git/info/lfs",
            None,
        ),
        (
            "ssh://h.invalid:2222/a",
            "https://h.invalid/a.git/info/lfs",
            None,
        ),
        (
            "git://h.invalid/a",
            "https://h.invalid/a.git/info/lfs",
            None,
        ),
        (
            "https://h.invalid/a",
            "https://h.invalid/a",
            Some("https://h.invalid/a"),
        ),
        (
            "https://h.invalid/a",
            "git@h.invalid:b",
            Some("h.invalid:b"),
        ),
        // By SSH, the address that it connects to: the port, and no user name or password.
        (
            "ssh://git@h.invalid:2222/a.git",
            "ssh://me:secret@h.invalid:2222/b.git",
            Some("ssh://h.invalid:2222/b.git"),
        ),
        (
            "ssh://h.invalid:2222/a.git",
            "ssh://h.invalid:2223/a.git",
            Some("ssh://h.invalid:2223/a.git"),
        ),
        (
            "git@h.invalid:a.git",
            "git+ssh://git@h.invalid:22/b.git",
            Some("ssh://h.invalid/b.git"),
        ),
        (
            "ssh://h.invalid:2222/a.git",
            "ssh://git@h.invalid:2222/a.git",
            None,
        ),
        ("/srv/a", "/srv/b", Some("/srv/b")),
        ("/srv/a", "/srv/a", None),
    ] {
        set("remote.origin.url", push);
        set("lfs.url", files);
        assert_eq!(line().as_deref(), apart, "{push} and {files}");
    }
    // With none of their own, they go where the last push address says.
    sh(&lfs.tree, &["config", "--unset", "lfs.url"]);
    for push in [
        "/srv/a",
        "git@h.invalid:a.git",
        "ssh://git@h.invalid:2222/a",
    ] {
        set("remote.origin.url", push);
        assert_eq!(line(), None, "{push}");
    }
}

#[test]
fn the_question_names_the_address_of_the_files_after_a_tab() {
    let Some(lfs) = Lfs::new(&programs()[0], true) else {
        return;
    };
    let ask = |to| {
        let asked = crate::chat::code::push_agreed(&lfs.w.config, &lfs.task.id, to, false);
        asked.map_err(String::from)
    };
    let remote = lfs.w.remote.to_str().unwrap();
    lfs.add("one.bin", "one\n", false);
    assert_eq!(ask(None).unwrap_err(), format!("[push-to]\n{remote}"));
    sh(&lfs.tree, &["config", "lfs.url", "/srv/files"]);
    // What was agreed to before is not enough now, and nothing is sent.
    let both = format!("[push-to]\n{remote}\n\t/srv/files");
    assert_eq!(ask(Some(lfs.w.to())).unwrap_err(), both);
    let pushed = push(&lfs.w.config, &lfs.task.id, lfs.w.to());
    assert_eq!(String::from(pushed.unwrap_err()), both);
    assert!(!lfs.on_server("one\n") && !lfs.arrived());
    let to = vec![remote.to_string(), "\t/srv/files".into()];
    assert_eq!(ask(Some(to.clone())).unwrap(), to);
    // A clean-up sends no files.
    let asked = crate::chat::code::push_agreed(&lfs.w.config, &lfs.task.id, None, true);
    assert_eq!(
        String::from(asked.unwrap_err()),
        format!("[push-to]\n{remote}")
    );
}

/// A chat's own branch sends again what an earlier push left behind, so the question names where.
#[test]
fn the_question_covers_files_that_an_earlier_push_left() {
    let Some(lfs) = Lfs::new(Path::new("/nonexistent/git-lfs"), true) else {
        return;
    };
    lfs.add("one.bin", "one\n", false);
    sh(&lfs.tree, &["config", "lfs.url", "/srv/files"]);
    for (branch, again) in [("ai/one", true), ("cortex/one", true), ("own", false)] {
        sh(&lfs.tree, &["switch", "-q", "-c", branch]);
        sh(&lfs.tree, &["push", "-q", "origin", branch]);
        let apart = super::apart(&lfs.tree, "HEAD", &str::to_string).unwrap();
        assert_eq!(apart.is_some(), again, "{branch}");
        sh(&lfs.tree, &["push", "-q", "origin", "--delete", branch]);
    }
}

/// A `:` after a `/` is part of a folder's name, as Git takes it.
#[test]
fn files_go_to_a_folder_with_a_colon_in_its_name() {
    for program in programs() {
        for name in ["absolute", "./a:b", "dir/a:b"] {
            let Some(lfs) = Lfs::new(&program, true) else {
                return;
            };
            let whole = lfs.w.base.path().join("srv/a:b").display().to_string();
            let at = if name == "absolute" { &whole } else { name };
            sh(&lfs.tree, &["init", "-q", "--bare", at]);
            sh(&lfs.tree, &["config", "remote.origin.url", at]);
            lfs.add("one.bin", "one\n", false);
            send(&lfs.tree, &lfs.task.branch, Range::Push, &str::to_string).unwrap();
            let there = lfs.tree.join(at).join("lfs/objects").join(place("one\n").0);
            assert!(there.is_file(), "{program:?} {at}");
            assert_eq!(
                super::apart(&lfs.tree, "HEAD", &str::to_string).unwrap(),
                None
            );
        }
    }
}

/// The address in the question is the one that `git-lfs` gives to the person's SSH program.
#[test]
fn files_by_ssh_go_to_the_address_in_the_question() {
    let Some(program) = programs().into_iter().nth(1) else {
        return;
    };
    let Some(lfs) = Lfs::new(&program, true) else {
        return;
    };
    let log = lfs.w.base.path().join("log");
    let ssh = lfs.w.script(
        "ssh",
        &format!("echo \"$*\" >> '{}'\nexit 1", log.display()),
    );
    let program = format!("GIT_SSH_COMMAND='{}' exec git-lfs \"$@\"", ssh.display());
    PROGRAM.set(Some(lfs.w.script("git-lfs", &program)));
    lfs.add("one.bin", "one\n", false);
    let set = |key, value| sh(&lfs.tree, &["config", key, value]);
    set("remote.origin.url", "ssh://git@h.invalid:2222/a.git");
    set("lfs.url", "ssh://git@h.invalid:2222/other.git");
    let line = super::apart(&lfs.tree, "HEAD", &str::to_string).unwrap();
    let sent = send(&lfs.tree, &lfs.task.branch, Range::Push, &str::to_string);
    assert_eq!(line.unwrap(), "ssh://h.invalid:2222/other.git");
    sent.unwrap_err();
    let log = std::fs::read_to_string(log).unwrap();
    assert!(log.lines().count() > 0);
    for asked in log.lines() {
        assert!(asked.contains("-p 2222 git@h.invalid git-lfs-"), "{asked}");
        assert!(asked.ends_with(" /other.git upload"), "{asked}");
    }
}

/// What a rule makes of an address, against what `git-lfs` asks a server of this computer for.
#[test]
fn a_rule_with_a_space_leads_where_git_lfs_goes() {
    let Some(program) = programs().into_iter().nth(1) else {
        return;
    };
    for rule in ["insteadOf", "pushInsteadOf"] {
        let Some(lfs) = Lfs::new(&program, true) else {
            return;
        };
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = server.local_addr().unwrap().port();
        let (told, asked) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for mut client in server.incoming().flatten() {
                let mut start = [0; 2048];
                let read = client.read(&mut start).unwrap_or_default();
                let _ = told.send(String::from_utf8_lossy(&start[..read]).into_owned());
                let _ = client.write_all(
                    b"HTTP/1.1 501 No\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                );
            }
        });
        lfs.add("one.bin", "one\n", false);
        let base = format!("url.http://127.0.0.1:{port}/A space.{rule}");
        sh(&lfs.tree, &["config", &base, "short:"]);
        sh(&lfs.tree, &["config", "remote.origin.url", "short:a"]);
        let nowhere = tempfile::tempdir().unwrap();
        let at = super::Lfs {
            dir: &lfs.tree,
            nowhere: nowhere.path(),
        };
        let (url, _) = rewritten(&at, "short:a".into(), &str::to_string).unwrap();
        let ours = endpoint(&url, "https", false);
        send(&lfs.tree, &lfs.task.branch, Range::Push, &str::to_string).unwrap_err();
        let asked = asked
            .recv_timeout(std::time::Duration::from_secs(20))
            .unwrap();
        let path = ours.split_once(&port.to_string()).unwrap().1;
        assert!(path.starts_with("/A%20spacea.git"), "{rule}: {ours}");
        let start = format!("POST {path}/objects/batch ");
        assert!(asked.starts_with(&start), "{rule}: {asked}");
    }
}

/// Git LFS takes any of two rules for the same beginning, not always the same one.
#[test]
fn two_rules_for_the_same_beginning_send_nothing() {
    for rule in ["insteadOf", "pushInsteadOf"] {
        let Some(lfs) = Lfs::new(Path::new("/nonexistent/git-lfs"), true) else {
            return;
        };
        lfs.add("one.bin", "one\n", false);
        let add = |base: &str, prefix: &str| {
            let key = format!("url.{base}.{rule}");
            sh(&lfs.tree, &["config", "--add", &key, prefix]);
        };
        sh(&lfs.tree, &["config", "lfs.url", "short:a"]);
        add("https://one.invalid/", "short:");
        add("https://one.invalid/", "short:");
        // A shorter one does not count, and neither does one said twice.
        add("https://two.invalid/", "short");
        let line = || super::apart(&lfs.tree, "HEAD", &str::to_string);
        assert_eq!(line().unwrap().unwrap(), "https://one.invalid/a");
        add("https://two.invalid/", "short:");
        assert!(String::from(line().unwrap_err()).contains("cannot tell where"));
        let said = send(&lfs.tree, &lfs.task.branch, Range::Push, &str::to_string);
        assert!(String::from(said.unwrap_err()).contains("cannot tell where"));
    }
}

/// A pointer written in a partial clone is never missing there, so what an earlier push of the
/// app left behind is found also among commits of somebody else whose files are not here. An
/// object of one's own that is lost stops the push as before.
#[test]
fn a_partial_clone_finds_the_files_committed_in_it() {
    let program = &programs()[0];
    PROGRAM.set(Some(program.clone()));
    let Some(w) = World::new(true) else { return };
    w.make_partial();
    sh(
        &w.repo,
        &["config", "filter.lfs.clean", "git-lfs clean -- %f"],
    );
    let task = w.task(&w.add(), "Large files");
    let tree = PathBuf::from(&task.worktree);
    let lfs = Lfs { w, task, tree };
    lfs.add("mine.bin", "mine\n", false);
    let theirs = |content: &str| {
        let id = place(content).1;
        format!(
            "version https://git-lfs.github.com/spec/v1\noid sha256:{id}\nsize {}\n",
            content.len()
        )
    };
    let (old, new) = (theirs("old\n"), theirs("new\n"));
    let files = [("mine.bin", "gone\n"), ("b.bin", &old), ("b.bin", &new)];
    lfs.w.pulls(&lfs.tree, &lfs.task.branch, &files);
    sh(&lfs.tree, &["gc", "-q", "--prune=now"]);
    assert_eq!(lfs.w.missing(&lfs.tree), 1, "their older pointer");
    let found = || pointers(&lfs.tree, &lfs.task.branch, Range::Made(None));
    let names = |found: Vec<Pointer>| Vec::from_iter(found.into_iter().map(|p| (p.path, p.oid)));
    let mut ids = names(found().unwrap());
    ids.sort();
    let wanted = [("b.bin", "new\n"), ("mine.bin", "mine\n")];
    assert_eq!(
        ids,
        wanted.map(|(name, text)| (name.to_string(), place(text).1))
    );
    assert_eq!(lfs.w.missing(&lfs.tree), 1, "nothing is fetched");

    lfs.w.commit(&lfs.tree, "lost.txt", "lost\n", "Lost");
    let id = out(&lfs.tree, &["rev-parse", "HEAD:lost.txt"]);
    let object = lfs
        .w
        .repo
        .join(".git/objects")
        .join(&id[..2])
        .join(&id[2..]);
    std::fs::remove_file(object).unwrap();
    assert!(String::from(found().err().unwrap()).contains(&id));
}
