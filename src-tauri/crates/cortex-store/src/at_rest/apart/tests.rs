//! Each test runs in a program of its own: there is one key in hand per program.

use super::super::*;
use super::{begin, convert_apart, left_to_convert, CONVERTING};
use std::cell::Cell;

const KEY: [u8; 32] = [23; 32];

/// `false` in the test that was started, after the same one passed in a program of its own.
fn apart(name: &str) -> bool {
    if std::env::var_os("CORTEX_APART_TEST").is_some() {
        return true;
    }
    let run = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", &format!("at_rest::apart::tests::{name}")])
        .env("CORTEX_APART_TEST", "1")
        .output()
        .unwrap();
    let told = String::from_utf8_lossy(&run.stdout);
    assert!(run.status.success() && told.contains("1 passed"), "{told}");
    false
}

/// A profile with one record and `copies` copies, all in the clear.
fn profile(copies: usize) -> (tempfile::TempDir, Vec<PathBuf>) {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("chat/restore-points/f");
    std::fs::create_dir_all(folder.join("points/1")).unwrap();
    std::fs::write(folder.join("points/1/0.json"), "{}").unwrap();
    let copies = (0..copies).map(|i| {
        let copy = folder.join(format!("objects/{i:02}/copy"));
        std::fs::create_dir_all(copy.parent().unwrap()).unwrap();
        std::fs::write(&copy, format!("content {i}")).unwrap();
        copy
    });
    let copies = copies.collect();
    save_marker(dir.path(), false).unwrap();
    hold(dir.path(), KEY);
    (dir, copies)
}

fn all_read(copies: &[PathBuf]) {
    for (i, copy) in copies.iter().enumerate() {
        assert_eq!(read_to_string(copy).unwrap(), format!("content {i}"));
    }
}

fn sealed(copies: &[PathBuf]) -> usize {
    copies.iter().filter(|copy| is_sealed(copy)).count()
}

/// A conversion that is stopped after `count` copies.
fn some(root: &Path, count: usize) {
    let looked = Cell::new(0);
    convert_apart(root, &|| looked.replace(looked.get() + 1) == count).unwrap();
}

#[test]
fn the_switch_converts_the_copies_after_the_rest() {
    if !apart("the_switch_converts_the_copies_after_the_rest") {
        return;
    }
    let (dir, copies) = profile(10);
    let root = dir.path();
    let record = root.join("chat/restore-points/f/points/1/0.json");
    enable_with(root, KEY).unwrap();
    assert!(is_sealed(&record), "a record is converted with the rest");
    assert_eq!(status(root).converting, 10);
    // Cut short: the next start knows, and goes on.
    some(root, 4);
    assert_eq!((sealed(&copies), status(root).converting), (4, 6));
    all_read(&copies);
    unlock(root.into(), Some(KEY));
    all_read(&copies);
    // Turned back in the middle, and once more while that is under way.
    disable_and_hold(root).unwrap();
    assert_eq!(status(root).converting, 4);
    some(root, 2);
    all_read(&copies);
    enable_with(root, KEY).unwrap();
    convert_apart(root, &|| false).unwrap();
    assert_eq!((sealed(&copies), status(root).converting), (10, 0));
    assert!(!root.join(CONVERTING).exists());
    all_read(&copies);
    disable_and_hold(root).unwrap();
    convert_apart(root, &|| false).unwrap();
    assert_eq!((sealed(&copies), left_to_convert(root)), (0, 0));
    all_read(&copies);
}

/// The switch is turned while the copies are being looked at: those passed already count too.
#[test]
fn a_switch_turned_during_the_conversion_reaches_every_copy() {
    if !apart("a_switch_turned_during_the_conversion_reaches_every_copy") {
        return;
    }
    // Also between looking at the last copy and saying that all are done.
    for at in 0..12 {
        let (dir, copies) = profile(5);
        let root = dir.path();
        enable_with(root, KEY).unwrap();
        let looked = Cell::new(0);
        let turned = || {
            if looked.replace(looked.get() + 1) == at {
                disable_and_hold(root).unwrap();
            }
            false
        };
        convert_apart(root, &turned).unwrap();
        assert!(looked.get() > at);
        assert_eq!((sealed(&copies), left_to_convert(root)), (0, 0), "at {at}");
        all_read(&copies);
    }
}

/// The key is let go with this one, so nothing may stay sealed.
#[test]
fn letting_the_key_go_opens_every_copy_first() {
    if !apart("letting_the_key_go_opens_every_copy_first") {
        return;
    }
    let (dir, copies) = profile(3);
    enable_with(dir.path(), KEY).unwrap();
    convert_apart(dir.path(), &|| false).unwrap();
    disable_files(dir.path()).unwrap();
    assert_eq!(sealed(&copies), 0);
}

/// The start opens a few copies and not all, and a damaged one does not lock the profile.
#[test]
fn damaged_copies_do_not_lock_the_profile() {
    if !apart("damaged_copies_do_not_lock_the_profile") {
        return;
    }
    let (dir, copies) = profile(5);
    let root = dir.path();
    enable_with(root, KEY).unwrap();
    convert_apart(root, &|| false).unwrap();
    for copy in &copies {
        std::fs::write(copy, [MAGIC, &[0; 60][..]].concat()).unwrap();
        unlock(root.into(), Some(KEY));
        assert!(!is_locked(root), "the record opens");
    }
    std::fs::remove_dir_all(root.join("chat/restore-points/f/points")).unwrap();
    assert!(!opens(root, &KEY), "nothing here says whose key it is");
}

/// With nothing else left that is sealed, the copies still say which key this profile has.
#[test]
fn sealed_copies_alone_keep_the_key() {
    if !apart("sealed_copies_alone_keep_the_key") {
        return;
    }
    let (dir, _) = profile(3);
    let root = dir.path();
    enable_with(root, KEY).unwrap();
    convert_apart(root, &|| false).unwrap();
    std::fs::remove_dir_all(root.join("chat/restore-points/f/points")).unwrap();
    for marker in [true, false] {
        if !marker {
            // Lost, or turned off while the copies were still to be opened.
            save_marker(root, false).unwrap();
            begin(root).unwrap();
        }
        assert!(needs_key(root), "{marker}");
        assert!(!can_create_key(root).unwrap(), "{marker}");
        assert!(opens(root, &KEY), "{marker}");
        assert!(!opens(root, &[1; 32]), "{marker}");
    }
    std::fs::remove_file(marker_path(root)).unwrap();
    assert!(marker(root).enabled, "a lost mark is read from the copies");
}
