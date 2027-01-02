//! Where the card of a push says that it goes, and what the yes to it covers (change
//! `push-card-says-where`). Each row is a whole turn in a repository with remotes on disk.

use super::*;

/// A chat in a Code folder with two bare repositories beside it, of which `origin` is the first.
struct Remotes {
    s: Setup,
    main: String,
    other: String,
}

fn remotes() -> Remotes {
    let s = setup(Folder);
    let root = s.base.path().canonicalize().unwrap();
    let bare = |name: &str| {
        let at = root.join(name).to_str().unwrap().to_string();
        git(&root, &["init", "-q", "--bare", &at]);
        at
    };
    let (main, other) = (bare("main.git"), bare("other.git"));
    git(&s.folder, &["remote", "add", "origin", &main]);
    Remotes { s, main, other }
}

impl Remotes {
    fn set(&self, key: &str, value: &str) {
        git(&self.s.folder, &["config", "--add", key, value]);
    }

    /// What the card of `line` says of where it goes; the person declines it.
    async fn says(&self, line: &str) -> Value {
        self.s.answer(ApprovalDecision::Deny);
        let cards = self.s.cards();
        self.s.command(RUN, line, true).await;
        assert_eq!(self.s.cards(), cards + 1, "{line}");
        self.s.host.shown.lock().unwrap().last().unwrap()["pushes"].clone()
    }

    /// The branches that either remote has.
    fn sent(&self) -> String {
        let of = |at: &String| git(Path::new(at), &["--git-dir=.", "for-each-ref"]);
        of(&self.main) + &of(&self.other)
    }
}

#[tokio::test]
async fn the_card_of_a_push_names_every_address_git_would_use() {
    let r = remotes();
    let (main, other) = (r.main.as_str(), r.other.as_str());
    assert_eq!(r.says("git push origin work").await, json!([main]));
    let line = "git add -A && git commit -m x && git push -u origin work";
    assert_eq!(r.says(line).await, json!([main]));
    assert_eq!(r.says("git status").await, Value::Null);

    // Git reads from one address and pushes to another.
    let instead = format!("url.{other}.pushInsteadOf");
    r.set(&instead, main);
    assert_eq!(r.says("git push origin work").await, json!([other]));
    git(&r.s.folder, &["config", "--unset", &instead]);
    let instead = format!("url.{other}.insteadOf");
    r.set(&instead, main);
    assert_eq!(r.says("git push origin work").await, json!([other]));
    git(&r.s.folder, &["config", "--unset", &instead]);

    r.set("remote.origin.pushurl", other);
    assert_eq!(r.says("git push").await, json!([other]));
    r.set("remote.origin.pushurl", main);
    assert_eq!(r.says("git push").await, json!([other, main]));
    git(
        &r.s.folder,
        &["config", "--unset-all", "remote.origin.pushurl"],
    );

    // The remote of the branch, where the command names none.
    git(&r.s.folder, &["remote", "add", "fork", other]);
    r.set("branch.work.pushRemote", "fork");
    assert_eq!(r.says("git push").await, json!([other]));
    assert_eq!(r.says("git push origin").await, json!([main]));
    assert_eq!(r.sent(), "");
}

#[tokio::test]
async fn the_card_names_no_address_where_it_is_not_certain() {
    let r = remotes();
    for line in [
        "cd . && git push origin work",
        "git push origin work; true",
        "git push nowhere work",
        "git push origin && git push origin",
        "gh pr create",
    ] {
        assert_eq!(r.says(line).await, json!([]), "{line}");
    }
    // A group of remotes is taken before the remote. The app's own sentence about `origin` is
    // not for a card, least of all for another remote.
    git(&r.s.folder, &["remote", "add", "fork", &r.other]);
    r.set("remotes.fork", "origin");
    assert_eq!(r.says("git push fork work").await, json!([]));
    let card = r.s.host.shown.lock().unwrap().last().unwrap().to_string();
    assert!(!card.contains("remotes."), "{card}");
    assert_eq!(r.says("git push origin work").await, json!([r.main]));
    r.set("remote.origin.vcs", "own");
    assert_eq!(r.says("git push origin work").await, json!([]));
}

#[tokio::test]
async fn submodules_that_go_too_make_it_uncertain() {
    let r = remotes();
    let folder = &r.s.folder;
    let library = r.s.base.path().canonicalize().unwrap().join("library");
    std::fs::create_dir(&library).unwrap();
    git(&library, &["init", "-q", "-b", "main"]);
    git(&library, &["commit", "-q", "--allow-empty", "-m", "first"]);
    let add = ["-c", "protocol.file.allow=always", "submodule", "add", "-q"];
    git(
        folder,
        &[&add[..], &[library.to_str().unwrap(), "lib"]].concat(),
    );
    git(folder, &["commit", "-qm", "Add lib"]);
    assert_eq!(r.says("git push origin work").await, json!([r.main]));
    for (key, value, known) in [
        ("push.recurseSubmodules", "on-demand", false),
        ("push.recurseSubmodules", "check", true),
        ("push.recurseSubmodules", "only", false),
        ("push.recurseSubmodules", "no", true),
        ("submodule.recurse", "true", false),
    ] {
        git(folder, &["config", key, value]);
        let to = if known { json!([r.main]) } else { json!([]) };
        let said = r.says("git push origin work").await;
        assert_eq!(said, to, "{key}={value}");
    }
}

#[tokio::test]
async fn an_isolated_push_says_that_cortex_cannot_tell() {
    if !sandbox_here() {
        return;
    }
    let r = remotes();
    r.s.command(RUN, "git push origin work", false).await;
    let shown = r.s.host.shown.lock().unwrap();
    assert_eq!(shown.last().unwrap()["pushes"], json!([]));
}

/// The card, the line of a host without one and the activity log.
#[tokio::test]
async fn no_password_of_an_address_is_said_or_kept() {
    let mut r = remotes();
    let chat = r.s.asked.conversation_id.clone();
    let host = Arc::get_mut(&mut r.s.host).unwrap();
    host.audit_approvals_for = Some(chat);
    let url = "https://me:hunter2@h.invalid/x.git?key=hunter2";
    r.set("remote.origin.pushurl", url);
    let said = r.says("git push origin work").await;
    assert_eq!(said, json!(["https://h.invalid/x.git?…"]));
    let reason = r.s.last_reason();
    assert!(
        reason.contains("it pushes to https://h.invalid/x.git?…"),
        "{reason}"
    );
    let log = crate::chat::audit::entries(r.s.host.dir.path(), None);
    let log = serde_json::to_string(&log).unwrap();
    assert!(log.contains("https://h.invalid/x.git?…"), "{log}");
    for text in [&said.to_string(), &reason, &log] {
        assert!(!text.contains("hunter2"), "{text}");
    }
}

#[tokio::test]
async fn a_yes_is_for_the_addresses_of_the_card() {
    let line = "git push origin work";
    let r = remotes();
    r.s.answer(ApprovalDecision::Once);
    let said = r.s.command(RUN, line, true).await;
    assert!(r.sent().contains("refs/heads/work"), "{said}");

    // Another address, and settings that can no longer be read.
    for broken in [false, true] {
        let r = remotes();
        r.s.answer(ApprovalDecision::Once);
        let (folder, other) = (r.s.folder.clone(), r.other.clone());
        *r.s.host.meanwhile.lock().unwrap() = Some(Box::new(move |_: &TestHost| {
            if broken {
                std::fs::write(folder.join(".git/config"), "[broken\n").unwrap();
            } else {
                git(&folder, &["remote", "set-url", "origin", &other]);
            }
        }));
        let said = r.s.command(RUN, line, true).await;
        assert!(said.contains("where it pushes to changed"), "{said}");
        assert_eq!(r.sent(), "");
        if !broken {
            assert_eq!(r.says(line).await, json!([r.other]));
        }
    }

    // Where the card could not tell, the yes was for that.
    let r = remotes();
    r.s.answer(ApprovalDecision::Once);
    let said = r.s.command(RUN, "git push origin work; true", true).await;
    assert!(r.sent().contains("refs/heads/work"), "{said}");
}
