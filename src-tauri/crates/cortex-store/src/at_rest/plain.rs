//! What stays plain under the settings folder, because something other than this module reads it
//! or holds it open. An earlier Cortex encrypted the files of other programs too, which could not
//! read them after that: the first start opens those again.

use std::io;
use std::path::{Path, PathBuf};

use super::apart::is_gone;
use super::replace::replace_when;
use super::{open, read_marker, save_mark, sealed_header, Marker};

/// Never sealed.
pub(super) const PLAIN: &[&str] = &[
    "chat/sandbox",
    // Locked for as long as a run lives, so not to be replaced either. Names only as hashes.
    "chat/sandbox-runs",
    "chat/agent-runs",
    "chat/encryption.json",
    // Activity history writers take an OS lock on this inode before saving.
    // Replacing it during conversion would split their lock across two files.
    "chat/activity-days.lock",
    "skills",
];

/// Never sealed either, and sealed by an earlier Cortex.
pub(super) const OF_PROGRAMS: &[&str] = &[
    // Coding agents that were installed from the catalogue.
    "chat/acp-bin",
    // The home of each agent, with the packages it installed.
    "chat/agent-envs",
    "chat/browser-profiles",
    // What Podman builds the image of the machines from, and the socket of each.
    "chat/machines",
    // SQLite reads these itself.
    "chat/traces.db",
    "chat/traces.db-journal",
    "chat/traces.db-shm",
    "chat/traces.db-wal",
    // Not all of the folder: a run that was cut short can leave its secrets there.
    "chat/workbench/Containerfile",
    "chat/workbench/build.log",
];

/// Whether the file or folder `rel`, from the settings folder, stays plain.
pub(super) fn stays_plain(rel: &Path) -> bool {
    PLAIN.iter().chain(OF_PROGRAMS).any(|p| rel.starts_with(p))
}

/// With the mode lock held, opens the files of other programs that an earlier Cortex sealed. Once:
/// when all of them are open, the mark says so. What fails is tried again at the next start.
pub(super) fn open_again(root: &Path, key: &[u8; 32]) -> io::Result<()> {
    let mark = read_marker(root)?.unwrap_or_default();
    if mark.programs_opened {
        return Ok(());
    }
    let mut files = Vec::new();
    for place in OF_PROGRAMS {
        for entry in walkdir::WalkDir::new(root.join(place)).follow_root_links(false) {
            match entry {
                Ok(e) if e.file_type().is_file() => files.push(Ok(e.into_path())),
                Err(e) if !is_gone(&e) => files.push(Err(e.into())),
                _ => {}
            }
        }
    }
    // A log before its database, which tells whose log it is: a start can be cut short in between.
    files.sort_by_key(|file| !file.as_ref().is_ok_and(|path| database_of(path).is_some()));
    let mut programs_opened = true;
    for file in files {
        if let Err(e) = file.and_then(|path| open_file(&path, key)) {
            programs_opened = false;
            eprintln!("cortex: a file of another program was not decrypted: {e}");
        }
    }
    save_mark(
        root,
        &Marker {
            programs_opened,
            ..mark
        },
    )
}

/// The SQLite database that `path` is the log or the index of.
fn database_of(path: &Path) -> Option<PathBuf> {
    let name = path.file_name()?.to_str()?;
    let database = ["-wal", "-shm", "-journal"]
        .iter()
        .find_map(|end| name.strip_suffix(end))?;
    Some(path.with_file_name(database))
}

fn open_file(path: &Path, key: &[u8; 32]) -> io::Result<()> {
    if !sealed_header(path)? {
        return Ok(());
    }
    if let Some(database) = database_of(path) {
        // A program made it anew. SQLite would write the old log over it, and passes over a
        // sealed one.
        if database.try_exists()? && !sealed_header(&database)? {
            return Ok(());
        }
    }
    let plain = open(key, &std::fs::read(path)?)?;
    replace_when(path, &plain, |new| {
        #[cfg_attr(not(unix), allow(unused_mut))]
        let mut mode = std::fs::metadata(path)?.permissions();
        #[cfg(unix)]
        if is_program(&plain) {
            use std::os::unix::fs::PermissionsExt as _;
            mode.set_mode(mode.mode() | 0o100);
        }
        std::fs::set_permissions(new, mode)?;
        match sealed_header(path)? {
            true => Ok(()),
            false => Err(io::Error::other("a program changed it meanwhile")),
        }
    })
}

/// Whether the system runs a file that starts like this: sealing it took away the mark that said so.
#[cfg(unix)]
fn is_program(bytes: &[u8]) -> bool {
    // A script, and the programs of Linux and of macOS.
    let starts = [
        &b"#!"[..],
        b"\x7fELF",
        b"\xcf\xfa\xed\xfe",
        b"\xca\xfe\xba\xbe",
    ];
    starts.iter().any(|start| bytes.starts_with(start))
}

#[cfg(all(test, unix))]
mod tests {
    use super::super::unsealed::tests::alone_in;
    use super::super::*;
    use super::*;
    use rusqlite::Connection;
    use std::fs;
    use std::os::unix::fs::{symlink, PermissionsExt as _};

    const KEY: [u8; 32] = [29; 32];
    const NOTES: &str = "chat/memories.json";
    const TOOL: &str = "chat/agent-envs/a1/.local/bin/tool";
    const DATABASE: &str = "chat/traces.db";

    fn put(root: &Path, rel: &str, bytes: &[u8], mode: u32) -> PathBuf {
        let path = root.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, bytes).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(mode)).unwrap();
        path
    }

    /// As an earlier Cortex left it.
    fn put_sealed(root: &Path, rel: &str, bytes: &[u8]) -> PathBuf {
        put(root, rel, &seal(&KEY, bytes).unwrap(), 0o600)
    }

    fn start(root: &Path) {
        unlock(root.to_owned(), Some(KEY));
        assert!(!is_locked(root) && lock_reason(root).is_none());
    }

    fn says(program: &Path) -> String {
        let out = std::process::Command::new(program).output().unwrap();
        String::from_utf8(out.stdout).unwrap()
    }

    fn rows(database: &Path) -> i64 {
        let open = Connection::open(database).unwrap();
        open.query_row("SELECT count(*) FROM t", [], |r| r.get(0))
            .unwrap()
    }

    /// The files of a database whose program was killed: one row in the file, two in its log.
    fn killed_database() -> [(&'static str, Vec<u8>); 3] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("t.db");
        let open = Connection::open(&path).unwrap();
        open.execute_batch(
            "PRAGMA journal_mode=WAL; CREATE TABLE t (x); INSERT INTO t VALUES (1);
             PRAGMA wal_checkpoint(TRUNCATE); INSERT INTO t VALUES (2); INSERT INTO t VALUES (3);",
        )
        .unwrap();
        ["", "-wal", "-shm"].map(|end| {
            let file = dir.path().join(format!("t.db{end}"));
            (end, fs::read(file).unwrap())
        })
    }

    #[test]
    fn a_start_leaves_the_files_of_other_programs_as_they_are() {
        let name = "a_start_leaves_the_files_of_other_programs_as_they_are";
        if !alone_in("plain", name) {
            return;
        }
        for on in [true, false] {
            let dir = tempfile::tempdir().unwrap();
            let root = dir.path();
            if on {
                enable_with(root, KEY).unwrap();
            }
            start(root);
            write(root.join(NOTES), "ours").unwrap();
            let tool = put(root, TOOL, b"#!/bin/sh\necho runs\n", 0o755);
            let link = tool.with_file_name("other");
            symlink("tool", &link).unwrap();
            let cookies = put(root, "chat/browser-profiles/a1/Cookies", b"theirs", 0o644);
            fs::create_dir_all(root.join("chat")).unwrap();
            let database = Connection::open(root.join(DATABASE)).unwrap();
            database
                .execute_batch(
                    "PRAGMA journal_mode=WAL; CREATE TABLE t (x); INSERT INTO t VALUES (1);",
                )
                .unwrap();
            for _ in 0..2 {
                start(root);
                write(root.join(NOTES), "ours still").unwrap();
                assert_eq!(says(&tool), "runs\n");
                assert_eq!(says(&link), "runs\n");
                assert_eq!(fs::read(&cookies).unwrap(), b"theirs");
                assert_eq!(
                    cookies.metadata().unwrap().permissions().mode() & 0o777,
                    0o644
                );
                // The one that is open goes on, and another program sees what it writes.
                let before = rows(&root.join(DATABASE));
                database.execute("INSERT INTO t VALUES (2)", []).unwrap();
                assert_eq!(rows(&root.join(DATABASE)), before + 1);
            }
            assert_eq!(is_sealed(&root.join(NOTES)), on);
            // A run that was cut short left these, with secrets.
            let left = put(root, "chat/workbench/run-1.env", b"TOKEN=x", 0o600);
            start(root);
            assert_eq!(is_sealed(&left), on);
        }
    }

    #[test]
    fn what_an_earlier_version_encrypted_comes_back_once() {
        if !alone_in("plain", "what_an_earlier_version_encrypted_comes_back_once") {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        enable_with(root, KEY).unwrap();
        let tool = put_sealed(root, TOOL, b"#!/bin/sh\necho runs\n");
        let link = tool.with_file_name("other");
        symlink("tool", &link).unwrap();
        let page = put_sealed(root, "chat/agent-envs/a1/page.txt", b"text");
        let newer = put(root, "chat/browser-profiles/a1/Cookies", b"newer", 0o600);
        for (end, bytes) in killed_database() {
            put_sealed(root, &format!("{DATABASE}{end}"), &bytes);
            // A program made this database anew.
            let old = format!("chat/browser-profiles/a1/History{end}");
            match end {
                "" => {
                    let made = Connection::open(root.join(old)).unwrap();
                    made.execute_batch("CREATE TABLE t (x); INSERT INTO t VALUES (9);")
                        .unwrap();
                }
                _ => drop(put_sealed(root, &old, &bytes)),
            }
        }
        start(root);
        assert_eq!(
            (says(&tool), says(&link)),
            ("runs\n".into(), "runs\n".into())
        );
        assert_eq!(fs::read(&page).unwrap(), b"text");
        assert_eq!(page.metadata().unwrap().permissions().mode() & 0o777, 0o600);
        assert_eq!(fs::read(&newer).unwrap(), b"newer");
        assert_eq!(rows(&root.join(DATABASE)), 3, "with what was in its log");
        assert_eq!(rows(&root.join("chat/browser-profiles/a1/History")), 1);
        assert!(read_marker(root).unwrap().unwrap().programs_opened);
        // Turning encryption off and on keeps the mark, and no later start looks again.
        disable_and_hold(root).unwrap();
        enable_with(root, KEY).unwrap();
        let later = put_sealed(root, "chat/agent-envs/a1/later", b"text");
        start(root);
        assert!(is_sealed(&later));
    }

    #[test]
    fn a_start_that_was_cut_short_goes_on_at_the_next_one() {
        if !alone_in(
            "plain",
            "a_start_that_was_cut_short_goes_on_at_the_next_one",
        ) {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        enable_with(root, KEY).unwrap();
        // The log is open already, and the database is not.
        for (end, bytes) in killed_database() {
            let rel = format!("{DATABASE}{end}");
            match end {
                "-wal" => put(root, &rel, &bytes, 0o600),
                _ => put_sealed(root, &rel, &bytes),
            };
        }
        // One that does not open stops no other, and is tried again.
        let page = put_sealed(root, "chat/agent-envs/a1/page.txt", b"text");
        let whole = fs::read(&page).unwrap();
        fs::write(&page, &whole[..whole.len() - 1]).unwrap();
        start(root);
        assert_eq!(rows(&root.join(DATABASE)), 3);
        assert!(is_sealed(&page));
        assert!(!read_marker(root).unwrap().unwrap().programs_opened);
        fs::write(&page, &whole).unwrap();
        start(root);
        assert_eq!(fs::read(&page).unwrap(), b"text");
        assert!(read_marker(root).unwrap().unwrap().programs_opened);
        let names = fs::read_dir(page.parent().unwrap()).unwrap();
        assert_eq!(names.count(), 1, "nothing is left beside it");
    }

    #[test]
    fn a_log_comes_before_its_database() {
        let wal = Path::new("/p/History-wal");
        assert_eq!(database_of(wal), Some("/p/History".into()));
        assert_eq!(database_of(Path::new("/p/History")), None);
        let mut order = [Path::new("/p/a"), wal];
        order.sort_by_key(|path| database_of(path).is_none());
        assert_eq!(order[0], wal);
    }
}
