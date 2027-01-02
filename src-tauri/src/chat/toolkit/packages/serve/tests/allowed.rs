//! What a person allowed enters, and nothing else does because of it (design D17).

use super::super::super::kept::{self, Choice, STATE};
use super::*;
use sha2::{Digest as _, Sha256};

const ALLOWED: &str = "/left/-/left-1.2.0.tgz";

fn sum(bytes: &[u8]) -> String {
    use base64::prelude::{Engine as _, BASE64_STANDARD};
    format!("sha256-{}", BASE64_STANDARD.encode(Sha256::digest(bytes)))
}

/// 1.2.0 and 1.2.1 of `left` are of yesterday, and project `p` may use the first as it was.
fn world() -> World {
    let world = World::new();
    announce(&world, GOOD);
    let choice = Choice {
        project: "p".into(),
        folder: "/shop".into(),
        ecosystem: Ecosystem::Npm,
        name: "left".into(),
        version: "1.2.0".into(),
        checksums: vec![sum(GOOD)],
        at: Utc::now(),
    };
    kept::change(world.folder.path(), |state| state.choices.push(choice)).unwrap();
    world
}

fn announce(world: &World, bytes: &[u8]) {
    let aged = [
        ("1.0.0", GOOD, Some(400)),
        ("1.2.0", bytes, Some(1)),
        ("1.2.1", GOOD, Some(1)),
    ];
    world.registry.announce_aged("left", &aged);
    for (version, bytes, _) in aged {
        let address = format!("{NPM}/left/-/left-{version}.tgz");
        world.registry.put(&address, Has::Bytes(bytes.to_vec()));
    }
}

fn is_asked(got: Result<Vec<u8>, No>) -> bool {
    matches!(got, Err(No::Ask(_)))
}

#[tokio::test]
async fn a_yes_lets_in_that_version_with_those_bytes_in_that_project_only() {
    let mut world = world();
    assert_eq!(world.get(ALLOWED).await.unwrap(), GOOD);
    let shown = String::from_utf8(world.get("/left").await.unwrap()).unwrap();
    assert!(
        shown.contains("1.2.0") && !shown.contains("1.2.1"),
        "{shown}"
    );
    assert!(is_asked(world.get("/left/-/left-1.2.1.tgz").await));
    // Another project, also over the same folder.
    world.visit = Visit::new(world.folder.path(), "q".into(), world.folder.path());
    assert!(is_asked(world.get(ALLOWED).await));
    // Neither does another name, or the same one in another registry, with that version and bytes.
    let of = |ecosystem, name| {
        let file = Announced {
            version: "1.2.0".into(),
            file: "left".into(),
            address: String::new(),
            checksum: Checksum::integrity(&sum(GOOD)).unwrap(),
            metadata_checksum: None,
            published: None,
        };
        kept::allowed(world.folder.path(), "p")[0].is_for((ecosystem, name), &file)
    };
    assert!(of(Ecosystem::Npm, "left"));
    for (ecosystem, name) in [
        (Ecosystem::Npm, "left2"),
        (Ecosystem::Npm, "Left"),
        (Ecosystem::Npm, "@s/left"),
        (Ecosystem::PyPi, "left"),
        (Ecosystem::CratesIo, "left"),
    ] {
        assert!(!of(ecosystem, name), "{ecosystem:?} {name}");
    }
}

#[tokio::test]
async fn a_yes_is_not_for_other_bytes_nor_for_one_checksum_more() {
    let world = world();
    announce(&world, BAD);
    assert!(is_asked(world.get(ALLOWED).await));
    // The registry now takes either of two files for this version.
    let world = self::world();
    let text = world
        .registry
        .text("/left")
        .replace(&sum(GOOD), &format!("{} {}", sum(GOOD), sum(BAD)));
    world
        .registry
        .put(&format!("{NPM}/left"), Has::Bytes(text.into_bytes()));
    assert!(is_asked(world.get(ALLOWED).await));
}

#[tokio::test]
async fn no_yes_lets_in_what_is_reported() {
    let world = world();
    let store = world
        .registry
        .store(world.folder.path(), "nleft\tM|MAL-2026-1|=1.2.0\n");
    let served = store
        .serve(asked("GET", HOST, ALLOWED).unwrap(), &world.visit)
        .await;
    assert!(matches!(served, Err(No::Refused(_))));
}

#[tokio::test]
async fn a_yes_that_is_taken_back_ends_with_the_next_request() {
    let world = world();
    world.get(ALLOWED).await.unwrap();
    kept::change(world.folder.path(), |state| state.choices.clear()).unwrap();
    assert!(is_asked(world.get(ALLOWED).await));
}

/// Two cards answered at once: neither yes is lost.
#[test]
fn answers_kept_at_once_are_all_kept() {
    let folder = tempfile::tempdir().unwrap();
    let at = folder.path();
    std::thread::scope(|all| {
        for n in 0..8 {
            all.spawn(move || {
                let choice = Choice {
                    project: format!("p{n}"),
                    folder: String::new(),
                    ecosystem: Ecosystem::Npm,
                    name: "left".into(),
                    version: "1.2.0".into(),
                    checksums: Vec::new(),
                    at: Utc::now(),
                };
                kept::change(at, |state| state.choices.push(choice)).unwrap()
            });
        }
    });
    assert_eq!(STATE.load(at).choices.len(), 8);
}

/// It allows nothing, and it is not written over.
#[tokio::test]
async fn what_cannot_be_read_allows_nothing_and_stays() {
    let world = world();
    let path = STATE.path(world.folder.path());
    for text in [
        "{ damaged",
        "{\"formatVersion\":1,\"choices\":[{\"project\":\"p\"}]}",
    ] {
        std::fs::write(&path, text).unwrap();
        assert!(is_asked(world.get(ALLOWED).await));
        let changed = kept::change(world.folder.path(), |state| {
            state.may_fetch = Some(Utc::now())
        });
        assert!(changed.is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
    }
}
