use super::super::linked::PERSON;
use super::super::{host_git_at, leaves_out_filters, limit_programs, worktree_git};
use super::*;
use std::fs;
use std::io::Write as _;
use std::process::{Output, Stdio};

/// Signs nothing, in the form Git takes for a signature.
const SIGN: &str = r#"#!/bin/sh
cat > /dev/null
echo "[GNUPG:] SIG_CREATED D 1 8 00 1 X" >&2
printf -- '-----BEGIN PGP SIGNATURE-----\n\nbWFkZS11cA==\n-----END PGP SIGNATURE-----\n'
"#;

/// A repository, and programs that write their name in `ran` when they start.
struct Folder {
    _tmp: tempfile::TempDir,
    app: PathBuf,
}

impl Folder {
    fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let app = tmp.path().canonicalize().unwrap().join("app");
        fs::create_dir(&app).unwrap();
        let folder = Self { _tmp: tmp, app };
        folder.plain(&["init", "-q", "-b", "work"]);
        folder.set("user.name", "t");
        folder.set("user.email", "t@example.invalid");
        folder
    }

    fn at(&self, name: &str) -> PathBuf {
        self.app.with_file_name(name)
    }

    /// Git as anyone starts it: with every setting of the repository.
    fn plain(&self, args: &[&str]) -> Output {
        plain(&self.app, args)
    }

    fn set(&self, key: &str, value: &str) {
        let out = self.plain(&["config", "--add", key, value]);
        assert!(out.status.success(), "{key}: {out:?}");
    }

    /// A command that notes that `name` ran.
    fn program(&self, name: &str) -> String {
        format!("echo {name} >> {}", self.at("ran").display())
    }

    /// Which programs ran since the last time.
    fn ran(&self) -> BTreeSet<String> {
        let ran = fs::read_to_string(self.at("ran")).unwrap_or_default();
        let _ = fs::remove_file(self.at("ran"));
        // Git adds what the program is to work on.
        let names = ran.lines().filter_map(|line| line.split(' ').next());
        names.map(str::to_owned).collect()
    }

    /// The attributes that count: those of a commit.
    fn attributes(&self, text: &str) {
        self.write(".gitattributes", text);
        self.git(&["add", "--", ".gitattributes"]);
        self.git(&["commit", "-qm", "attributes"]);
    }

    fn write(&self, name: &str, text: &str) {
        fs::write(self.app.join(name), text).unwrap();
    }

    fn script(&self, name: &str, text: &str) -> String {
        let path = self.at(name);
        crate::testing::program(&path, text);
        path.display().to_string()
    }

    /// The person's own settings, until the test ends.
    fn person(&self, settings: &[(&str, &str)]) {
        let file = self.at("person");
        for (key, value) in settings {
            let file = file.display().to_string();
            assert!(self
                .plain(&["config", "--file", &file, "--add", key, value])
                .status
                .success());
        }
        PERSON.set(Some(file));
    }

    /// The app's Git, which must succeed; what it printed.
    fn git(&self, args: &[&str]) -> String {
        let out = worktree_git(&self.app, args).output().unwrap();
        assert!(out.status.success(), "{args:?}: {out:?}");
        String::from_utf8_lossy(&out.stdout).trim_end().to_owned()
    }
}

fn plain(dir: &Path, args: &[&str]) -> Output {
    let person = PERSON
        .with_borrow(Clone::clone)
        .unwrap_or("/dev/null".into());
    let mut git = Command::new("git");
    for (key, _) in std::env::vars_os() {
        if key.to_string_lossy().starts_with("GIT_") {
            git.env_remove(key);
        }
    }
    git.env("GIT_CONFIG_GLOBAL", person)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_TERMINAL_PROMPT", "0")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .unwrap()
}

/// What the app asks Git for, apart from pushes, for each place that a setting could name a
/// program for.
const ASKED: &[&[&str]] = &[
    &["rev-parse", "--show-toplevel"],
    &["symbolic-ref", "--short", "-q", "HEAD"],
    &["config", "--get", "user.name"],
    &["remote", "get-url", "origin"],
    &["status", "--porcelain=v1"],
    &["status", "--porcelain", "-z", "-uall"],
    &["log", "--oneline", "-5", "--no-decorate"],
    &["log", "--reverse", "--format=%h%x09%s", "other..HEAD"],
    &["log", "-1", "--oneline", "--no-decorate"],
    &[
        "log",
        "--no-color",
        "--no-ext-diff",
        "--no-textconv",
        "--no-renames",
        "--ignore-submodules=none",
        "--binary",
        "--format=commit %H",
        "-p",
        "other..HEAD",
        "--",
    ],
    &["diff", "--no-color", "--no-ext-diff", "HEAD"],
    &[
        "diff",
        "--name-status",
        "--no-renames",
        "-z",
        "other",
        "HEAD",
    ],
    &["diff", "--cached", "--stat", "HEAD"],
    &["ls-files", "-z", "--others", "--exclude-standard"],
    &["ls-files", "--cached", "--others", "--exclude-standard"],
    &["check-ignore", "--no-index", "a.txt"],
    &["for-each-ref", "--format=%(refname) %(objectname)"],
    &["cat-file", "-e", "HEAD:a.txt"],
    &["cat-file", "blob", "HEAD:a.txt"],
    &["show", "HEAD:a.txt"],
    &["rev-list", "--count", "HEAD", "--not", "other", "--remotes"],
    &["merge-base", "HEAD", "other"],
    &["merge-tree", "--write-tree", "--name-only", "HEAD", "other"],
    &["add", "-u"],
    &["add", "-A", "--"],
    &["write-tree"],
    &["commit", "-q", "--allow-empty", "-m", "message"],
    &["read-tree", "HEAD"],
    &["checkout-index", "-f", "a.txt"],
    &["update-ref", "refs/cortex/x", "HEAD"],
    &["update-ref", "-d", "refs/cortex/x"],
    &["reset", "-q"],
    &["branch", "new"],
    &["merge", "--ff-only", "-q", "new"],
    &["worktree", "add", "-q", "-b", "tree", "../tree"],
    &["worktree", "list", "--porcelain"],
    &["worktree", "remove", "--force", "../tree"],
    &["worktree", "prune"],
    &["branch", "-D", "tree"],
    &["switch", "-q", "-c", "next"],
    &[
        "fetch",
        "--quiet",
        "--no-tags",
        "--no-recurse-submodules",
        "--refmap=",
        "origin",
        "+refs/heads/work:refs/remotes/origin/work",
    ],
    &["fetch", "--quiet", "here", "work"],
];

/// For a commit where nobody is set up.
const WHO: &[&str] = &["-c", "user.name=t", "-c", "user.email=t@example.invalid"];

/// Gives `f` the submodule `sub`.
fn submodule(f: &Folder) {
    f.plain(&["init", "-q", "../sub"]);
    fs::write(f.at("sub").join("a.txt"), "sub\n").unwrap();
    plain(&f.at("sub"), &["add", "."]);
    plain(&f.at("sub"), &[WHO, &["commit", "-qm", "sub"]].concat());
    f.plain(&[
        "-c",
        "protocol.file.allow=always",
        "submodule",
        "add",
        "-q",
        "../sub",
        "sub",
    ]);
}

/// A repository whose settings, and those of its submodule, name a program wherever they can.
fn naming_programs() -> Folder {
    let f = Folder::new();
    submodule(&f);
    f.write("a.txt", "one\n");
    f.write("p.dat", "one\n");
    f.write(
        ".gitattributes",
        "*.txt filter=own diff=own merge=own\n*.dat filter=proc diff=conv\n",
    );
    f.plain(&["add", "."]);
    f.plain(&["commit", "-qm", "first"]);
    f.plain(&["branch", "other"]);
    let sign = f.script("sign", SIGN);
    let sub = f.app.join("sub");
    f.write("a.txt", "two\n");
    plain(
        &sub,
        &[WHO, &["commit", "-q", "--allow-empty", "-m", "more"]].concat(),
    );
    f.plain(&["add", "."]);
    f.plain(&[
        "-c",
        &format!("gpg.program={sign}"),
        "commit",
        "-q",
        "-S",
        "-m",
        "second",
    ]);
    f.plain(&["switch", "-q", "other"]);
    f.write("a.txt", "three\n");
    f.plain(&["commit", "-qam", "third"]);
    f.plain(&["switch", "-q", "work"]);
    let set = |name: &str, key: &str, more: &str| f.set(key, &(f.program(name) + more));
    set("clean", "filter.own.clean", "; cat");
    set("smudge", "filter.own.smudge", "; cat");
    set("process", "filter.proc.process", "; false");
    set("diff", "diff.external", "");
    set("diff-command", "diff.own.command", "");
    set("textconv", "diff.conv.textconv", "; cat");
    set("merge", "merge.own.driver", "; false");
    set("pager", "core.pager", "; cat");
    set("log-pager", "pager.log", "; cat");
    set("editor", "core.editor", "; false");
    set("askpass", "core.askPass", "; false");
    set("ssh", "core.sshCommand", "; false");
    set("fsmonitor", "core.fsmonitor", "; false");
    set("alternate-refs", "core.alternateRefsCommand", "");
    set("credential", "credential.helper", "; false");
    set("recent", "gc.recentObjectsHook", "");
    set("upload", "remote.here.uploadpack", "; false");
    for event in [
        "pre-commit",
        "post-commit",
        "reference-transaction",
        "post-index-change",
    ] {
        f.set("hook.own.event", event);
    }
    set("hook", "hook.own.command", "");
    set("alias", "alias.status", "");
    f.set("alias.log", &format!("!{}", f.program("alias")));
    let verify = f.script("verify", &format!("#!/bin/sh\n{}\n", f.program("gpg")));
    f.set("gpg.program", &verify);
    f.set("log.showSignature", "true");
    f.set("diff.submodule", "diff");
    f.set("protocol.allow", "always");
    f.set("protocol.file.allow", "always");
    f.set("remote.origin.url", "ssh://localhost:9/x");
    f.set("remote.here.url", &f.at("sub").display().to_string());
    let hooks = f.app.join("own-hooks");
    fs::create_dir(&hooks).unwrap();
    f.script(
        "app/own-hooks/pre-commit",
        &format!("#!/bin/sh\n{}\n", f.program("hook-file")),
    );
    f.set("core.hooksPath", &hooks.display().to_string());
    for (name, key) in [
        ("sub-diff", "diff.external"),
        ("sub-fsmonitor", "core.fsmonitor"),
    ] {
        plain(&sub, &["config", key, &f.program(name)]);
    }
    f.ran();
    f
}

#[test]
fn the_app_s_git_starts_no_program_that_only_the_folder_names() {
    let asked = |f: &Folder, git: &dyn Fn(&[&str]) -> Command| {
        let mut ran = Vec::new();
        for (n, args) in ASKED.iter().enumerate() {
            // Never the same as in the index, so that Git reads the files again.
            f.write("a.txt", &format!("text {n}\n"));
            f.write("p.dat", &format!("data {n}\n"));
            f.write("sub/a.txt", &format!("sub {n}\n"));
            git(args).stdin(Stdio::null()).output().unwrap();
            ran.extend(
                f.ran()
                    .into_iter()
                    .map(|name| format!("{name}: {}", args[0])),
            );
        }
        ran
    };
    // Each of these is reached when nothing is said, so the test is about something.
    let f = naming_programs();
    let plain = asked(&f, &|args| {
        let mut git = Command::new("git");
        git.env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1");
        git.arg("-C").arg(&f.app).args(args);
        git
    });
    for name in [
        "clean",
        "smudge",
        "process",
        "textconv",
        "merge",
        "gpg",
        "ssh",
        "upload",
        "fsmonitor",
        "hook",
        "hook-file",
        "sub-diff",
        "sub-fsmonitor",
    ] {
        let reached = plain.iter().any(|ran| ran.starts_with(&format!("{name}:")));
        assert!(reached, "{name} in {plain:?}");
    }
    let f = naming_programs();
    let nothing: Vec<String> = Vec::new();
    assert_eq!(asked(&f, &|args| worktree_git(&f.app, args)), nothing);
    let f = naming_programs();
    assert_eq!(
        asked(&f, &|args| {
            let mut git = host_git_at(&f.app);
            git.args(args);
            git
        }),
        nothing
    );
    let f = naming_programs();
    assert_eq!(
        asked(&f, &|args| {
            // A program that starts Git, as `gh` does.
            let mut other = Command::new("env");
            limit_programs(&mut other, &f.app, &[]);
            other
                .env("GIT_CONFIG_GLOBAL", "/dev/null")
                .env("GIT_CONFIG_NOSYSTEM", "1");
            other.arg("git").arg("-C").arg(&f.app).args(args);
            other
        }),
        nothing
    );
}

/// `.gitmodules` can ask for a submodule to be looked into, which has settings of its own.
#[test]
fn the_git_of_other_programs_stays_out_of_submodules() {
    let f = Folder::new();
    submodule(&f);
    f.plain(&["commit", "-qm", "first"]);
    let ignore = ["submodule.sub.ignore", "none"];
    f.plain(&[&["config", "--file", ".gitmodules"][..], &ignore].concat());
    let sub = f.app.join("sub");
    plain(
        &sub,
        &["config", "filter.own.clean", &f.program("sub-filter")],
    );
    let attributes = f.app.join(".git/modules/sub/info/attributes");
    fs::create_dir_all(attributes.parent().unwrap()).unwrap();
    fs::write(attributes, "a.txt filter=own\n").unwrap();
    // As long as the one it replaces, so only reading it tells them apart.
    fs::write(sub.join("a.txt"), "SUB\n").unwrap();
    let edited = fs::File::options().write(true).open(sub.join("a.txt"));
    let then = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000);
    edited.unwrap().set_modified(then).unwrap();

    f.plain(&["status", "--porcelain"]);
    let ran = f.ran();
    assert!(ran.contains("sub-filter"), "{ran:?}");
    let mut other = Command::new("env");
    limit_programs(&mut other, &f.app, &[]);
    let done = other
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .args(["git", "-C"])
        .arg(&f.app)
        .args(["status", "--porcelain"])
        .output()
        .unwrap();
    assert!(done.status.success(), "{done:?}");
    assert_eq!(f.ran(), BTreeSet::new());
}

#[test]
fn settings_that_cannot_be_read_stop_the_run() {
    let f = naming_programs();
    let mut settings = fs::read(f.app.join(".git/config")).unwrap();
    settings.extend(b"[broken\n");
    fs::write(f.app.join(".git/config"), settings).unwrap();
    let out = worktree_git(&f.app, &["status"]).output().unwrap();
    assert!(!out.status.success());
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("bad config line"),
        "{out:?}"
    );
    assert!(leaves_out_filters(&f.app));
    assert_eq!(f.ran(), BTreeSet::new());
}

#[test]
fn a_name_that_is_not_utf_8_counts_too() {
    let f = Folder::new();
    f.write("a.txt", "one\n");
    let mut attributes = b"a.txt filter=".to_vec();
    attributes.extend(b"o=\xff\n");
    fs::write(f.app.join(".gitattributes"), attributes).unwrap();
    f.git(&["add", "."]);
    f.git(&["commit", "-qm", "first"]);
    let mut settings = fs::read(f.app.join(".git/config")).unwrap();
    settings.extend(b"[filter \"o=\xff\"]\n\tclean = \"");
    settings.extend(f.program("clean").bytes());
    settings.extend(b"; cat\"\n");
    fs::write(f.app.join(".git/config"), settings).unwrap();
    f.write("a.txt", "two\n");
    f.plain(&["diff", "HEAD"]);
    assert!(f.ran().contains("clean"));
    assert!(f.git(&["diff", "HEAD"]).contains("+two"));
    assert_eq!(f.ran(), BTreeSet::new());
}

/// The shape of Git LFS: the repository holds a line that names the content.
fn person_with_media(f: &Folder) {
    let store = f.at("store").display().to_string();
    let clean = format!("tee {store} | wc -c | sed 's/^/size /'");
    f.person(&[
        ("filter.media.clean", &clean),
        (
            "filter.media.smudge",
            &format!("cat > /dev/null; cat {store}"),
        ),
        ("filter.media.required", "true"),
    ]);
    f.attributes("*.bin filter=media\n");
    f.write("a.bin", "content\n");
}

#[test]
fn a_filter_the_person_has_shows_stores_and_writes_its_files() {
    let f = Folder::new();
    person_with_media(&f);
    // The folder's own idea of the same filter does not count.
    f.set("filter.media.clean", &f.program("clean"));
    f.set("filter.media.required", "false");
    f.git(&["add", "-A", "--"]);
    f.git(&["commit", "-qm", "first"]);
    assert_eq!(f.git(&["show", "HEAD:a.bin"]), "size 8");
    // Read again, it is the same file.
    f.write("a.bin", "content\n");
    assert_eq!(f.git(&["status", "--porcelain=v1"]), "");
    fs::remove_file(f.app.join("a.bin")).unwrap();
    f.git(&["checkout-index", "-f", "a.bin"]);
    assert_eq!(
        fs::read_to_string(f.app.join("a.bin")).unwrap(),
        "content\n"
    );
    f.git(&["worktree", "add", "-q", "-b", "tree", "../tree"]);
    assert_eq!(
        fs::read_to_string(f.at("tree").join("a.bin")).unwrap(),
        "content\n"
    );
    assert_eq!(f.ran(), BTreeSet::new());
    PERSON.set(None);
}

#[test]
fn git_lfs_set_up_in_the_folder_itself_still_runs() {
    let f = Folder::new();
    f.attributes("*.bin filter=lfs\n");
    // What `git lfs install --local` writes.
    f.set("filter.lfs.clean", "git-lfs clean -- %f");
    f.set("filter.lfs.smudge", "git-lfs smudge -- %f");
    f.set("filter.lfs.process", "git-lfs filter-process");
    f.set("filter.lfs.required", "true");
    fs::create_dir(f.at("bin")).unwrap();
    let process = f.program("lfs-process");
    f.script(
        "bin/git-lfs",
        &format!(
            "#!/bin/sh\nif [ $1 = clean ]; then sed 's/^/lfs /'; else {process}; exit 1; fi\n"
        ),
    );
    f.write("a.bin", "content\n");
    let path = format!(
        "{}:{}",
        f.at("bin").display(),
        std::env::var("PATH").unwrap()
    );
    let add = |f: &Folder| {
        let mut git = worktree_git(&f.app, &["add", "-A", "--"]);
        git.env("PATH", &path).output().unwrap()
    };
    let out = add(&f);
    assert!(
        !out.status.success() && f.ran().contains("lfs-process"),
        "{out:?}"
    );
    // Another program under the same name does not, and the rest of the filter still does.
    f.plain(&["config", "filter.lfs.clean", &f.program("other")]);
    assert!(!add(&f).status.success());
    assert_eq!(f.ran(), BTreeSet::from(["lfs-process".into()]));
    f.plain(&["config", "filter.lfs.clean", "git-lfs clean -- %f"]);
    f.plain(&["config", "--unset", "filter.lfs.process"]);
    assert!(add(&f).status.success());
    assert_eq!(f.git(&["show", ":a.bin"]), "lfs content");
    // With another one for `process`, Git takes no other part of a filter: refused.
    f.plain(&["config", "filter.lfs.process", &f.program("other")]);
    f.write("a.bin", "changed content\n");
    assert!(!add(&f).status.success());
    assert_eq!(f.ran(), BTreeSet::new());
}

#[test]
fn a_filter_only_the_folder_has_shows_the_file_and_refuses_to_store_it() {
    let f = Folder::new();
    f.attributes("*.txt filter=own\n");
    f.write("a.txt", "one\n");
    f.git(&["add", "."]);
    f.git(&["commit", "-qm", "first"]);
    assert!(!leaves_out_filters(&f.app));
    f.set("filter.own.clean", &(f.program("clean") + "; cat"));
    f.set("filter.own.smudge", &(f.program("smudge") + "; cat"));
    f.write("a.txt", "two\n");
    assert_eq!(f.git(&["status", "--porcelain=v1"]), " M a.txt");
    assert!(f.git(&["diff", "HEAD"]).contains("+two"));
    let refused = |args: &[&str]| {
        let out = worktree_git(&f.app, args).output().unwrap();
        assert!(!out.status.success(), "{args:?}");
        missing_filter(&String::from_utf8_lossy(&out.stderr)).map(str::to_owned)
    };
    assert_eq!(refused(&["add", "-u"]).as_deref(), Some("own"));
    let prefix = format!("--prefix={}/", f.at("elsewhere").display());
    assert_eq!(
        refused(&["checkout-index", "-f", &prefix, "a.txt"]).as_deref(),
        Some("own")
    );
    assert!(leaves_out_filters(&f.app));
    assert_eq!(f.git(&["show", ":a.txt"]), "one");
    // Other files are not held up by it.
    f.write("b.md", "text\n");
    f.git(&["add", "--", "b.md"]);
    assert_eq!(f.ran(), BTreeSet::new());
}

#[test]
fn a_commit_is_signed_with_the_person_s_program() {
    let f = Folder::new();
    let sign = f.script("sign", SIGN);
    f.person(&[("gpg.program", &sign)]);
    f.set("commit.gpgSign", "true");
    f.set(
        "gpg.program",
        &f.script(
            "other",
            &format!("#!/bin/sh\n{}\nexit 1\n", f.program("gpg")),
        ),
    );
    f.write("a.txt", "one\n");
    f.git(&["add", "."]);
    f.git(&["commit", "-qm", "first"]);
    assert!(f
        .git(&["cat-file", "commit", "HEAD"])
        .contains("gpgsig -----BEGIN PGP"));
    assert_eq!(f.git(&["log", "-1", "--format=%s"]), "first");
    assert_eq!(f.ran(), BTreeSet::new());
    PERSON.set(None);
}

#[test]
fn passwords_come_from_the_person_s_helpers() {
    let f = Folder::new();
    let answers = |name: &str| {
        format!(
            "!{}; echo username={name}; echo password=x; :",
            f.program(name)
        )
    };
    f.set("credential.helper", &answers("folder"));
    f.set(
        "credential.https://example.invalid.helper",
        &answers("folder"),
    );
    f.person(&[(
        "credential.https://example.invalid.helper",
        &answers("person"),
    )]);
    let user = || {
        let mut git = host_git_at(&f.app)
            .args(["credential", "fill"])
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("HOME", f.app.parent().unwrap())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = git.stdin.take().unwrap();
        stdin
            .write_all(b"protocol=https\nhost=example.invalid\n\n")
            .unwrap();
        drop(stdin);
        let out = String::from_utf8(git.wait_with_output().unwrap().stdout).unwrap();
        out.lines()
            .find_map(|line| line.strip_prefix("username=").map(str::to_owned))
    };
    assert_eq!(user().as_deref(), Some("person"));
    assert_eq!(f.ran(), BTreeSet::from(["person".into()]));
    // A helper that comes with Git keeps its place, in the folder's settings too.
    PERSON.set(None);
    // With an option it could read and keep passwords in a place that the folder chooses.
    fs::write(f.at("saved"), "https://saved:x@example.invalid\n").unwrap();
    f.set(
        "credential.helper",
        &format!("store --file={}", f.at("saved").display()),
    );
    assert_eq!(user(), None);
    fs::rename(f.at("saved"), f.at(".git-credentials")).unwrap();
    f.set("credential.helper", "store");
    assert_eq!(user().as_deref(), Some("saved"));
    assert_eq!(f.ran(), BTreeSet::new());
}

#[test]
fn a_push_goes_to_a_remote_outside_the_folder() {
    let f = Folder::new();
    f.write("a.txt", "one\n");
    f.git(&["add", "."]);
    f.git(&["commit", "-qm", "first"]);
    f.git(&["worktree", "add", "-q", "-b", "tree", "../tree"]);
    for (place, inside) in [("../out.git", false), ("in.git", true), ("./deep/in", true)] {
        let place = f.app.join(place);
        fs::create_dir_all(&place).unwrap();
        let name = place.display().to_string();
        f.plain(&["init", "-q", "--bare", &name]);
        let hook = place.join("hooks/pre-receive");
        f.script(
            &hook.display().to_string(),
            &format!("#!/bin/sh\n{}\n", f.program("remote-hook")),
        );
        for address in [name.clone(), format!("file://{name}")] {
            f.plain(&["remote", "remove", "origin"]);
            f.plain(&["remote", "add", "origin", &address]);
            for from in [f.app.clone(), f.at("tree")] {
                let push = ["push", "-q", "-f", "origin", "HEAD"];
                let out = worktree_git(&from, &push).output().unwrap();
                assert_eq!(out.status.success(), !inside, "{address}: {out:?}");
                // A remote elsewhere has the rules it was given.
                assert_eq!(f.ran().is_empty(), inside, "{address}");
                plain(&place, &["update-ref", "-d", "refs/heads/work"]);
                plain(&place, &["update-ref", "-d", "refs/heads/tree"]);
            }
        }
    }
    // With the program for the other side named by the folder, not even there.
    f.plain(&["remote", "set-url", "origin", "../out.git"]);
    f.set("remote.origin.receivepack", &f.program("receive"));
    assert!(!worktree_git(&f.app, &["push", "origin", "HEAD"])
        .output()
        .unwrap()
        .status
        .success());
    assert_eq!(f.ran(), BTreeSet::new());
}

#[test]
fn an_object_that_is_not_here_is_fetched_without_the_folder_s_programs() {
    let f = Folder::new();
    f.write("a.txt", "one\n");
    f.git(&["add", "."]);
    f.git(&["commit", "-qm", "first"]);
    f.set("uploadpack.allowFilter", "true");
    f.set("uploadpack.allowAnySHA1InWant", "true");
    let from = format!("file://{}", f.app.display());
    f.plain(&[
        "clone",
        "-q",
        "--no-checkout",
        "--filter=blob:none",
        &from,
        "../part",
    ]);
    let part = f.at("part");
    let missing = |ask: &[&str]| worktree_git(&part, ask).output().unwrap();
    plain(
        &part,
        &["config", "remote.origin.uploadpack", &f.program("upload")],
    );
    assert!(!missing(&["show", "HEAD:a.txt"]).status.success());
    assert_eq!(f.ran(), BTreeSet::new());
    plain(&part, &["config", "--unset", "remote.origin.uploadpack"]);
    let out = missing(&["show", "HEAD:a.txt"]);
    assert_eq!(String::from_utf8_lossy(&out.stdout), "one\n", "{out:?}");
}

#[test]
fn a_folder_s_setting_that_starts_what_git_would_is_kept() {
    for (value, kept) in [
        ("ssh", true),
        ("ssh -i ~/.ssh/work -o IdentitiesOnly=yes", true),
        ("ssh -p 2222 -oUser=git", true),
        ("ssh -i ~/.ssh/work -F /dev/null", false),
        ("ssh -o ProxyCommand=touch", false),
        ("ssh -i", false),
        ("ssh -i -oProxyCommand=touch", false),
        ("ssh other", false),
        ("ssh -i $(touch x)", false),
        ("ssh -p 22;touch x", false),
        ("./ssh", false),
        ("", false),
    ] {
        assert_eq!(known("core.sshcommand", value), kept, "{value}");
    }
    for (value, kept) in [
        ("store", true),
        ("cache", true),
        ("cache --timeout=3600", false),
        ("store --file=/tmp/store", false),
        ("store; touch x", false),
        ("!touch x", false),
        ("/tmp/store", false),
        ("own", false),
    ] {
        assert_eq!(known("credential.helper", value), kept, "{value}");
        assert_eq!(
            known("credential.https://a.b.helper", value),
            kept,
            "{value}"
        );
    }
    assert!(!known("filter.lfs.clean", "git-lfs clean -- %f; touch x"));
}

#[test]
fn a_filter_is_named_only_when_it_did_not_run() {
    assert_eq!(
        missing_filter("fatal: a b.txt: clean filter 'own' failed"),
        Some("own")
    );
    assert_eq!(
        missing_filter("fatal: a.txt: smudge filter own failed"),
        Some("own")
    );
    let ran = "error: external filter 'false' failed 1\nfatal: a.txt: clean filter 'own' failed";
    assert_eq!(missing_filter(ran), None);
    assert_eq!(missing_filter("fatal: not a git repository"), None);
}

/// The person's choice of a program comes before one of the folder's that Git could start anyway.
#[test]
fn the_person_s_program_comes_before_a_known_one_of_the_folder() {
    let f = Folder::new();
    f.plain(&["commit", "-q", "--allow-empty", "-m", "a"]);
    let script = |name: &str| f.script(name, &format!("#!/bin/sh\n{}\n", f.program(name)));
    let (ssh, gpg) = (script("my-ssh"), script("my-gpg"));
    f.person(&[("core.sshCommand", &ssh), ("gpg.program", &gpg)]);
    f.set("core.sshCommand", "ssh -i ~/.ssh/work");
    let run = |args: &[&str]| {
        host_git_at(&f.app).args(args).output().unwrap();
        f.ran()
    };
    let fetch = ["ls-remote", "ssh://h.invalid/x"];
    assert_eq!(run(&fetch), BTreeSet::from(["my-ssh".into()]));
    // Two names of one setting for Git.
    let sign = ["commit", "-q", "-S", "--allow-empty", "-m", "a"];
    for name in ["gpg.program", "gpg.openpgp.program"] {
        f.set(name, "gpg");
        assert_eq!(run(&sign), BTreeSet::from(["my-gpg".into()]), "{name}");
        // Each by itself.
        f.plain(&["config", "--unset", name]);
    }
    PERSON.set(None);
}

/// Git takes the first rule that fits the host, and the person's can be for another one.
#[test]
fn a_proxy_for_git_is_only_the_person_s() {
    // Comes before any setting.
    if !again_with(&[("GIT_ALLOW_PROTOCOL", "git:https")]) {
        return;
    }
    let f = Folder::new();
    let script = |name: &str| f.script(name, &format!("#!/bin/sh\n{}\n", f.program(name)));
    let (mine, theirs) = (script("mine"), script("theirs"));
    let ask = |host: &str| {
        let mut git = host_git_at(&f.app);
        // As a caller may do afterwards.
        git.env("GIT_CONFIG_GLOBAL", f.at("person"));
        let address = format!("git://{host}/x");
        let out = git.args(["ls-remote", &address]).output().unwrap();
        let refused = String::from_utf8_lossy(&out.stderr).contains("not allowed");
        (f.ran(), refused)
    };
    let own = BTreeSet::from(["mine".to_string()]);
    let none = BTreeSet::new();
    let for_one = format!("{mine} for a.invalid");
    f.person(&[("core.gitProxy", &for_one)]);
    assert_eq!(ask("a.invalid"), (own.clone(), false));
    f.set("core.gitProxy", &theirs);
    f.plain(&["ls-remote", "git://b.invalid/x"]);
    assert_eq!(f.ran(), BTreeSet::from(["theirs".into()]));
    // It cannot be told which host Git will ask, so none is.
    assert_eq!(ask("a.invalid"), (none.clone(), true));
    assert_eq!(ask("b.invalid"), (none.clone(), true));
    // After one of the person's for every host, the folder's is never reached.
    f.person(&[("core.gitProxy", &mine)]);
    assert_eq!(ask("b.invalid"), (own, false));
    fs::remove_file(f.at("person")).unwrap();
    PERSON.set(None);
    assert_eq!(ask("b.invalid"), (none, false));
}

/// A pipe that nobody writes to. Who waits for it is let go when the test ends, and also when the
/// test program is stopped.
struct Pipe {
    at: PathBuf,
    watch: std::process::Child,
}

impl Pipe {
    fn new(at: PathBuf) -> Self {
        assert!(Command::new("mkfifo").arg(&at).status().unwrap().success());
        let watch = "while kill -0 $PPID; do sleep 0.2; done 2>/dev/null; : <>\"$0\"";
        let watch = Command::new("sh").args(["-c", watch]).arg(&at).spawn();
        let watch = watch.unwrap();
        Self { at, watch }
    }
}

impl Drop for Pipe {
    fn drop(&mut self) {
        let _ = self.watch.kill();
        let _ = self.watch.wait();
        // Whoever waits for the other side finds it, and then the end.
        let _ = fs::File::options().read(true).write(true).open(&self.at);
    }
}

/// Git would wait for ever for a pipe that the settings include, whatever it is asked.
#[test]
fn settings_that_never_end_stop_the_run() {
    let f = Folder::new();
    let _pipe = Pipe::new(f.app.join("pipe"));
    f.set("include.path", "../pipe");
    let (said, heard) = std::sync::mpsc::channel();
    let start = Instant::now();
    for args in [&["rev-parse", "HEAD"][..], &["status"]] {
        let (said, app) = (said.clone(), f.app.clone());
        std::thread::spawn(move || {
            let out = worktree_git(&app, args).output().unwrap();
            said.send(String::from_utf8_lossy(&out.stderr).into_owned())
        });
    }
    for _ in 0..2 {
        let said = heard.recv_timeout(LISTING + Duration::from_secs(5));
        assert!(said.unwrap().contains("could not be read in time"));
    }
    // Read once for each.
    assert!(start.elapsed() < LISTING + Duration::from_secs(5));
    assert!(!lists_in(&f.app));
}

/// Whether Git still lists the settings of `app`, after a moment to end.
fn lists_in(app: &Path) -> bool {
    let app = app.to_str().unwrap();
    let start = Instant::now();
    loop {
        let all = fs::read_dir("/proc").into_iter().flatten().flatten();
        let runs = all
            .filter_map(|process| fs::read(process.path().join("cmdline")).ok())
            .map(|line| String::from_utf8_lossy(&line).into_owned())
            .any(|line| line.contains(app) && line.contains("--list"));
        if !runs || start.elapsed() > Duration::from_secs(3) {
            return runs;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// The app can end, or be ended, while Git waits for the settings: then nobody is left to end it.
#[test]
#[cfg(target_os = "linux")]
fn a_listing_ends_also_when_the_program_that_asked_is_gone() {
    const NAME: &str = "CORTEX_TEST_LISTS_IN";
    if let Some(app) = std::env::var_os(NAME) {
        let app = PathBuf::from(app);
        let of_it = app.clone();
        std::thread::spawn(move || worktree_git(&of_it, &["status"]).output());
        std::thread::sleep(Duration::from_secs(1));
        // It had started.
        std::process::exit(if lists_in(&app) { 0 } else { 1 });
    }
    let f = Folder::new();
    let _pipe = Pipe::new(f.app.join("pipe"));
    f.set("include.path", "../pipe");
    let own = std::thread::current().name().unwrap().to_owned();
    let asked = Command::new(std::env::current_exe().unwrap())
        .args([own.as_str(), "--exact"])
        .env(NAME, &f.app)
        .stdout(Stdio::null())
        .status();
    assert!(asked.unwrap().success());
    std::thread::sleep(LISTING);
    assert!(!lists_in(&f.app), "it was left behind");
}

/// What is told comes from the settings of the repository that Git then uses.
#[test]
fn a_git_folder_is_told_from_its_own_settings() {
    let (f, other) = (Folder::new(), Folder::new());
    other.set("filter.late.clean", "cat");
    let told = |git: Command| {
        let mut values = git.get_envs().filter_map(|(_, value)| value);
        values.any(|value| value == "filter.late.clean")
    };
    assert!(told(super::super::git_of(
        &other.app.join(".git"),
        "rev-parse"
    )));
    assert!(!told(super::super::git_of(
        &f.app.join(".git"),
        "rev-parse"
    )));
}

/// Runs this test again as a program of its own with these variables, which count for the whole
/// program. `true` in that one, where the test goes on.
fn again_with(vars: &[(&str, &str)]) -> bool {
    const AGAIN: &str = "CORTEX_TEST_AGAIN";
    if std::env::var_os(AGAIN).is_some() {
        return true;
    }
    let own = std::thread::current().name().unwrap().to_owned();
    let out = Command::new(std::env::current_exe().unwrap())
        .args([own.as_str(), "--exact"])
        .env_remove("GIT_ASKPASS")
        .envs(vars.iter().copied())
        .env(AGAIN, "1")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    false
}

/// Git in `f` with a helper `git-remote-x`, asked for the branches at `address`.
fn asks_helper(f: &Folder, address: &str) -> BTreeSet<String> {
    let _ = fs::create_dir(f.at("bin"));
    f.script(
        "bin/git-remote-x",
        &format!("#!/bin/sh\n{}\nexit 1\n", f.program("helper")),
    );
    let path = std::env::var("PATH").unwrap();
    let mut git = host_git_at(&f.app);
    git.env("PATH", format!("{}:{path}", f.at("bin").display()));
    git.args(["ls-remote", address]).output().unwrap();
    f.ran()
}

/// An address can name any program `git-remote-<x>`.
#[test]
fn an_address_starts_only_a_helper_that_the_person_allows() {
    let f = Folder::new();
    let ran = BTreeSet::from(["helper".to_string()]);
    f.set("remote.named.url", "y");
    f.set("remote.named.vcs", "x");
    for key in ["user.name", "protocol.allow", "protocol.x.allow"] {
        f.set(key, "always");
        for address in ["x::a", "x://a/b", "named"] {
            let ran = asks_helper(&f, address);
            assert_eq!(ran, BTreeSet::new(), "{key} {address}");
        }
    }
    for key in ["protocol.x.allow", "protocol.allow"] {
        f.person(&[(key, "always")]);
        assert_eq!(asks_helper(&f, "x::a"), ran, "{key}");
        fs::remove_file(f.at("person")).unwrap();
    }
    PERSON.set(None);
}

#[test]
fn transports_are_as_the_person_has_them() {
    let f = Folder::new();
    f.plain(&["commit", "-q", "--allow-empty", "-m", "a"]);
    f.plain(&["clone", "-q", "--bare", ".", "../other"]);
    let allowed = |address: &str| {
        let mut git = host_git_at(&f.app);
        // In place of a connection.
        git.env("GIT_SSH_COMMAND", "false")
            .env("GIT_PROXY_COMMAND", "false")
            .env("http_proxy", "http://127.0.0.1:9")
            .env("https_proxy", "http://127.0.0.1:9");
        let out = git.args(["ls-remote", address]).output().unwrap();
        !String::from_utf8_lossy(&out.stderr).contains("not allowed")
    };
    let usual = [
        "../other",
        "git://h.invalid/x",
        "http://h.invalid/x",
        "https://h.invalid/x",
        "ssh://h.invalid/x",
        "h.invalid:x",
    ];
    for address in usual {
        assert!(allowed(address), "{address}");
    }
    assert!(!allowed("ext::true"));
    // What the person refuses stays so, whatever the folder says.
    f.person(&[("protocol.http.allow", "never")]);
    f.set("protocol.http.allow", "always");
    assert!(!allowed("http://h.invalid/x") && allowed("https://h.invalid/x"));
    f.person(&[
        ("protocol.allow", "never"),
        ("protocol.ssh.allow", "always"),
    ]);
    assert!(!allowed("https://h.invalid/x") && allowed("h.invalid:x"));
    fs::remove_file(f.at("person")).unwrap();
    // The folder may refuse one too.
    f.set("protocol.git.allow", "never");
    assert!(!allowed("git://h.invalid/x"));
    PERSON.set(None);
}

/// Git takes the first value: the person's when it is in their settings, but not when it came
/// with the command.
#[test]
fn the_other_side_of_a_remote_here_is_never_the_folder_s() {
    // Comes before any setting.
    if !again_with(&[("GIT_ALLOW_PROTOCOL", "file:https")]) {
        return;
    }
    let f = Folder::new();
    f.plain(&["commit", "-q", "--allow-empty", "-m", "a"]);
    f.plain(&["clone", "-q", "--bare", ".", "../other"]);
    f.set("remote.o.url", "../other");
    let ask = |named: bool| {
        let make = || {
            let mut git = Command::new("git");
            git.env("GIT_CONFIG_GLOBAL", f.at("person"))
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .arg("-C")
                .arg(&f.app);
            if named {
                let mine = f.program("mine") + "; git-upload-pack";
                git.args(["-c", &format!("remote.o.uploadpack={mine}")]);
            }
            git
        };
        let mut git = make();
        limit(&mut git, None, &f.app, None, make);
        let done = git.args(["ls-remote", "o"]).output().unwrap();
        (done.status.success(), f.ran())
    };
    assert_eq!(ask(false), (true, BTreeSet::new()));
    assert_eq!(ask(true), (true, BTreeSet::from(["mine".into()])));
    let theirs = f.program("theirs") + "; git-upload-pack";
    f.set("remote.o.uploadpack", &theirs);
    assert_eq!(ask(false), (false, BTreeSet::new()));
    assert_eq!(ask(true), (false, BTreeSet::new()));
    let mine = f.program("mine") + "; git-upload-pack";
    f.person(&[("remote.o.uploadpack", &mine)]);
    assert_eq!(ask(false), (true, BTreeSet::from(["mine".into()])));
    PERSON.set(None);
}

/// Without a setting, Git asks the program of `SSH_ASKPASS`.
#[test]
fn the_person_s_program_for_passwords_goes_on_working() {
    let tmp = tempfile::tempdir().unwrap();
    let mine = tmp.path().join("mine");
    crate::testing::program(&mine, "#!/bin/sh\necho mine\n");
    if !again_with(&[("SSH_ASKPASS", mine.to_str().unwrap())]) {
        return;
    }
    let f = Folder::new();
    f.set("core.askPass", &f.program("theirs"));
    let mut git = host_git_at(&f.app)
        .args(["credential", "fill"])
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let asked = b"protocol=https\nhost=h.invalid\nusername=u\n\n";
    git.stdin.take().unwrap().write_all(asked).unwrap();
    let out = git.wait_with_output().unwrap();
    assert!(String::from_utf8_lossy(&out.stdout).contains("password=mine"));
    assert_eq!(f.ran(), BTreeSet::new());
}

/// Where there is Git and nothing else.
#[test]
fn git_needs_no_other_program() {
    let bin = tempfile::tempdir().unwrap();
    let path = std::env::var_os("PATH").unwrap();
    let git = std::env::split_paths(&path).map(|dir| dir.join("git"));
    let git = git.into_iter().find(|file| file.exists()).unwrap();
    std::os::unix::fs::symlink(git, bin.path().join("git")).unwrap();
    let pipe = bin.path().join("pipe");
    let again = std::env::var_os("CORTEX_TEST_PIPE").is_some();
    let _pipe = (!again).then(|| Pipe::new(pipe.clone()));
    let vars = [
        ("PATH", bin.path().to_str().unwrap()),
        ("CORTEX_TEST_PIPE", pipe.to_str().unwrap()),
    ];
    if !again_with(&vars) {
        return;
    }
    let f = Folder::new();
    f.git(&["rev-parse", "--show-toplevel"]);
    f.git(&["status"]);
    f.set("include.path", &std::env::var("CORTEX_TEST_PIPE").unwrap());
    let out = worktree_git(&f.app, &["rev-parse", "HEAD"])
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&out.stderr).contains("could not be read in time"));
    assert!(!lists_in(&f.app));
}

/// Not every setting of that section says which transports may be used.
#[test]
fn the_folder_s_version_of_the_protocol_is_kept() {
    let f = Folder::new();
    f.plain(&["commit", "-q", "--allow-empty", "-m", "a"]);
    f.plain(&["clone", "-q", "--bare", ".", "../other"]);
    f.set("remote.o.url", "../other");
    f.set("protocol.version", "2");
    f.git(&["fetch", "o"]);
    assert_eq!(f.git(&["config", "protocol.version"]), "2");
}

/// Over `ssh` that program runs on the other computer, with the person's key.
#[test]
fn the_other_side_over_ssh_is_never_the_folder_s() {
    let f = Folder::new();
    f.plain(&["commit", "-q", "--allow-empty", "-m", "a"]);
    let ssh = f.script(
        "ssh",
        &format!(
            "#!/bin/sh\necho \"$*\" >> {}\nexit 1\n",
            f.at("asked").display()
        ),
    );
    f.set("remote.o.url", "h.invalid:x");
    let ask = |args: &[&str]| {
        let mut git = worktree_git(&f.app, args);
        git.env("GIT_SSH_COMMAND", &ssh).output().unwrap();
        let asked = fs::read_to_string(f.at("asked")).unwrap_or_default();
        let _ = fs::remove_file(f.at("asked"));
        asked
    };
    let (fetch, push) = (["fetch", "o"], ["push", "o", "work"]);
    f.set("remote.o.uploadpack", "git-upload-pack");
    f.set("remote.o.receivepack", "other");
    // What it gets matters only to a push.
    assert!(ask(&fetch).contains("git-upload-pack"));
    assert_eq!(ask(&push), "");
    f.plain(&["config", "remote.o.receivepack", "git-receive-pack"]);
    assert!(ask(&push).contains("git-receive-pack"));
    f.plain(&["config", "remote.o.uploadpack", "other"]);
    assert_eq!(ask(&fetch), "");
    // The person's own place for it comes first.
    f.person(&[("remote.o.uploadpack", "/opt/git-upload-pack")]);
    assert!(ask(&fetch).contains("/opt/git-upload-pack"));
    PERSON.set(None);
}

/// One remote's program stops no other remote.
#[test]
fn a_program_for_one_remote_refuses_only_that_one() {
    let f = Folder::new();
    f.plain(&["commit", "-q", "--allow-empty", "-m", "a"]);
    f.plain(&["clone", "-q", "--bare", ".", "../other"]);
    f.set("remote.o.url", "../other");
    f.set("remote.named.url", "../other");
    f.set("remote.named.uploadpack", &f.program("upload"));
    f.set("remote.named.receivepack", &f.program("receive"));
    f.git(&["fetch", "o"]);
    f.git(&["fetch", "../other"]);
    f.git(&["push", "o", "HEAD:refs/heads/new"]);
    for args in [&["fetch", "named"][..], &["push", "named", "work"]] {
        let out = worktree_git(&f.app, args).output().unwrap();
        assert!(
            String::from_utf8_lossy(&out.stderr).contains(NO_SIDE),
            "{out:?}"
        );
    }
    assert_eq!(f.ran(), BTreeSet::new());
}

/// Where a setting reaches the network or a secret, one that the app does not know is taken back or
/// refused: Git and Git LFS get new ones.
#[test]
fn a_setting_of_the_folder_that_is_on_no_list_does_not_count() {
    let http = |f: &Folder| {
        let mut git = host_git_at(&f.app);
        let out = git.args(["ls-remote", "http://127.0.0.1:9/x"]).output();
        !String::from_utf8_lossy(&out.unwrap().stderr).contains("not allowed")
    };
    let value = |f: &Folder, key: &str| {
        let out = host_git_at(&f.app).args(["config", "--get", key]).output();
        String::from_utf8_lossy(&out.unwrap().stdout)
            .trim_end()
            .to_owned()
    };
    for key in [
        "lfs.madeUp",
        "lfs.https://h.invalid/x.madeUp",
        "lfs.customtransfer.a.madeUp",
        "lfs.customtransfer.a.args",
        "lfs.extension.a.clean",
        "lfs.standaloneTransferAgent",
        "lfs.storage",
        "http.cookieFile",
    ] {
        let f = Folder::new();
        f.set(key, "theirs");
        assert_eq!((value(&f, key).as_str(), http(&f)), ("", true), "{key}");
        f.person(&[(key, "mine")]);
        assert_eq!((value(&f, key).as_str(), http(&f)), ("mine", true), "{key}");
        PERSON.set(None);
    }
    for key in [
        "credential.madeUp",
        "credential.https://h.invalid.madeUp",
        "http.madeUp",
        "http.https://h.invalid/.madeUp",
        "remote.o.proxyMadeUp",
        "http.sslCAInfo",
        "http.sslCert",
        "http.sslKey",
    ] {
        let f = Folder::new();
        f.set(key, "theirs");
        assert!(!http(&f), "{key}");
        f.person(&[(key, "mine")]);
        assert_eq!((value(&f, key).as_str(), http(&f)), ("mine", true), "{key}");
        PERSON.set(None);
    }
    // Which of the two counts for an address, only Git can tell.
    let f = Folder::new();
    f.set("http.https://h.invalid/.sslVerify", "true");
    assert!(http(&f));
    f.person(&[("http.sslVerify", "false")]);
    assert!(!http(&f));
    PERSON.set(None);
    // Two of these both count.
    let f = Folder::new();
    f.set("http.extraHeader", "X-A: 1");
    f.person(&[("http.extraHeader", "X-B: 1")]);
    assert!(!http(&f));
    PERSON.set(None);
    let f = Folder::new();
    for (key, given, told) in [
        ("http.sslVerify", "false", "true"),
        ("http.saveCookies", "true", "false"),
        ("http.postBuffer", "1000000", "1000000"),
        ("lfs.url", "https://h.invalid/x", "https://h.invalid/x"),
        ("credential.username", "me", "me"),
    ] {
        f.set(key, given);
        assert_eq!((value(&f, key).as_str(), http(&f)), (told, true), "{key}");
    }
}

/// What goes over `http` goes through the person's proxy or none.
#[test]
fn a_proxy_for_http_is_only_the_person_s() {
    let vars = ["http_proxy", "https_proxy", "all_proxy", "no_proxy"];
    if vars.iter().any(|v| std::env::var_os(v).is_some()) {
        return;
    }
    let listen = || {
        let at = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        at.set_nonblocking(true).unwrap();
        let address = format!("http://{}", at.local_addr().unwrap());
        (at, address)
    };
    let ((theirs, their_address), (mine, my_address)) = (listen(), listen());
    // Who was asked. Nobody answers, so Git is ended.
    let asked = |mut git: Command| {
        let mut git = git
            .args(["ls-remote", "http://127.0.0.1:9/x"])
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let start = Instant::now();
        loop {
            let who = [&theirs, &mine].map(|at| at.accept().is_ok());
            let ended = git.try_wait().unwrap().is_some();
            if who != [false; 2] || ended || start.elapsed() > Duration::from_secs(5) {
                let _ = git.kill();
                let _ = git.wait();
                return who;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    for key in [
        "http.proxy",
        "http.http://127.0.0.1:9/.proxy",
        "remote.o.proxy",
    ] {
        let f = Folder::new();
        f.set("remote.o.url", "http://127.0.0.1:9/x");
        f.set(key, &their_address);
        let mut plain = Command::new("git");
        plain
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .arg("-C")
            .arg(&f.app);
        if !key.starts_with("remote") {
            assert_eq!(asked(plain), [true, false], "{key}");
        }
        assert_eq!(asked(host_git_at(&f.app)), [false; 2], "{key}");
        f.person(&[("http.proxy", &my_address)]);
        // Theirs where it is in place of the folder's; refused where only Git could tell.
        let own = key == "http.proxy";
        assert_eq!(asked(host_git_at(&f.app)), [false, own], "{key}");
        PERSON.set(None);
    }
}

/// Git starts Git LFS to write and store files, and that connects by itself.
#[test]
fn git_does_not_start_git_lfs_with_a_setting_that_is_refused() {
    for refused in [false, true] {
        let f = Folder::new();
        f.attributes("*.bin filter=lfs\n");
        f.write("a.bin", "pointer\n");
        f.plain(&["add", "."]);
        f.plain(&["commit", "-qm", "one"]);
        f.plain(&["branch", "old"]);
        f.write("a.bin", "pointer two\n");
        f.plain(&["commit", "-qam", "two"]);
        f.plain(&["branch", "new"]);
        f.plain(&["reset", "-q", "--hard", "old"]);
        f.set("filter.lfs.clean", "git-lfs clean -- %f");
        f.set("filter.lfs.smudge", "git-lfs smudge -- %f");
        f.set("filter.lfs.required", "true");
        fs::create_dir(f.at("bin")).unwrap();
        let body = format!("#!/bin/sh\n{}\ncat\n", f.program("lfs"));
        f.script("bin/git-lfs", &body);
        if refused {
            f.set("http.extraHeader", "X-A: 1");
        }
        let path = std::env::var("PATH").unwrap();
        let path = format!("{}:{path}", f.at("bin").display());
        for args in [
            &["checkout-index", "-f", "a.bin"][..],
            &["worktree", "add", "-q", "../tree", "new"],
            &["merge", "--ff-only", "-q", "new"],
            &["reset", "-q", "--hard", "old"],
            &["read-tree", "-u", "--reset", "new"],
            &["add", "-A", "--"],
        ] {
            f.write("a.bin", &format!("{args:?}\n"));
            if args[0] == "merge" {
                f.plain(&[
                    "-c",
                    "filter.lfs.smudge=cat",
                    "reset",
                    "-q",
                    "--hard",
                    "old",
                ]);
            }
            let mut git = worktree_git(&f.app, args);
            let done = git.env("PATH", &path).output().unwrap();
            assert_eq!(f.ran().contains("lfs"), !refused, "{args:?}: {done:?}");
            assert_eq!(done.status.success(), !refused, "{args:?}: {done:?}");
        }
    }
}

/// To take a proxy of the folder back would also leave out the one of the person's environment.
#[test]
fn a_proxy_of_the_environment_is_not_left_out() {
    if !again_with(&[("http_proxy", "http://127.0.0.1:9")]) {
        return;
    }
    let f = Folder::new();
    let refused = || {
        let mut git = host_git_at(&f.app);
        let out = git.args(["ls-remote", "http://h.invalid/x"]).output();
        String::from_utf8_lossy(&out.unwrap().stderr).contains("not allowed")
    };
    assert!(!refused());
    f.set("http.proxy", "http://127.0.0.1:10");
    assert!(refused());
}

/// How Git LFS goes to the server of a `git://` address, which a file of the project can say too:
/// that one counts only where Git has none.
#[test]
fn git_lfs_is_always_told_how_to_reach_the_server_of_a_git_address() {
    let f = Folder::new();
    let told = || {
        let mut git = worktree_git(&f.app, &["config", "--get", "lfs.gitprotocol"]);
        String::from_utf8(git.output().unwrap().stdout).unwrap()
    };
    assert_eq!(told(), "https\n");
    f.set("lfs.gitprotocol", "http");
    assert_eq!(told(), "https\n");
    f.person(&[("lfs.gitprotocol", "http")]);
    assert_eq!(told(), "http\n");
    PERSON.set(None);
}

/// The person's wish to check signatures comes after the repository's, which cannot take it back.
#[test]
fn a_repository_does_not_take_back_the_check_of_signatures() {
    let f = Folder::new();
    let told = || {
        let ask = ["config", "--get", "merge.verifySignatures"];
        let out = worktree_git(&f.app, &ask).output().unwrap();
        String::from_utf8(out.stdout).unwrap()
    };
    f.set("merge.verifySignatures", "false");
    assert_eq!(told(), "false\n");
    f.person(&[("merge.verifySignatures", "true")]);
    assert_eq!(told(), "true\n");
    PERSON.set(None);
}
