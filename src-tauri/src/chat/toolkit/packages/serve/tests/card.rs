//! What the card of a failed command lists, and what a yes to it keeps (design D17).

use super::super::super::kept::STATE;
use super::super::super::question::{Question, Why};
use super::super::super::stand_in::switch;
use super::super::card::{Card, MOST_FILES, MOST_LISTED};
use super::*;
use serde_json::json;

const WAITING: &str = "/left/-/left-1.2.0.tgz";

/// 1.2.0 of `left` is of yesterday.
fn world() -> World {
    let world = World::new();
    announce(&world, "left", GOOD);
    world
}

fn announce(world: &World, name: &str, bytes: &[u8]) {
    let aged = [("1.0.0", GOOD, Some(400)), ("1.2.0", bytes, Some(1))];
    world.registry.announce_aged(name, &aged);
    for (version, bytes, _) in aged {
        let address = format!("{NPM}/{name}/-/{name}-{version}.tgz");
        world.registry.put(&address, Has::Bytes(bytes.to_vec()));
    }
}

/// The card after a tool asked for 1.2.0 of each of `names`.
async fn card(world: &World, names: &[String]) -> Option<Card> {
    for name in names {
        let _ = world.get(&format!("/{name}/-/{name}-1.2.0.tgz")).await;
    }
    world
        .store
        .card(&world.visit, world.visit.questions(&[]))
        .await
}

async fn card_of_left(world: &World) -> Card {
    card(world, &["left".into()]).await.unwrap()
}

fn keep(world: &World, card: &Card) -> Vec<String> {
    world.store.keep(world.folder.path(), card).unwrap()
}

fn choices(world: &World) -> usize {
    STATE.load(world.folder.path()).choices.len()
}

#[tokio::test]
async fn a_yes_lets_in_what_the_card_showed_and_the_next_try_gets_it() {
    let world = world();
    let card = card_of_left(&world).await;
    let shown = card.shown();
    let one = &shown["packages"][0];
    assert_eq!(shown["packages"].as_array().unwrap().len(), 1);
    assert_eq!(
        (&one["name"], &one["version"]),
        (&json!("left"), &json!("1.2.0"))
    );
    assert_eq!(
        (&one["why"], &one["ecosystem"]),
        (&json!("waits"), &json!("npm"))
    );
    assert!(one["until"].is_string() && one["checksums"][0].is_string());
    assert_eq!(shown["more"], 0);
    // Until the yes nothing is kept and nothing enters.
    assert_eq!(choices(&world), 0);
    assert!(matches!(world.get(WAITING).await, Err(No::Ask(_))));
    assert_eq!(keep(&world, &card), ["left 1.2.0"]);
    assert_eq!(world.get(WAITING).await.unwrap(), GOOD);
    // What a project has is on no card, and a yes given twice is one.
    assert!(super::card::card(&world, &["left".into()]).await.is_none());
    keep(&world, &card);
    assert_eq!(choices(&world), 1);
}

#[tokio::test]
async fn the_time_that_is_kept_is_of_the_yes() {
    let world = world();
    let card = card_of_left(&world).await;
    let before = Utc::now();
    keep(&world, &card);
    assert!(STATE.load(world.folder.path()).choices[0].at >= before);
}

/// The registry has other bytes by the time of the yes: that is for those of the card.
#[tokio::test]
async fn a_yes_is_not_for_the_bytes_that_came_while_the_card_was_open() {
    let world = world();
    let card = card_of_left(&world).await;
    announce(&world, "left", BAD);
    world.forget_answers();
    keep(&world, &card);
    assert!(matches!(world.get(WAITING).await, Err(No::Ask(_))));
}

#[tokio::test]
async fn what_is_reported_is_on_no_card_and_a_yes_does_not_keep_it() {
    let world = world();
    let card = card_of_left(&world).await;
    let reports = "nleft\tM|MAL-2026-1|=1.2.0\n";
    let later = world.registry.store(world.folder.path(), reports);
    assert_eq!(later.keep(world.folder.path(), &card).unwrap(), [""; 0]);
    assert_eq!(choices(&world), 0);
    let questions = world.visit.questions(&[]);
    assert_eq!(questions.len(), 1);
    assert!(later.card(&world.visit, questions).await.is_none());
}

/// Another project was given this version, and now its registry announces other bytes.
#[tokio::test]
async fn what_changed_is_on_no_card_and_a_yes_does_not_keep_it() {
    let world = world();
    let before = card_of_left(&world).await;
    let other = World {
        visit: Visit::new(world.folder.path(), "q".into(), world.folder.path()),
        ..world
    };
    let card = card_of_left(&other).await;
    keep(&other, &card);
    other.get(WAITING).await.unwrap();
    announce(&other, "left", BAD);
    other.forget_answers();
    let world = World {
        visit: Visit::new(other.folder.path(), "r".into(), other.folder.path()),
        ..other
    };
    // Asked about, and refused by the time of the card.
    assert!(super::card::card(&world, &["left".into()]).await.is_none());
    assert_eq!(world.visit.questions(&[]).len(), 1);
    // One that was made before is for the bytes that it showed, which are still here.
    assert_eq!(keep(&world, &before), ["left 1.2.0"]);
}

#[tokio::test]
async fn once_the_switch_was_touched_a_yes_keeps_nothing() {
    let world = world();
    let at = world.folder.path();
    let card = card_of_left(&world).await;
    switch(at, false);
    assert_eq!(keep(&world, &card), [""; 0]);
    // Nor is there a card for a command that was still running then.
    assert!(super::card::card(&world, &[]).await.is_none());
    // Also when it is on again.
    switch(at, true);
    assert_eq!(keep(&world, &card), [""; 0]);
    assert_eq!(choices(&world), 0);
    let card = card_of_left(&world).await;
    assert_eq!(keep(&world, &card), ["left 1.2.0"]);
}

#[tokio::test]
async fn a_yes_that_cannot_be_kept_is_said_to_be_none() {
    let world = world();
    let card = card_of_left(&world).await;
    let path = STATE.path(world.folder.path());
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, "{ damaged").unwrap();
    assert!(world.store.keep(world.folder.path(), &card).is_err());
    assert!(matches!(world.get(WAITING).await, Err(No::Ask(_))));
}

#[tokio::test]
async fn twenty_are_listed_and_a_yes_does_not_let_in_the_others() {
    let world = world();
    let names: Vec<String> = (0..MOST_LISTED + 3).map(|n| format!("p{n}")).collect();
    names.iter().for_each(|name| announce(&world, name, GOOD));
    let card = card(&world, &names).await.unwrap();
    let shown = card.shown();
    let listed = shown["packages"].as_array().unwrap();
    assert_eq!((listed.len(), &shown["more"]), (MOST_LISTED, &json!(3)));
    assert_eq!(keep(&world, &card).len(), MOST_LISTED);
    let last = names.last().unwrap();
    let got = world.get(&format!("/{last}/-/{last}-1.2.0.tgz")).await;
    assert!(matches!(got, Err(No::Ask(_))));
}

/// The card showed bytes that are not those which the version turned out to have the first time.
#[tokio::test]
async fn a_yes_is_not_kept_once_the_store_has_other_bytes() {
    let world = world();
    announce(&world, "left", BAD);
    let card = card_of_left(&world).await;
    announce(&world, "left", GOOD);
    world.forget_answers();
    let other = World {
        visit: Visit::new(world.folder.path(), "q".into(), world.folder.path()),
        ..world
    };
    let of_other = card_of_left(&other).await;
    keep(&other, &of_other);
    assert_eq!(other.get(WAITING).await.unwrap(), GOOD);
    assert_eq!(keep(&other, &card), [""; 0]);
    assert_eq!(choices(&other), 1);
}

/// What is needed and what a tool asked for can be the same version, each with its own words.
#[tokio::test]
async fn a_version_is_listed_once() {
    let world = world();
    let _ = world.get(WAITING).await;
    let mut needed = world.visit.questions(&[]).remove(0);
    needed.why = Why::Waits(None);
    let questions = world.visit.questions(&[needed]);
    assert_eq!(questions.len(), 2);
    let card = world.store.card(&world.visit, questions).await.unwrap();
    assert_eq!(card.shown()["packages"].as_array().unwrap().len(), 1);
}

/// Two commands asked for the same: each has its card, and a yes to one is no yes to the other's.
#[tokio::test]
async fn a_card_is_for_the_project_of_its_command() {
    let world = world();
    let card = card_of_left(&world).await;
    keep(&world, &card);
    let world = World {
        visit: Visit::new(world.folder.path(), "q".into(), world.folder.path()),
        ..world
    };
    assert!(matches!(world.get(WAITING).await, Err(No::Ask(_))));
    assert!(super::card::card(&world, &["left".into()]).await.is_some());
}

#[tokio::test]
async fn a_new_package_says_when_it_was_first_published_and_what_it_needs_comes_first() {
    let world = world();
    world
        .registry
        .announce_aged("young", &[("1.2.0", GOOD, Some(12))]);
    world
        .registry
        .announce_aged("ageless", &[("1.2.0", GOOD, None)]);
    world.get("/left").await.unwrap();
    for name in ["young", "ageless"] {
        let _ = world.get(&format!("/{name}/-/{name}-1.2.0.tgz")).await;
    }
    let needed = Question {
        project: "p".into(),
        ecosystem: Ecosystem::Npm,
        name: "left".into(),
        version: Some("1.2.0".into()),
        why: Why::Waits(None),
    };
    let questions = world.visit.questions(&[needed]);
    let card = world.store.card(&world.visit, questions).await.unwrap();
    let shown = card.shown();
    let of = |n: usize| &shown["packages"][n];
    assert_eq!(of(0)["name"], "left");
    assert_eq!(
        (&of(1)["name"], &of(1)["why"]),
        (&json!("young"), &json!("isNew"))
    );
    assert!(of(1)["firstPublished"].is_string() && of(1)["until"].is_null());
    assert_eq!(
        (&of(2)["name"], &of(2)["why"]),
        (&json!("ageless"), &json!("isNew"))
    );
    assert!(of(2)["firstPublished"].is_null());
}

#[tokio::test]
async fn a_folder_cannot_turn_the_card_round_nor_hide_a_part_of_its_name() {
    let world = world();
    let folder = world.folder.path().join("a\u{202e}b\u{200b}c\u{200f}\nd");
    std::fs::create_dir(&folder).unwrap();
    let world = World {
        visit: Visit::new(world.folder.path(), "p".into(), &folder),
        ..world
    };
    let shown = card_of_left(&world).await.shown();
    let written = "a[U+202E]b[U+200B]c[U+200F][U+000A]d";
    assert_eq!(shown["project"], written);
    assert!(shown["folder"].as_str().unwrap().ends_with(written));
}

/// 1.2.0 of `left` is in the store, as project `q` was given it, and project `p` is not.
async fn stored() -> World {
    let world = world();
    let q = World {
        visit: Visit::new(world.folder.path(), "q".into(), world.folder.path()),
        ..world
    };
    let card = card_of_left(&q).await;
    keep(&q, &card);
    assert_eq!(q.get(WAITING).await.unwrap(), GOOD);
    World {
        visit: Visit::new(q.folder.path(), "p".into(), q.folder.path()),
        ..q
    }
}

/// A yes lets in nothing that was not checked: when the store cannot tell on the card that the bytes
/// changed, it is told when the file is asked for.
#[cfg(unix)]
#[tokio::test]
async fn what_cannot_be_looked_at_can_be_allowed_and_is_refused_when_it_is_served() {
    use std::os::unix::fs::PermissionsExt as _;
    let mode = |path: &PathBuf, mode| {
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap()
    };
    for is_damaged in [true, false] {
        let world = stored().await;
        let file = world.files().remove(0);
        announce(&world, "left", BAD);
        world.forget_answers();
        mode(&file, 0o644);
        if is_damaged {
            std::fs::write(&file, "damaged").unwrap();
        } else {
            mode(&file, 0);
        }
        let card = card_of_left(&world).await;
        assert_eq!(keep(&world, &card), ["left 1.2.0"]);
        mode(&file, 0o444);
        let got = world.get(WAITING).await;
        assert!(matches!(got, Err(No::Refused(_))), "{is_damaged} {got:?}");
    }
}

/// A large file that is being hashed is left when the time is over, and then counts as not seen.
#[tokio::test]
async fn hashing_for_a_card_stops_inside_a_file() {
    let world = stored().await;
    announce(&world, "left", BAD);
    world.forget_answers();
    let _ = world.get(WAITING).await;
    let question = world.visit.questions(&[]).remove(0);
    let (had, folder) = (Had::default(), world.folder.path());
    let listed = |is_over: &dyn Fn() -> bool| {
        let listed = world.store.listed(&question, (&had, folder), is_over);
        listed.is_some()
    };
    assert!(!listed(&|| false));
    // Over after the file was opened.
    let looked = std::cell::Cell::new(0);
    assert!(listed(&|| looked.replace(looked.get() + 1) > 0));
    assert_eq!(looked.get(), 2);
}

/// The reply was stopped before the work began: then no file is opened for it.
#[test]
fn nothing_is_hashed_for_a_card_that_nobody_waits_for() {
    use futures::FutureExt as _;
    use tokio::task::spawn_blocking;
    /// Holds the only thread for such work, once it gets there, until it is told to go on.
    fn hold() -> (
        std::sync::mpsc::Sender<()>,
        tokio::sync::oneshot::Receiver<()>,
    ) {
        let (go_on, goes_on) = std::sync::mpsc::channel();
        let (begins, began) = tokio::sync::oneshot::channel();
        spawn_blocking(move || {
            let _ = begins.send(());
            goes_on.recv().unwrap();
        });
        (go_on, began)
    }
    let mut runtime = tokio::runtime::Builder::new_current_thread();
    // One after the other.
    let runtime = runtime.enable_all().max_blocking_threads(1).build();
    runtime.unwrap().block_on(async {
        let world = stored().await;
        let _ = world.get(WAITING).await;
        let file = world.files().remove(0);
        let used = || std::fs::metadata(&file).unwrap().modified().unwrap();
        let before = used();
        for is_left in [true, false] {
            let questions = world.visit.questions(&[]);
            let mut card = Box::pin(world.store.card(&world.visit, questions));
            // What was allowed is read after the first of these, and the card's own work is done after
            // the second: nothing depends on which thread is faster.
            let (first, _) = hold();
            assert!((&mut card).now_or_never().is_none());
            let (second, began) = hold();
            first.send(()).unwrap();
            began.await.unwrap();
            assert!((&mut card).now_or_never().is_none());
            if is_left {
                drop(card);
                second.send(()).unwrap();
                spawn_blocking(|| ()).await.unwrap();
            } else {
                second.send(()).unwrap();
                assert!(card.await.is_some());
            }
            assert_eq!(used() == before, is_left);
        }
    });
}

/// A version with very many files would make a yes too large to keep.
#[tokio::test]
async fn a_version_with_too_many_files_is_on_no_card() {
    for (count, is_listed) in [(MOST_FILES, true), (MOST_FILES + 1, false)] {
        let world = World::new();
        let at = (Utc::now() - chrono::TimeDelta::days(1)).to_rfc3339();
        let file = |n: usize| {
            let name = format!("wide-1.0-py3-none-p{n}.whl");
            let folder = "a".repeat(60);
            let url = format!("https://files.pythonhosted.org/packages/ab/cd/{folder}/{name}");
            let hashes = json!({"sha256": "b".repeat(64)});
            json!({"filename": name, "url": url, "hashes": hashes, "upload-time": at})
        };
        let files: Vec<_> = (0..count).map(file).collect();
        let text = json!({"name": "wide", "versions": ["1.0"], "files": files});
        let has = Has::Bytes(text.to_string().into_bytes());
        world.registry.put("https://pypi.org/simple/wide/", has);
        let asked = asked("GET", "pypi.org", "/simple/wide/").unwrap();
        let no = world.store.serve(asked, &world.visit).await;
        let Err(No::Ask(question)) = no else {
            panic!("it was not asked about")
        };
        let card = world.store.card(&world.visit, vec![question]).await;
        assert_eq!(card.is_some(), is_listed, "{count}");
    }
}
