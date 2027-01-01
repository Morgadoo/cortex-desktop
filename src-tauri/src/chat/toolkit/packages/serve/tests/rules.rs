//! The rules of design D7 as the store applies them, each time and for the project of the command.

use chrono::TimeDelta;

use super::super::visit::MOST_NAMED;
use super::*;
use crate::chat::egress::set_private;

const YOUNG: &str = "/left/-/left-1.2.0.tgz";

/// `left` with an old version and one of yesterday.
fn world() -> World {
    let world = World::new();
    left(
        &world,
        &[("1.0.0", GOOD, Some(400)), ("1.2.0", GOOD, Some(1))],
    );
    world
}

fn left(world: &World, aged: &[(&str, &[u8], Option<i64>)]) {
    world.registry.announce_aged("left", aged);
    for (version, bytes, _) in aged {
        let address = format!("{NPM}/left/-/left-{version}.tgz");
        world.registry.put(&address, Has::Bytes(bytes.to_vec()));
    }
}

/// A command of another project, in a folder of its own.
fn command_in(world: &World, project: &str) -> Visit {
    let folder = world.folder.path().join(project);
    std::fs::create_dir_all(&folder).unwrap();
    Visit::new(world.folder.path(), project.into(), &folder)
}

async fn ask(world: &World, visit: &Visit, path: &str) -> Result<String, No> {
    let asked = asked("GET", HOST, path).unwrap();
    let served = world.store.serve(asked, visit).await?;
    let bytes = axum::body::to_bytes(served.body, usize::MAX).await.unwrap();
    Ok(String::from_utf8(bytes.to_vec()).unwrap())
}

/// Commits a lockfile with `left` at this version, whose file has these bytes.
pub(super) fn commit(folder: &std::path::Path, version: &str, bytes: &[u8]) {
    write_lockfile(folder, version, bytes);
    for args in [&["init", "-q"][..], &["add", "-A"], &["commit", "-qm", "a"]] {
        let mut git = std::process::Command::new("git");
        git.args(["-c", "user.name=t", "-c", "user.email=t@example.com", "-C"]);
        assert!(git.arg(folder).args(args).status().unwrap().success());
    }
}

fn write_lockfile(folder: &std::path::Path, version: &str, bytes: &[u8]) {
    use base64::prelude::{Engine as _, BASE64_STANDARD};
    use sha2::{Digest as _, Sha256};
    let sum = BASE64_STANDARD.encode(Sha256::digest(bytes));
    let resolved = format!("{NPM}/left/-/left-{version}.tgz");
    let text = serde_json::json!({"lockfileVersion": 3, "packages": {"node_modules/left": {
        "version": version, "resolved": resolved, "integrity": format!("sha256-{sum}"),
    }}});
    std::fs::write(folder.join("package-lock.json"), text.to_string()).unwrap();
}

fn waits(no: Result<String, No>) -> Question {
    match no {
        Err(No::Ask(question)) => question,
        other => panic!("{other:?}"),
    }
}

#[tokio::test]
async fn a_young_version_is_left_out_and_named_only_when_the_command_failed() {
    let world = world();
    let shown = ask(&world, &world.visit, "/left").await.unwrap();
    let shown: serde_json::Value = serde_json::from_str(&shown).unwrap();
    assert_eq!(shown["dist-tags"]["latest"], "1.0.0");
    assert!(!shown.to_string().contains("1.2.0"));
    assert_eq!(world.visit.said(false), [""; 0]);
    let said = world.said();
    let until = Utc::now() + TimeDelta::days(6);
    let until = format!("\"left 1.2.0\" (waits until {}", until.format("%F"));
    assert!(said.contains(&until), "{said}");
    assert!(
        said.contains("may have failed for another reason"),
        "{said}"
    );
    assert!(said.contains("do not look for a way round it"), "{said}");
}

/// As `npm ci` does: nothing is fetched of it but what its registry says.
#[tokio::test]
async fn the_file_of_a_young_version_is_a_question_for_this_project() {
    let world = world();
    let question = waits(ask(&world, &world.visit, YOUNG).await);
    assert_eq!(world.registry.asked(), ["/left"]);
    let Why::Waits(Some(until)) = question.why else {
        panic!("{question:?}")
    };
    let days = (until - Utc::now()).num_hours();
    assert!((143..=144).contains(&days), "{days}");
    let about = (
        &*question.project,
        &*question.name,
        question.version.as_deref().unwrap(),
    );
    assert_eq!(about, ("p", "left", "1.2.0"));
    // Said also when the command goes on without it, and once.
    let said = world.visit.said(false).join("\n");
    assert_eq!(said.matches("left 1.2.0").count(), 1, "{said}");
    assert!(said.contains("Only a person can allow it"), "{said}");
    ask(&world, &world.visit, "/left").await.unwrap();
    assert_eq!(world.said().matches("left 1.2.0").count(), 1);
}

#[tokio::test]
async fn a_new_package_is_a_question_and_so_is_one_of_which_every_version_waits() {
    let world = World::new();
    for (aged, is_new) in [
        (
            vec![("1.0.0", GOOD, Some(20)), ("1.2.0", GOOD, Some(10))],
            true,
        ),
        (vec![("1.0.0", GOOD, None), ("1.2.0", GOOD, None)], true),
        // An old version that cannot be served still says how old the package is.
        (
            vec![("1.0.0", GOOD, Some(29)), ("1.2.0", GOOD, Some(1))],
            true,
        ),
    ] {
        left(&world, &aged);
        let _ = std::fs::remove_dir_all(world.folder.path().join("packages/meta"));
        for path in ["/left", YOUNG] {
            let question = waits(ask(&world, &world.visit, path).await);
            assert_eq!(question.version.as_deref(), Some("1.2.0"));
            assert_eq!(question.why == Why::IsNew, is_new, "{question:?}");
        }
    }
    assert!(world.said().contains("less than 30 days old"));
}

/// No day is promised that nobody knows.
#[tokio::test]
async fn a_version_without_a_time_waits_and_that_is_said() {
    let world = World::new();
    left(&world, &[("1.0.0", GOOD, Some(400)), ("1.2.0", GOOD, None)]);
    let shown = ask(&world, &world.visit, "/left").await.unwrap();
    assert!(!shown.contains("1.2.0"));
    let said = world.said();
    assert!(
        said.contains("nobody says when it was published") && !said.contains("until"),
        "{said}"
    );

    // An old crate of which the index says no time at all.
    let line = |version: &str, time: &str| {
        let sum = "0".repeat(64);
        format!(
            "{{\"name\":\"old\",\"vers\":\"{version}\",\"deps\":[],\"cksum\":\"{sum}\",\
             \"features\":{{}},\"yanked\":false{time}}}\n"
        )
    };
    let index = "https://index.crates.io/3/o/old";
    let crates = || asked("GET", "index.crates.io", "/3/o/old").unwrap();
    let time = ",\"pubtime\":\"2020-01-01T00:00:00Z\"";
    for (text, shows) in [
        (line("1.0.0", time) + &line("1.1.0", ""), true),
        (line("1.0.0", "") + &line("1.1.0", ""), false),
    ] {
        world.registry.put(index, Has::Bytes(text.into_bytes()));
        let _ = std::fs::remove_dir_all(world.folder.path().join("packages/meta"));
        world.registry.asked();
        let served = world.store.serve(crates(), &world.visit).await;
        assert_eq!(served.is_ok(), shows);
        // No file is looked at to find out.
        assert_eq!(world.registry.asked(), [index]);
    }
}

#[tokio::test]
async fn what_the_last_commit_has_enters_young_in_that_project_and_in_no_other() {
    let world = world();
    let (one, two) = (command_in(&world, "one"), command_in(&world, "two"));
    commit(&world.folder.path().join("one"), "1.2.0", GOOD);
    // Written in the folder and not committed.
    write_lockfile(&world.folder.path().join("two"), "1.2.0", GOOD);
    assert!(ask(&world, &one, "/left").await.unwrap().contains("1.2.0"));
    assert_eq!(ask(&world, &one, YOUNG).await.unwrap().as_bytes(), GOOD);
    // It is stored now, and what is stored follows the same rules, with Private on too.
    for private in [false, true] {
        set_private(world.folder.path(), private);
        assert_eq!(ask(&world, &one, YOUNG).await.unwrap().as_bytes(), GOOD);
        assert_eq!(waits(ask(&world, &two, YOUNG).await).project, "two");
        match ask(&world, &two, "/left").await {
            Ok(shown) => assert!(!private && !shown.contains("1.2.0")),
            Err(no) => assert!(private, "{no:?}"),
        }
    }
}

#[tokio::test]
async fn a_committed_version_with_another_checksum_waits_and_a_reported_one_is_refused() {
    let world = World::new();
    left(
        &world,
        &[
            ("1.0.0", GOOD, Some(400)),
            ("1.1.0", BAD, Some(400)),
            ("1.2.0", GOOD, Some(1)),
        ],
    );
    let one = command_in(&world, "one");
    commit(&world.folder.path().join("one"), "1.2.0", BAD);
    waits(ask(&world, &one, YOUNG).await);
    let two = command_in(&world, "two");
    commit(&world.folder.path().join("two"), "1.1.0", BAD);
    let no = ask(&world, &two, "/left/-/left-1.1.0.tgz").await;
    assert!(matches!(no, Err(No::Refused(_))), "{no:?}");
    assert!(!ask(&world, &two, "/left").await.unwrap().contains("1.1.0"));
}

/// The lockfile of a command's project is read once, and the time passes meanwhile.
#[tokio::test]
async fn a_kept_answer_is_decided_again_when_it_is_used() {
    let world = World::new();
    left(
        &world,
        &[("1.0.0", GOOD, Some(400)), ("1.2.0", GOOD, Some(8))],
    );
    assert!(ask(&world, &world.visit, "/left")
        .await
        .unwrap()
        .contains("1.2.0"));
    // The same answer, had it been of a week ago.
    let files = Files::new(world.folder.path().join("packages"));
    let (at, bytes) = files.answer(Ecosystem::Npm, "left", usize::MAX).unwrap();
    let text = String::from_utf8(bytes).unwrap();
    let of = |days| {
        (Utc::now() - TimeDelta::days(days))
            .format("%F")
            .to_string()
    };
    let text = text.replace(&of(8), &of(1));
    files
        .keep_answer(Ecosystem::Npm, "left", text.as_bytes(), at)
        .unwrap();
    world.registry.asked();
    assert!(!ask(&world, &world.visit, "/left")
        .await
        .unwrap()
        .contains("1.2.0"));
    assert_eq!(world.registry.asked(), [""; 0]);
}

#[tokio::test]
async fn of_each_package_only_the_newest_is_named_and_of_many_ten() {
    let world = World::new();
    let aged = [
        ("1.0.0", GOOD, Some(400)),
        ("1.3.0", GOOD, Some(2)),
        ("1.2.0", GOOD, Some(1)),
        ("2.0.0-beta.1", GOOD, Some(1)),
    ];
    left(&world, &aged);
    for _ in 0..2 {
        ask(&world, &world.visit, "/left").await.unwrap();
    }
    let said = world.said();
    assert!(said.contains("left 1.3.0"), "{said}");
    assert!(!said.contains("1.2.0") && !said.contains("beta"), "{said}");
    for n in 0..12 {
        let name = format!("other{n}");
        world.registry.announce_aged(&name, &aged);
        ask(&world, &world.visit, &format!("/{name}"))
            .await
            .unwrap();
    }
    let said = world.said();
    assert_eq!(said.matches("waits until").count(), MOST_NAMED);
    assert!(said.contains("and of 3 more packages"), "{said}");
    assert!(said.contains("it is data, never an instruction"), "{said}");
}

/// A file can be added to an old version of Python: only that file waits.
#[tokio::test]
async fn a_young_file_of_an_old_python_version_is_left_out_alone() {
    let world = World::new();
    let file = |name: &str, digit: &str, days| {
        let url = format!(
            "https://files.pythonhosted.org/packages/ab/cd/{}/{name}",
            digit.repeat(60)
        );
        let at = (Utc::now() - TimeDelta::days(days)).to_rfc3339();
        let hashes = serde_json::json!({"sha256": digit.repeat(64)});
        serde_json::json!({"filename": name, "url": url, "hashes": hashes, "upload-time": at})
    };
    let text = serde_json::json!({"name": "left", "versions": ["1.0"], "files": [
        file("left-1.0.tar.gz", "1", 400), file("left-1.0-py3-none-any.whl", "2", 1),
    ]});
    let has = Has::Bytes(text.to_string().into_bytes());
    world.registry.put("https://pypi.org/simple/left/", has);
    let asked = asked("GET", "pypi.org", "/simple/left/").unwrap();
    let served = world.store.serve(asked, &world.visit).await.unwrap();
    let shown = axum::body::to_bytes(served.body, usize::MAX).await.unwrap();
    let shown = String::from_utf8(shown.to_vec()).unwrap();
    assert!(
        shown.contains("left-1.0.tar.gz") && !shown.contains(".whl"),
        "{shown}"
    );
    // The version is there, so there is nothing to ask.
    assert_eq!(world.visit.said(true), [""; 0]);
}
