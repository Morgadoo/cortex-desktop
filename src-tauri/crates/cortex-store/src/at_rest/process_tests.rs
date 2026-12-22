//! Each client runs in its own test process, with a synthetic profile and key.
//! The parent never changes the store used by other unit tests.

use super::*;
use std::fs;
use std::process::{Child, Command};
use std::time::{Duration, Instant};

const KEY: [u8; 32] = [41; 32];

#[test]
fn unopened_marker_only_profile_refuses_replacement_and_removal() {
    for deleting in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir(root.join("chat")).unwrap();
        save_marker(root, true).unwrap();
        let path = root.join("chat/notes");
        let original = seal(&KEY, b"original").unwrap();
        fs::write(&path, &original).unwrap();
        assert!(!root.join(MODE_LOCK).exists());
        let result = if deleting {
            remove_file(&path)
        } else {
            write(&path, "replacement")
        };
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::PermissionDenied);
        assert_eq!(fs::read(path).unwrap(), original);
    }
}

// Reap our test client even if the parent fails before publishing the save.
struct Client(Child);

impl Drop for Client {
    fn drop(&mut self) {
        if !matches!(self.0.try_wait(), Ok(Some(_))) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}

fn client(root: &Path, action: &str) -> Client {
    Client(
        Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "at_rest::process_tests::at_rest_window_and_cli"])
            .env("CORTEX_AT_REST_TEST_ROOT", root)
            .env("CORTEX_AT_REST_TEST_ACTION", action)
            .spawn()
            .unwrap(),
    )
}

fn finish(mut child: Client) {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        if let Some(status) = child.0.try_wait().unwrap() {
            assert!(status.success(), "{status}");
            return;
        }
        if Instant::now() > deadline {
            panic!("profile client timed out");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn at_rest_window_and_cli() {
    let Some(root) = std::env::var_os("CORTEX_AT_REST_TEST_ROOT") else {
        let dir = tempfile::tempdir().unwrap();
        finish(client(dir.path(), "window"));
        assert!(dir.path().join("finished").exists());
        return;
    };
    let root = PathBuf::from(root);
    match std::env::var("CORTEX_AT_REST_TEST_ACTION")
        .unwrap()
        .as_str()
    {
        "wrong key" => wrong_key(&root),
        "mixed keys" => mixed_keys(&root),
        "live run" => live_run(&root),
        "window" => window(&root),
        "enable during save" => {
            // Confirm the window still holds the lock between writing and
            // renaming. Then race its final rename with an actual conversion.
            let probe = fs::File::options()
                .read(true)
                .write(true)
                .open(root.join(MODE_LOCK))
                .unwrap();
            assert!(matches!(
                probe.try_lock(),
                Err(fs::TryLockError::WouldBlock)
            ));
            fs::write(root.join("ready"), []).unwrap();
            enable_with(&root, KEY).unwrap();
        }
        "enable" => {
            enable_with(&root, KEY).unwrap();
        }
        "disable" => {
            unlock(root.clone(), Some(KEY));
            disable_files(&root).unwrap();
        }
        "toggle" => {
            unlock(root.clone(), Some(KEY));
            for _ in 0..4 {
                disable_and_hold(&root).unwrap();
                enable_with(&root, KEY).unwrap();
            }
        }
        "recover" => {
            assert!(write(root.join("chat/notes"), "before startup").is_err());
            unlock(root.clone(), Some(KEY));
            assert!(is_unlocked_for(&root));
            assert_eq!(read_to_string(root.join("chat/notes")).unwrap(), "latest");
            write(root.join("chat/new"), "recovered").unwrap();
        }
        other => panic!("unexpected action {other}"),
    }
}

#[test]
fn mixed_keys_block_recovery_and_conversion_before_any_change() {
    let dir = tempfile::tempdir().unwrap();
    finish(client(dir.path(), "mixed keys"));
    assert!(dir.path().join("finished").exists());
}

fn mixed_keys(root: &Path) {
    use base64::Engine as _;
    let notes = root.join("chat/notes");
    let log = root.join("chat/live-runs/r1/events.jsonl");
    fs::create_dir_all(log.parent().unwrap()).unwrap();
    enable_with(root, KEY).unwrap();
    write(&notes, "original").unwrap();
    let original = fs::read(&notes).unwrap();
    let first = seal_line(&log, "{}").unwrap();
    let second = base64::engine::general_purpose::STANDARD.encode(seal(&[42; 32], b"{}").unwrap());
    let mixed = format!("{first}\n{{}}\n{second}\n");
    fs::write(&log, &mixed).unwrap();
    assert!(disable_and_hold(root).is_err());
    assert!(marker(root).enabled && status(root).locked);
    assert_eq!(fs::read(&notes).unwrap(), original);
    fs::remove_file(marker_path(root)).unwrap();
    unlock(root.to_owned(), Some(KEY));
    assert!(held_key_for(root).is_none());
    assert!(!marker_path(root).exists());
    assert!(enable_with(root, KEY).is_err());
    assert!(!marker_path(root).exists());
    assert_eq!(fs::read_to_string(&log).unwrap(), mixed);
    assert_eq!(fs::read(&notes).unwrap(), original);
    fs::write(&log, first).unwrap();
    // Both keys have at least one valid file. Neither may be accepted,
    // regardless of the filesystem's directory iteration order.
    let other = root.join("chat/other");
    let foreign = seal(&[42; 32], b"other").unwrap();
    fs::write(&other, &foreign).unwrap();
    for candidate in [KEY, [42; 32]] {
        unlock(root.to_owned(), Some(candidate));
        assert!(held_key_for(root).is_none());
        assert!(!marker_path(root).exists());
        assert!(write(&notes, "replacement").is_err());
        assert!(remove_file(&other).is_err());
        assert_eq!(fs::read(&notes).unwrap(), original);
        assert_eq!(fs::read(&other).unwrap(), foreign);
    }
    fs::remove_file(other).unwrap();
    unlock(root.to_owned(), Some(KEY));
    assert_eq!(read_to_string(&notes).unwrap(), "original");
    fs::write(root.join("finished"), []).unwrap();
}

#[test]
fn wrong_key_cannot_unlock_or_convert_existing_data() {
    let dir = tempfile::tempdir().unwrap();
    finish(client(dir.path(), "wrong key"));
    assert!(dir.path().join("finished").exists());
}

fn wrong_key(root: &Path) {
    for (enabled, file) in [(false, "chat/audit/head.json"), (true, "chat/notes")] {
        let dir = root.join(if enabled { "on" } else { "off" });
        let target = dir.join(file);
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        if enabled {
            enable_with(&dir, KEY).unwrap();
        } else {
            unlock(dir.clone(), Some(KEY));
        }
        write(&target, "original").unwrap();
        let original = fs::read(&target).unwrap();
        let marker = fs::read(marker_path(&dir)).unwrap();
        let plain = dir.join("chat/unfinished");
        fs::write(&plain, "plain").unwrap();
        let wrong = [42; 32];
        unlock(dir.clone(), Some(wrong));
        assert!(held_key_for(&dir).is_none());
        assert!(status(&dir).locked);
        assert!(read(&target).is_err());
        assert!(write(&target, "replacement").is_err());
        assert!(write(&plain, "replacement").is_err());
        assert!(enable_with(&dir, wrong).is_err());
        assert!(held_key_for(&dir).is_none());
        assert!(remove_file(&target).is_err());
        assert_eq!(fs::read(marker_path(&dir)).unwrap(), marker);
        assert_eq!(fs::read(&target).unwrap(), original);
        assert_eq!(fs::read(&plain).unwrap(), b"plain");
        fs::remove_file(marker_path(&dir)).unwrap();
        unlock(dir.clone(), Some(wrong));
        assert!(!marker_path(&dir).exists());
        unlock(dir.clone(), Some(KEY));
        assert!(!status(&dir).locked);
        assert_eq!(read(&target).unwrap(), b"original");
        assert_eq!(read(&plain).unwrap(), b"plain");
    }
    fs::write(root.join("finished"), []).unwrap();
}

#[test]
fn old_live_runs_require_the_original_key_without_enabling_full_encryption() {
    let dir = tempfile::tempdir().unwrap();
    finish(client(dir.path(), "live run"));
    assert!(dir.path().join("finished").exists());
}

fn live_run(root: &Path) {
    let run = root.join("chat/live-runs/r1/run.json");
    let log = run.with_file_name("events.jsonl");
    fs::create_dir_all(run.parent().unwrap()).unwrap();
    enable_with(root, KEY).unwrap();
    write(&run, "record").unwrap();
    let line = seal_line(&log, "{}").unwrap();
    fs::write(&log, format!("{{}}\n{line}\n")).unwrap();
    disable_and_hold(root).unwrap();
    let original = fs::read(&run).unwrap();
    assert!(original.starts_with(MAGIC));
    for missing in [false, true] {
        if missing {
            fs::remove_file(marker_path(root)).unwrap();
        }
        assert!(!marker(root).enabled);
        unlock(root.to_owned(), None);
        let state = status(root);
        assert!(!state.enabled && !state.locked);
        let notes = root.join("chat/notes");
        write(&notes, "ordinary").unwrap();
        assert_eq!(fs::read(notes).unwrap(), b"ordinary");
        assert!(!can_create_key(root).unwrap());
        assert!(write(&run, "replacement").is_err());
        assert!(remove_file(&run).is_err());
        assert!(seal_line(&log, "{}").is_err());
        assert_eq!(fs::read(&run).unwrap(), original);
    }
    // A mixed log may be the only remaining evidence of the original key.
    fs::remove_file(&run).unwrap();
    assert!(!can_create_key(root).unwrap());
    assert!(enable_with(root, [42; 32]).is_err());
    unlock(root.to_owned(), Some(KEY));
    assert_eq!(open_line(&line).unwrap(), "{}");
    assert!(!marker(root).enabled);
    fs::write(root.join("finished"), []).unwrap();
}

fn window(root: &Path) {
    unlock(root.to_path_buf(), Some(KEY));
    let notes = root.join("chat/notes");
    write(&notes, "initial").unwrap();
    let converter = with_stored_bytes(&notes, b"updated", |bytes| {
        let tmp = notes.with_extension("tmp");
        fs::write(&tmp, bytes)?;
        let mut child = client(root, "enable during save");
        let deadline = Instant::now() + Duration::from_secs(10);
        while !root.join("ready").exists() {
            assert!(child.0.try_wait()?.is_none());
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(10));
        }
        fs::rename(tmp, &notes)?;
        Ok(child)
    })
    .unwrap();
    finish(converter);
    assert!(is_sealed(&notes));
    assert_eq!(read_to_string(&notes).unwrap(), "updated");

    // The window started with encryption off. It must see both directions of
    // a switch change without restarting, for files and for individual lines.
    assert!(is_unlocked_for(root));
    write(&notes, "latest").unwrap();
    assert!(is_sealed(&notes));
    let log = root.join("chat/live-runs/test/events.jsonl");
    assert!(!seal_line(&log, "{}").unwrap().starts_with('{'));
    fs::remove_file(marker_path(root)).unwrap();
    assert!(write(&notes, "unsafe").is_err());
    assert!(seal_for(&root.join("chat/new"), b"unsafe").is_err());
    fs::write(root.join("chat/leftover"), "unfinished").unwrap();
    finish(client(root, "recover"));
    assert!(is_unlocked_for(root));
    assert!(is_sealed(&root.join("chat/new")));
    assert!(is_sealed(&root.join("chat/leftover")));
    assert_eq!(read_to_string(root.join("chat/new")).unwrap(), "recovered");
    finish(client(root, "disable"));
    assert!(!is_unlocked_for(root));
    assert_eq!(fs::read_to_string(&notes).unwrap(), "latest");
    write(&notes, "after disable").unwrap();
    assert_eq!(fs::read_to_string(&notes).unwrap(), "after disable");
    assert_eq!(seal_line(&log, "{}").unwrap(), "{}");

    // A client which started without the key in an off profile may no longer
    // write ordinary data after another process enables encryption.
    unlock(root.to_path_buf(), None);
    write(&notes, "before enable").unwrap();
    finish(client(root, "enable"));
    assert!(status(root).locked);
    assert!(write(&notes, "unsafe").is_err());
    assert!(seal_line(&log, "{}").is_err());
    assert!(is_sealed(&notes));
    unlock(root.to_path_buf(), Some(KEY));
    assert_eq!(read_to_string(&notes).unwrap(), "before enable");

    // Whichever process wins each lock acquisition, a conversion must preserve
    // the last completed update to every file, including its on-disk mode.
    let paths: Vec<_> = (0..12).map(|i| root.join(format!("chat/n{i}"))).collect();
    for path in &paths {
        write(path, "before").unwrap();
    }
    let toggler = client(root, "toggle");
    for revision in 0..8 {
        for path in &paths {
            write(path, format!("revision {revision}")).unwrap();
        }
    }
    finish(toggler);
    assert!(is_unlocked_for(root));
    for path in &paths {
        assert!(is_sealed(path));
        assert_eq!(read_to_string(path).unwrap(), "revision 7");
    }
    fs::write(root.join("finished"), []).unwrap();
}
