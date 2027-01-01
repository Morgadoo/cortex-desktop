use chrono::TimeDelta;
use Ecosystem::{CratesIo, Npm};

use super::*;

const MOST: usize = 1 << 20;

fn now() -> DateTime<Utc> {
    "2026-12-31T10:00:00Z".parse().unwrap()
}

fn files() -> (tempfile::TempDir, Files) {
    let base = tempfile::tempdir().unwrap();
    let files = Files::new(base.path().join("packages"));
    (base, files)
}

/// What does not get smaller.
fn noise(seed: u8, size: usize) -> Vec<u8> {
    let blocks = (0..=size / 32).map(|n| Sha256::digest([&[seed], &n.to_le_bytes()[..]].concat()));
    blocks.flatten().take(size).collect()
}

#[test]
fn an_answer_is_kept_by_its_package_with_when_it_came() {
    let (_base, files) = files();
    assert!(files.answer(Npm, "left", MOST).is_none());
    files.keep_answer(Npm, "left", b"one", now()).unwrap();
    let crates = now() - TimeDelta::days(1);
    files.keep_answer(CratesIo, "left", b"two", crates).unwrap();
    assert_eq!(
        files.answer(Npm, "left", MOST),
        Some((now(), b"one".to_vec()))
    );
    assert_eq!(
        files.answer(CratesIo, "left", MOST),
        Some((crates, b"two".to_vec()))
    );
    assert!(files.answer(Npm, "Left", MOST).is_none());
    let later = now() + TimeDelta::hours(1);
    files.keep_answer(Npm, "left", b"new", later).unwrap();
    assert_eq!(
        files.answer(Npm, "left", MOST),
        Some((later, b"new".to_vec()))
    );
    // One more byte than there is room for says that there is more.
    assert_eq!(files.answer(Npm, "left", 1).unwrap().1, b"ne");
}

#[test]
fn over_the_limit_the_oldest_go_first() {
    let (base, mut files) = files();
    files.most_answers = 35_000;
    let names = ["c", "a", "d", "b"];
    for (at, name) in names.into_iter().enumerate() {
        let (at, seed) = (at as i64, at as u8);
        let came = now() + TimeDelta::minutes(at);
        files
            .keep_answer(Npm, name, &noise(seed, 10_000), came)
            .unwrap();
    }
    let left = |files: &Files| names.map(|name| files.answer(Npm, name, 0).is_some());
    assert_eq!(left(&files), [false, true, true, true]);
    let folder = base.path().join("packages/meta");
    let sizes = fs::read_dir(folder)
        .unwrap()
        .map(|e| e.unwrap().metadata().unwrap().len());
    assert!(sizes.sum::<u64>() <= files.most_answers);
    // Kept again, one is new.
    let came = now() + TimeDelta::hours(1);
    files
        .keep_answer(Npm, "a", &noise(1, 10_000), came)
        .unwrap();
    files
        .keep_answer(Npm, "e", &noise(9, 10_000), came)
        .unwrap();
    assert_eq!(left(&files), [false, true, false, true]);
    // One larger than all the room is not kept, and is no error.
    files
        .keep_answer(Npm, "f", &noise(3, 50_000), came)
        .unwrap();
    assert!(files.answer(Npm, "f", 0).is_none());
}

#[test]
fn the_limit_of_the_app_is_one_gibibyte() {
    assert_eq!(files().1.most_answers, 1 << 30);
}
