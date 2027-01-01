//! Answers of the registries that are kept, and what is served when no registry can be asked.

use chrono::TimeDelta;

use super::super::visit::how_long_ago;
use super::*;
use crate::chat::egress::set_private;

const FILE: &str = "/left/-/left-1.0.0.tgz";

/// As if the answer kept about `name` came `ago`.
fn came(world: &World, name: &str, ago: TimeDelta) {
    let files = Files::new(world.folder.path().join("packages"));
    let (_, bytes) = files.answer(Ecosystem::Npm, name, usize::MAX).unwrap();
    let at = Utc::now() - ago;
    files.keep_answer(Ecosystem::Npm, name, &bytes, at).unwrap();
}

async fn shown(world: &World, path: &str) -> serde_json::Value {
    serde_json::from_slice(&world.get(path).await.unwrap()).unwrap()
}

fn versions(shown: &serde_json::Value) -> Vec<&String> {
    shown["versions"].as_object().unwrap().keys().collect()
}

/// What a command that starts now hears.
fn another_command(world: &mut World) {
    world.visit = Visit::new(world.folder.path(), "p".into(), world.folder.path());
}

#[tokio::test]
async fn an_answer_is_used_for_ten_minutes() {
    let world = World::new();
    for (ago, asked) in [
        (None, 1),
        (Some(TimeDelta::minutes(9)), 0),
        (Some(TimeDelta::minutes(11)), 1),
        (Some(TimeDelta::minutes(-5)), 1),
    ] {
        if let Some(ago) = ago {
            came(&world, "left", ago);
        }
        for path in ["/left", FILE] {
            world.get(path).await.unwrap();
        }
        let about = world.registry.asked();
        let about = about.iter().filter(|path| *path == "/left");
        assert_eq!(about.count(), asked, "{ago:?}");
    }
    // Nobody is told of it: it is as good as a new one.
    assert!(!world.said().contains("stored"), "{}", world.said());
}

/// What a fresh answer would refuse, a kept one never lets in.
#[tokio::test]
async fn a_kept_answer_goes_through_the_present_list_each_time() {
    let world = World::new();
    world
        .registry
        .npm("left", &[("1.0.0", GOOD), ("1.2.0", GOOD)]);
    assert_eq!(versions(&shown(&world, "/left").await), ["1.0.0", "1.2.0"]);
    world.get(FILE).await.unwrap();
    world.registry.asked();
    let later = "nleft\tM|MAL-2026-7|=1.0.0\n";
    for private in [false, true] {
        set_private(world.folder.path(), private);
        let store = world.registry.store(world.folder.path(), later);
        let ask = |path| store.serve(asked("GET", HOST, path).unwrap(), &world.visit);
        assert!(matches!(ask(FILE).await, Err(No::Refused(_))));
        match ask("/left").await {
            Ok(served) => {
                let bytes = axum::body::to_bytes(served.body, usize::MAX).await;
                let bytes = bytes.unwrap();
                assert!(!private && !String::from_utf8_lossy(&bytes).contains("1.0.0"));
            }
            Err(no) => assert!(private, "{no:?}"),
        }
    }
    assert_eq!(world.registry.asked(), [""; 0]);
}

#[tokio::test]
async fn for_a_version_that_it_lacks_the_registry_is_asked_at_once_and_once_a_minute() {
    let world = World::new();
    world.get("/left").await.unwrap();
    let news = [("1.0.0", GOOD), ("1.3.0", GOOD)];
    world.registry.npm("left", &news);
    came(&world, "left", TimeDelta::minutes(5));
    world.registry.asked();
    let new = "/left/-/left-1.3.0.tgz";
    assert_eq!(world.get(new).await.unwrap(), GOOD);
    assert_eq!(world.registry.asked(), ["/left", new]);
    // The answer seems old again; the question was a moment ago.
    came(&world, "left", TimeDelta::minutes(5));
    for path in ["/left/-/left-1.4.0.tgz", "/left/-/left-1.5.0.tgz"] {
        assert_eq!(world.get(path).await, Err(No::NotThere));
    }
    assert_eq!(world.registry.asked(), [""; 0]);
}

#[tokio::test]
async fn with_private_on_or_no_network_only_what_is_stored_is_shown_and_served() {
    for private in [true, false] {
        let mut world = World::new();
        world
            .registry
            .npm("left", &[("1.0.0", GOOD), ("1.1.0", BAD), ("1.2.0", GOOD)]);
        world.get(FILE).await.unwrap();
        world.registry.announce("other", &[("1.0.0", GOOD)]);
        world.get("/other").await.unwrap();
        came(&world, "left", TimeDelta::days(40));
        another_command(&mut world);
        world.registry.asked();
        match private {
            true => set_private(world.folder.path(), true),
            false => world.registry.is_away(true),
        }
        let left = shown(&world, "/left").await;
        assert_eq!(versions(&left), ["1.0.0"]);
        assert_eq!(left["dist-tags"]["latest"], "1.0.0");
        assert_eq!(world.get(FILE).await.unwrap(), GOOD);
        let said = world.visit.said(false).join("\n");
        let why = if private {
            "Private is on"
        } else {
            "could not be reached"
        };
        assert!(
            said.contains(why) && said.contains("came 40 days ago"),
            "{said}"
        );
        // Known and not stored, not known at all, and refused whatever is stored.
        for path in ["/left/-/left-1.2.0.tgz", "/other", "/never"] {
            let no = world.get(path).await;
            assert!(matches!(no, Err(No::CannotAsk(_))), "{path}: {no:?}");
        }
        let no = world.get("/left/-/left-1.1.0.tgz").await;
        assert!(matches!(no, Err(No::Refused(_))), "{no:?}");
        let said = world.said();
        assert!(
            said.contains("\"never\": ") && said.contains("is not stored"),
            "{said}"
        );
        assert!(
            said.contains("Only the stored versions of \"left\""),
            "{said}"
        );
        // Without a network one request found that out, and the others did not wait for it.
        assert_eq!(world.registry.asked().len(), usize::from(!private));
        set_private(world.folder.path(), false);
        world.registry.is_away(false);
        let again = world.registry.store(world.folder.path(), REPORTS);
        let all = asked("GET", HOST, "/left").unwrap();
        another_command(&mut world);
        again.serve(all, &world.visit).await.unwrap();
        assert!(!world.said().contains("were used"), "{}", world.said());
    }
}

/// After a restart, with another store over the same folder.
#[tokio::test]
async fn what_is_stored_outlives_the_app() {
    let world = World::new();
    world.get(FILE).await.unwrap();
    world.registry.is_away(true);
    let store = world.registry.store(world.folder.path(), REPORTS);
    let file = asked("GET", HOST, FILE).unwrap();
    assert!(store.serve(file, &world.visit).await.is_ok());
}

/// An answer that is an error is no lack of a network, and never says that there is no package.
#[tokio::test]
async fn a_registry_that_fails_is_not_taken_for_one_that_is_away() {
    let world = World::new();
    world.get(FILE).await.unwrap();
    came(&world, "left", TimeDelta::hours(1));
    world.registry.put(&format!("{NPM}/left"), Has::Fails);
    for _ in 0..2 {
        assert!(matches!(world.get("/left").await, Err(No::Failed(_))));
    }
    assert!(!world.said().contains("were used"));
}

#[tokio::test]
async fn a_kept_answer_that_is_damaged_gives_nothing() {
    let world = World::new();
    world.get(FILE).await.unwrap();
    world.registry.asked();
    let folder = world.folder.path().join("packages/meta");
    let kept = std::fs::read_dir(&folder).unwrap().next().unwrap();
    let kept = kept.unwrap().path();
    let whole = std::fs::read(&kept).unwrap();
    for bytes in [&b"noise"[..], b"", &whole[..whole.len() / 2]] {
        std::fs::write(&kept, bytes).unwrap();
        world.get("/left").await.unwrap();
        assert_eq!(world.registry.asked(), ["/left"]);
        std::fs::write(&kept, bytes).unwrap();
        set_private(world.folder.path(), true);
        let no = world.get("/left").await;
        assert!(matches!(no, Err(No::CannotAsk(_))), "{no:?}");
        set_private(world.folder.path(), false);
    }
    // One of another package, put in its place.
    world.registry.announce("other", &[("1.0.0", BAD)]);
    world.get("/other").await.unwrap();
    let all = std::fs::read_dir(&folder).unwrap().flatten();
    let other = all.map(|entry| entry.path()).find(|path| *path != kept);
    std::fs::copy(other.unwrap(), &kept).unwrap();
    world.registry.asked();
    assert!(shown(&world, "/left").await.to_string().contains("1.0.0"));
    assert_eq!(world.registry.asked(), ["/left"]);
}

/// pip asks for the separate metadata when it is announced, and gives up without it.
#[tokio::test]
async fn separate_metadata_of_python_is_announced_only_when_it_can_be_served() {
    let world = World::new();
    let web = |path: &str| asked("GET", "pypi.org", path).unwrap();
    let host = "files.pythonhosted.org";
    let path = format!(
        "/packages/ab/cd/{}/left-1.0.0-py3-none-any.whl",
        "1".repeat(60)
    );
    let sum = |bytes: &[u8]| serde_json::json!({"sha256": sha256(bytes)});
    let text = serde_json::json!({"name": "left", "versions": ["1.0.0"], "files": [{
        "filename": "left-1.0.0-py3-none-any.whl", "url": format!("https://{host}{path}"),
        "hashes": sum(GOOD), "upload-time": "2020-01-01T00:00:00Z", "core-metadata": sum(b"about"), "data-dist-info-metadata": sum(b"about"),
    }]});
    let put = |address: &str, bytes: &[u8]| {
        world.registry.put(address, Has::Bytes(bytes.to_vec()));
    };
    put("https://pypi.org/simple/left/", text.to_string().as_bytes());
    put(&format!("https://{host}{path}"), GOOD);
    put(&format!("https://{host}{path}.metadata"), b"about");
    let simple = || async {
        let served = world.store.serve(web("/simple/left/"), &world.visit).await;
        let bytes = axum::body::to_bytes(served.unwrap().body, usize::MAX).await;
        String::from_utf8(bytes.unwrap().to_vec()).unwrap()
    };
    assert!(simple().await.contains("core-metadata"));
    let get = |end: &str| {
        let file = asked("GET", host, &format!("{path}{end}")).unwrap();
        world.store.serve(file, &world.visit)
    };
    get("").await.unwrap();
    set_private(world.folder.path(), true);
    let shown = simple().await;
    assert!(
        shown.contains("left-1.0.0-py3") && !shown.contains("metadata"),
        "{shown}"
    );
    set_private(world.folder.path(), false);
    get(".metadata").await.unwrap();
    set_private(world.folder.path(), true);
    assert!(simple().await.contains("core-metadata"));
}

pub(super) fn sha256(bytes: &[u8]) -> String {
    use sha2::{Digest as _, Sha256};
    let sum = Sha256::digest(bytes);
    sum.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[test]
fn an_age_is_said_in_words() {
    for (seconds, said) in [
        (0, "1 minute ago"),
        (60 * 59, "59 minutes ago"),
        (3600, "1 hour ago"),
        (3600 * 47, "1 day ago"),
        (3600 * 24 * 90, "90 days ago"),
    ] {
        assert_eq!(how_long_ago(TimeDelta::seconds(seconds)), said);
    }
    let later = how_long_ago(TimeDelta::hours(-2));
    assert!(later.contains("clock was changed"), "{later}");
}
