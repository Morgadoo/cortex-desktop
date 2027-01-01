//! What happens from a tool's request to the file it gets, with a registry that is only here: how
//! the parts of the store are meant to be put together (tasks 3.3 and 3.5 of `trusted-packages`).

use chrono::Utc;
use cortex_packages::answer::Answer;
use cortex_packages::files::{FileKey, Files, Kept, NotKept};
use cortex_packages::request::{asked, Asked, AskedFile, Fetch};
use cortex_packages::rules::{decide, Bytes, Decision, Facts, Refusal, Reports, WAIT};
use cortex_packages::Ecosystem;

const HOST: &str = "registry.npmjs.org";
const FILE: &[u8] = b"what was published";

/// The only one who knows a registry: it gets what the store asks for and nothing of the command.
fn registry(fetch: &Fetch) -> Vec<u8> {
    let entry = |version: &str| {
        serde_json::json!({
            "name": "left", "version": version,
            "dist": {
                "tarball": format!("https://{HOST}/left/-/left-{version}.tgz"),
                "integrity": "sha256-DN2fPejg61kNQTz0Tu00pR8TBd59w1ecgakVxCEegHw=",
            },
        })
    };
    match fetch.address.strip_prefix("https://registry.npmjs.org/") {
        Some("left") => serde_json::json!({
            "name": "left", "dist-tags": {"latest": "1.1.0"},
            "versions": {"1.0.0": entry("1.0.0"), "1.1.0": entry("1.1.0")},
        })
        .to_string()
        .into_bytes(),
        Some("left/-/left-1.0.0.tgz") => FILE.to_vec(),
        other => panic!("asked for {other:?}"),
    }
}

/// 1.1.0 is reported as malicious.
fn decision(version: &str, bytes: Bytes) -> Decision {
    let mut reports = Reports::default();
    if version == "1.1.0" {
        reports.about_it.push("MAL-2026-1".to_owned());
    }
    let long_ago = "2020-01-01T00:00:00Z".parse().ok();
    decide(&Facts {
        reports,
        bytes,
        is_locked: false,
        first_published: long_ago,
        published: long_ago,
        now: Utc::now(),
        wait: WAIT,
    })
}

fn metadata() -> Vec<u8> {
    let Ok(Asked::Metadata { ecosystem, name }) = asked("GET", HOST, "/left") else {
        panic!("not metadata");
    };
    registry(&Fetch::metadata(ecosystem, &name))
}

fn file(version: &str) -> AskedFile {
    match asked("GET", HOST, &format!("/left/-/left-{version}.tgz")) {
        Ok(Asked::File(file)) => file,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_tool_gets_a_checked_file_and_never_sees_a_malicious_version() {
    let folder = tempfile::tempdir().unwrap();
    let files = Files::new(folder.path().join("packages"));
    let bytes = metadata();
    let answer = Answer::read(Ecosystem::Npm, "left", &bytes).unwrap();
    let let_in =
        |version: &str| decision(version, Bytes::NotSeen) == Decision::Allowed { recent: false };
    let shown = answer.without(|file| let_in(&file.version));
    let shown: serde_json::Value = serde_json::from_slice(&shown).unwrap();
    assert_eq!(shown["dist-tags"]["latest"], "1.0.0");
    assert!(!shown.to_string().contains("1.1.0"));

    let good = file("1.0.0");
    let announced = answer.file(&good).unwrap();
    let checksum = announced.checksum_of(&good).unwrap();
    let key = FileKey::of(&good);
    let here = files
        .open(&key, checksum, Utc::now(), &Default::default())
        .unwrap();
    assert!(matches!(here, Kept::NotHere));
    let fetched = registry(&Fetch::file(announced, false));
    let mut incoming = files
        .receive(key.clone(), checksum.clone(), Utc::now())
        .unwrap();
    incoming.write(&fetched).unwrap();
    incoming.keep().unwrap();
    let here = files
        .open(&key, checksum, Utc::now(), &Default::default())
        .unwrap();
    assert!(matches!(here, Kept::Whole { size, .. } if size == FILE.len() as u64));
}

#[test]
fn what_is_refused_is_said() {
    // Asked for directly, as `npm ci` does.
    let Decision::Refused(why) = decision(&file("1.1.0").version, Bytes::NotSeen) else {
        panic!("let in");
    };
    let sentence = why.sentence("left", "1.1.0").to_string();
    assert!(sentence.contains("MAL-2026-1"), "{sentence}");

    let folder = tempfile::tempdir().unwrap();
    let files = Files::new(folder.path().join("packages"));
    let bytes = metadata();
    let answer = Answer::read(Ecosystem::Npm, "left", &bytes).unwrap();
    let good = file("1.0.0");
    let checksum = answer.file(&good).unwrap().checksum.clone();
    let key = FileKey::of(&good);
    let mut incoming = files.receive(key, checksum, Utc::now()).unwrap();
    incoming.write(b"something else").unwrap();
    assert!(matches!(incoming.keep(), Err(NotKept::NotAsAnnounced)));
    let decided = decision("1.0.0", Bytes::NotAsAnnounced);
    assert_eq!(decided, Decision::Refused(Refusal::NotAsAnnounced));
}
