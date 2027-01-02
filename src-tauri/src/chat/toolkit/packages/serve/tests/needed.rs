//! What a failed command seems to need of what it was not shown (design D17). The files of its
//! project and what it printed can come from anyone.

use std::cell::Cell;
use std::fs;
use std::path::Path;
use std::rc::Rc;
use std::time::Instant;

use super::super::needed::LeftOut;
use super::*;
use crate::support::folder::testing::before_opening;

const FITS_NONE: &str = "none that fits among the versions that were shown";

/// `left` with an old version and three of yesterday, and the folder of a project beside what the
/// store keeps.
async fn world() -> (World, PathBuf) {
    let world = World::new();
    let aged = [
        ("1.0.0", GOOD, Some(400)),
        ("1.2.0", GOOD, Some(1)),
        ("1.2.5", GOOD, Some(1)),
        ("2.0.0", GOOD, Some(1)),
    ];
    world.registry.announce_aged("left", &aged);
    let project = world.folder.path().join("project");
    fs::create_dir(&project).unwrap();
    let world = World {
        visit: Visit::new(world.folder.path(), "p".into(), &project),
        ..world
    };
    world.get("/left").await.unwrap();
    (world, project)
}

fn said(world: &World, output: &str) -> String {
    let needed = world.visit.needed(output);
    world.visit.said(Some(&needed)).join("\n")
}

fn asks_for(range: &str) -> String {
    serde_json::json!({"dependencies": {"left": range}}).to_string()
}

#[tokio::test]
async fn the_version_that_the_project_asks_for_is_named_and_not_the_newest() {
    for (range, named) in [
        ("~1.2", Some("left 1.2.5")),
        ("1.2.0", Some("left 1.2.0")),
        (">1", Some("left 2.0.0")),
        // One that was shown fits, or none that waits does.
        ("^1", None),
        ("*", None),
        ("^9", None),
        // Not understood.
        ("latest", None),
    ] {
        let (world, project) = world().await;
        fs::write(project.join("package.json"), asks_for(range)).unwrap();
        let said = said(&world, "");
        assert_eq!(said.contains(FITS_NONE), named.is_some(), "{range}: {said}");
        let named = named.unwrap_or("left 2.0.0");
        assert!(said.contains(&format!("\"{named}\"")), "{range}: {said}");
        assert_eq!(said.matches("waits until").count(), 1, "{range}: {said}");
        // Never more than Cortex knows.
        assert!(
            said.contains("may have failed for another reason"),
            "{said}"
        );
        assert!(!said.contains("no other version"), "{said}");
    }
}

#[tokio::test]
async fn what_a_young_package_that_was_shown_wants_counts() {
    let entry = |version: &str, range: &str| {
        serde_json::json!({"name": "up", "version": version, "dependencies": {"left": range},
            "dist": {"tarball": format!("{NPM}/up/-/up-{version}.tgz"), "shasum": "0".repeat(40)}})
    };
    for (days, counts) in [(10, true), (60, false)] {
        let (world, _) = world().await;
        let at = |days| (Utc::now() - chrono::TimeDelta::days(days)).to_rfc3339();
        let whole = serde_json::json!({"name": "up", "dist-tags": {"latest": "1.1.0"},
            "versions": {"1.0.0": entry("1.0.0", "^1"), "1.1.0": entry("1.1.0", "^1.2")},
            "time": {"1.0.0": at(400), "1.1.0": at(days)}});
        let has = Has::Bytes(whole.to_string().into_bytes());
        world.registry.put(&format!("{NPM}/up"), has);
        world.get("/up").await.unwrap();
        let said = said(&world, "");
        assert_eq!(said.contains(FITS_NONE), counts, "{days}: {said}");
        assert_eq!(said.contains("\"left 1.2.5\""), counts, "{days}: {said}");
    }
}

/// Text of a package can be in it: it only chooses among what this command was not shown.
#[tokio::test]
async fn what_a_tool_printed_names_nothing_that_was_not_left_out() {
    let of = |asked: &str| format!("npm error notarget No matching version found for {asked}.\n");
    let (first, _) = world().await;
    let without = said(&first, "");
    for asked in [
        "other@^1",
        "left@^9",
        "left@3.0.0",
        "left@1.0.0",
        "@s/left@^1.2",
        "left",
    ] {
        let said = said(&first, &of(asked));
        assert_eq!(said, without, "{asked}");
    }
    for (asked, named) in [
        ("left@~1.2", "left 1.2.5"),
        ("left@run-this-now", "left 2.0.0"),
    ] {
        let said = said(&first, &of(asked));
        assert!(said.contains(FITS_NONE) && said.contains(named), "{said}");
        assert!(!said.contains("run-this"), "{said}");
    }
    // Names with control and direction characters, in what it printed and in the project.
    let (world, project) = world().await;
    let odd = "left\u{202e}\u{7}\u{1b}[31m";
    let text = serde_json::json!({"dependencies": {(odd): "^1.2", "left": "\u{202e}^1.2"}});
    fs::write(project.join("package.json"), text.to_string()).unwrap();
    let output = of(&format!("{odd}@^1.2")) + &of("left@\u{202e}1");
    let said = said(&world, &output);
    let plain = |c: char| c == '\n' || c == ' ' || c.is_ascii_graphic();
    assert!(
        said.contains("left 2.0.0") && said.chars().all(plain),
        "{said:?}"
    );
}

/// What a file of the project cannot do: be read through a link, hold up the command, or end it.
#[cfg(unix)]
#[tokio::test]
async fn a_file_that_is_no_plain_file_of_the_project_counts_for_nothing() {
    use std::os::unix::fs::symlink;
    type Make = fn(&Path, &Path);
    let cases: [(&str, Make); 7] = [
        ("a link out", |project, outside| {
            symlink(outside.join("package.json"), project.join("package.json")).unwrap()
        }),
        ("a folder that is a link", |project, outside| {
            symlink(outside, project.join("inside")).unwrap()
        }),
        ("a device", |project, _| {
            symlink("/dev/zero", project.join("package.json")).unwrap()
        }),
        ("a pipe", |project, _| {
            let mut made = std::process::Command::new("mkfifo");
            let made = made.arg(project.join("package.json")).status();
            assert!(made.unwrap().success());
        }),
        ("bytes that are no text", |project, _| {
            let text = [asks_for("^1.2").as_bytes(), b"\xff"].concat();
            fs::write(project.join("package.json"), text).unwrap();
            fs::write(project.join("requirements.txt"), b"left>=1.2\n\xff").unwrap();
        }),
        ("one that is too large", |project, _| {
            let text = asks_for("^1.2") + &" ".repeat(cortex_packages::manifest::LARGEST);
            fs::write(project.join("package.json"), text).unwrap();
        }),
        ("a folder with the name", |project, _| {
            fs::create_dir(project.join("package.json")).unwrap()
        }),
    ];
    for (name, make) in cases {
        let (world, project) = world().await;
        let outside = world.folder.path().join("outside");
        fs::create_dir(&outside).unwrap();
        fs::write(outside.join("package.json"), asks_for("^1.2")).unwrap();
        make(&project, &outside);
        let begun = Instant::now();
        let said = said(&world, "");
        assert!(!said.contains(FITS_NONE), "{name}: {said}");
        assert!(begun.elapsed() < Duration::from_secs(20), "{name}");
    }
}

/// Between the look at a file and its reading it becomes a link out of the project, or another.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn a_file_that_changes_while_it_is_read_is_the_one_there_or_none() {
    for (is_link, counts) in [(true, false), (false, true)] {
        let (world, project) = world().await;
        let (outside, file) = (
            world.folder.path().join("out"),
            project.join("package.json"),
        );
        fs::write(&outside, asks_for("^1.2")).unwrap();
        fs::write(&file, asks_for("^1")).unwrap();
        let (path, changed) = (file.clone(), Rc::new(Cell::new(false)));
        let seen = changed.clone();
        let _changing = before_opening(move |opened| {
            if opened == path && !seen.replace(true) {
                fs::remove_file(&path).unwrap();
                match is_link {
                    true => std::os::unix::fs::symlink(&outside, &path).unwrap(),
                    false => fs::write(&path, asks_for("^1.2")).unwrap(),
                }
            }
        });
        let said = said(&world, "");
        assert!(changed.get());
        assert_eq!(said.contains(FITS_NONE), counts, "{said}");
    }
}

#[tokio::test]
async fn the_project_is_read_only_for_a_failed_command_that_was_not_shown_something() {
    let opened = Rc::new(Cell::new(0));
    let count = opened.clone();
    let _counting = before_opening(move |_| count.set(count.get() + 1));
    // It asked for nothing, and then for a package that is shown whole.
    opened.set(0);
    let world = World::new();
    assert_eq!(world.visit.needed("found for left@^9"), []);
    assert_eq!(opened.get(), 0);
    world.registry.announce("whole", &[("1.0.0", GOOD)]);
    world.get("/whole").await.unwrap();
    opened.set(0);
    assert_eq!(world.visit.needed("found for whole@^9"), []);
    assert_eq!(opened.get(), 0);
    // What is left out is told of only when the command failed.
    let (world, project) = super::needed::world().await;
    fs::write(project.join("package.json"), asks_for("^1.2")).unwrap();
    opened.set(0);
    assert_eq!(world.visit.said(None), [""; 0]);
    assert_eq!(opened.get(), 0);
    assert_eq!(world.visit.needed("").len(), 1);
    assert!(opened.get() > 0);
}

/// As `npm ci` does, a tool can ask for the file of one version while the project asks for another.
#[tokio::test]
async fn the_version_that_a_tool_asked_for_is_named_beside_the_one_that_fits_and_each_once() {
    let (world, project) = world().await;
    let text = serde_json::json!({"dependencies": {"left": "~1.2"},
        "devDependencies": {"left": "1.2.5"}});
    fs::write(project.join("package.json"), text.to_string()).unwrap();
    for version in ["1.2.0", "1.2.5"] {
        let file = format!("/left/-/left-{version}.tgz");
        assert!(matches!(world.get(&file).await, Err(No::Ask(_))));
    }
    let said = said(&world, "");
    for version in ["1.2.0", "1.2.5"] {
        let named = format!("\"left {version}\"");
        assert_eq!(said.matches(&named).count(), 1, "{said}");
    }
    assert!(!said.contains("left 2.0.0"), "{said}");
}

/// The same line counts when the file is text, and not when it is not.
#[test]
fn a_requirements_file_counts_only_when_it_is_text() {
    for (end, counts) in [(&b""[..], 1), (b"\xff", 0)] {
        let project = tempfile::tempdir().unwrap();
        let text = [&b"one>=1\n"[..], end].concat();
        fs::write(project.path().join("requirements.txt"), text).unwrap();
        let mut left = left_out("one", 1, 1);
        left.newest.ecosystem = Ecosystem::PyPi;
        let needed = super::super::needed::needed(&[Arc::new(left)], vec![], project.path(), "");
        assert_eq!(needed.len(), counts, "{end:?}");
    }
}

fn left_out(name: &str, waiting: usize, shown: usize) -> LeftOut {
    LeftOut {
        newest: Question {
            project: "p".into(),
            ecosystem: Ecosystem::Npm,
            name: name.into(),
            version: Some(format!("1.0.{waiting}")),
            why: Why::IsNew,
        },
        waiting: (0..waiting)
            .map(|n| (format!("1.0.{n}"), Why::IsNew))
            .collect(),
        shown: (0..shown).map(|n| format!("0.1.{n}")).collect(),
    }
}

/// The versions of very many packages are not all kept, and then the tool's word still counts.
#[tokio::test]
async fn past_the_room_for_versions_only_the_name_is_kept() {
    let world = World::new();
    for name in ["one", "two"] {
        world.visit.leave(left_out(name, 2, 210_000));
    }
    let output = "found for one@1.0.0\nfound for two@1.0.0\n";
    let needed = world.visit.needed(output);
    let named = needed
        .iter()
        .map(|q| (&*q.name, q.version.as_deref().unwrap()));
    // Of the second which version fits is not known: the newest stands for it.
    assert_eq!(
        named.collect::<Vec<_>>(),
        [("one", "1.0.0"), ("two", "1.0.2")]
    );
    assert_eq!(world.visit.needed(""), []);
}

#[test]
fn past_its_time_nothing_is_claimed() {
    let left = left_out("one", 3, 1);
    let ranges = vec![
        ("^1".to_owned(), false),
        ("not understood".to_owned(), true),
    ];
    let soon = Instant::now() + Duration::from_secs(60);
    assert_eq!(left.needed(&ranges, soon).len(), 2);
    assert_eq!(left.needed(&ranges, Instant::now()), []);
}

/// pip takes an early version where there is no other, and uv does not: it is better to name one too
/// many.
#[test]
fn an_early_version_of_python_that_was_shown_does_not_hide_what_waits() {
    let mut left = left_out("one", 1, 0);
    left.newest.ecosystem = Ecosystem::PyPi;
    let soon = Instant::now() + Duration::from_secs(60);
    for (shown, range, named) in [
        ("1.0rc1", ">=0.9", 1),
        ("1.0rc1", ">=1.0rc1", 0),
        ("0.9", ">=0.9", 0),
    ] {
        left.shown = vec![shown.to_owned()];
        let needed = left.needed(&vec![(range.to_owned(), false)], soon);
        assert_eq!(needed.len(), named, "{shown} {range}");
    }
}
