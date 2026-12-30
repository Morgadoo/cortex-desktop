//! The points as the person sees them, and deleting them.

use super::*;

fn numbers(here: &Here, chat: &str) -> Vec<(u32, Option<u32>, usize)> {
    let points = list(&here.data(), &here.folder(), chat).unwrap();
    points.iter().map(|p| (p.n, p.request, p.paths)).collect()
}

#[test]
fn a_chat_sees_its_own_points_the_newest_first() {
    let here = Here::new();
    assert_eq!(numbers(&here, "chat"), []);
    assert!(!here.data().join(ROOT).exists(), "looking makes nothing");
    here.write("a", "12345");
    here.command("chat", 1, || here.write("a", "changed"));
    here.command("other", 1, || here.write("b", "theirs"));
    here.command("chat", 2, || {
        here.write("a", "again");
        here.write("c", "new");
    });
    assert_eq!(numbers(&here, "chat"), [(3, Some(2), 2), (1, Some(1), 1)]);
    let first = &list(&here.data(), &here.folder(), "chat").unwrap()[1];
    assert_eq!((first.bytes, first.unseen), (5, false));
    here.back("chat", 3);
    assert_eq!(numbers(&here, "chat")[0].1, None, "going back is one too");
}

/// The empty `.git` that an isolated command finds is not the person's, and a repository is.
#[test]
fn an_empty_git_folder_is_no_change() {
    let here = Here::new();
    here.command("chat", 1, || {
        std::fs::create_dir(here.path(".git")).unwrap();
        here.write("a", "new");
    });
    assert_eq!(numbers(&here, "chat"), [(1, Some(1), 1)]);
    here.command("chat", 2, || {
        std::fs::remove_dir(here.path(".git")).unwrap()
    });
    assert_eq!(numbers(&here, "chat").len(), 1, "nothing changed");
    here.command("chat", 3, || {
        here.write(".git/HEAD", "ref: refs/heads/main")
    });
    assert!(here.sure("chat", 2).contains(Path::new(".git/HEAD")));
}

/// Without a point in the middle, what it changed is no longer explained: it is not picked.
#[test]
fn a_deleted_point_is_not_guessed() {
    let here = Here::new();
    here.write("a", "one");
    here.command("chat", 1, || here.write("a", "two"));
    here.command("chat", 2, || here.write("a", "three"));
    let folder = here.folder();
    delete(&here.data(), &folder, "other", 2).unwrap();
    assert_eq!(here.records().len(), 2, "another chat's stay");
    delete(&here.data(), &folder, "chat", 2).unwrap();
    assert_eq!(numbers(&here, "chat"), [(1, Some(1), 1)]);
    assert!(here.sure("chat", 1).is_empty());
    assert_eq!(
        here.text("a").unwrap(),
        "three",
        "the folder stays as it is"
    );
    delete(&here.data(), &folder, "chat", 1).unwrap();
    assert_eq!(total(&here.data()).unwrap().points, 0);
    assert!(here.copies().is_empty());
}

#[test]
fn deleting_all_leaves_those_of_a_chat_that_works() {
    let here = Here::new();
    here.write("a", "one");
    here.command("chat", 1, || here.write("a", "two"));
    let working = here.request("busy", 1);
    working.before_command(&here.folder()).unwrap();
    let all = total(&here.data()).unwrap();
    assert!(all.points == 2 && all.bytes > 0, "{all:?}");
    delete_all(&here.data(), &|chat| chat == "busy");
    assert_eq!(total(&here.data()).unwrap().points, 1);
    here.write("a", "three");
    working.end();
    here.back("busy", 2);
    assert_eq!(here.text("a").unwrap(), "two");
    delete_all(&here.data(), &|_| false);
    let none = FolderPointsTotal {
        points: 0,
        bytes: 0,
    };
    assert_eq!(total(&here.data()).unwrap(), none);
}
