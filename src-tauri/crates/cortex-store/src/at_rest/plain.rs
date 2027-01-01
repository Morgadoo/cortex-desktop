//! What stays plain under the settings folder, because something other than this module reads it
//! or holds it open. An earlier Cortex encrypted the files of other programs too, which could not
//! read them after that: those are opened again.

use std::collections::{BTreeMap, BTreeSet};
use std::io;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use super::apart::is_gone;
use super::replace::Beside;
use super::{open, read_marker, save_mark, sealed_header};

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

/// With the mode lock held, opens the files of other programs that an earlier Cortex sealed. When
/// all are open the mark says so, and a start looks only at the trace database: that Cortex, used
/// again, seals it too. `all` looks at every file. What fails is tried again at the next start.
pub(super) fn open_again(root: &Path, key: &[u8; 32], all: bool) -> io::Result<()> {
    let mut mark = read_marker(root)?.unwrap_or_default();
    let traces = || sealed_header(&root.join("chat/traces.db"));
    if !all && mark.programs_opened && matches!(traces(), Ok(false)) {
        return Ok(());
    }
    let (mut units, mut failed) = (BTreeMap::<_, BTreeSet<_>>::new(), Vec::new());
    for place in OF_PROGRAMS {
        for entry in walkdir::WalkDir::new(root.join(place)).follow_root_links(false) {
            match entry {
                Ok(e) if e.file_type().is_file() => {
                    let name = e.file_name().to_string_lossy();
                    // What a start that was cut short left beside another file.
                    if name.len() == 26 && name.starts_with(".rest-") && name.ends_with(".tmp") {
                        let _ = std::fs::remove_file(e.path());
                        continue;
                    }
                    let path = e.into_path();
                    let database = database_of(&path).unwrap_or_else(|| path.clone());
                    // SQLite makes the index anew over a sealed one.
                    let index = path.to_string_lossy().ends_with("-shm") && database.is_file();
                    // One that cannot be looked at holds back the others of its database.
                    if !index && !matches!(sealed_header(&path), Ok(false)) {
                        units.entry(database).or_default().insert(path);
                    }
                }
                Err(e) if !is_gone(&e) => failed.push(e.into()),
                _ => {}
            }
        }
    }
    // Withdrawn before the first change: if this is cut short, the next start goes on.
    if std::mem::take(&mut mark.programs_opened) && !units.is_empty() {
        save_mark(root, &mark)?;
    }
    let mut units = units.into_iter().peekable();
    while units.peek().is_some() {
        let (mut ready, mut size) = (Vec::new(), 0);
        while let Some((database, files)) = units.next_if(|_| size < AT_ONCE) {
            match written(&database, files, key, &mut size) {
                Ok(unit) => ready.push(unit),
                Err(e) => failed.push(e),
            }
        }
        match on_disk(root) {
            Ok(()) => ready
                .iter()
                .for_each(|unit| failed.extend(swap(unit, Beside::take_place).err())),
            Err(e) => failed.push(e),
        }
    }
    for e in &failed {
        eprintln!("cortex: a file of another program was not decrypted: {e}");
    }
    mark.programs_opened = failed.is_empty();
    save_mark(root, &mark)
}

/// How many bytes are written before they take their places: the disk has both for that long.
const AT_ONCE: usize = 64 << 20;

/// Waits until the disk has what was written: it is the only copy. Only Linux can wait for all at
/// once, and one by one takes minutes for the many small files of an agent's home; see [`written`].
fn on_disk(_root: &Path) -> io::Result<()> {
    #[cfg(target_os = "linux")]
    rustix::fs::syncfs(std::fs::File::open(_root.join("chat"))?)?;
    Ok(())
}

/// The SQLite database that `path` is the log or the index of.
fn database_of(path: &Path) -> Option<PathBuf> {
    let name = path.file_name()?.to_str()?;
    let database = ["-wal", "-shm", "-journal"]
        .iter()
        .find_map(|end| name.strip_suffix(end))?;
    Some(path.with_file_name(database))
}

/// The log or the index of `database`, by how its name ends.
#[cfg(unix)]
fn beside(database: &Path, end: &str) -> PathBuf {
    let mut path = database.as_os_str().to_owned();
    path.push(end);
    path.into()
}

/// The opened files of one database, or a single file, each beside the sealed one. The database is
/// the last. SQLite destroys a database that is open without its log, or the other way round, so
/// one that fails leaves all of them sealed.
fn written(
    database: &Path,
    mut files: BTreeSet<PathBuf>,
    key: &[u8; 32],
    size: &mut usize,
) -> io::Result<Vec<Beside>> {
    let last = files.take(database);
    // A program made it anew. SQLite would write the old log over it, and passes over a sealed one.
    if last.is_none() && database.is_file() && !sealed_header(database)? {
        return Ok(Vec::new());
    }
    // SQLite writes an open log over a sealed database, and deletes a sealed log, unless it cannot
    // write the database. It can again when the open one takes the place, now or at a later start.
    #[cfg(unix)]
    let has_log = || ["-wal", "-journal"].map(|end| beside(database, end).exists());
    #[cfg(unix)]
    let is_sealed = matches!(sealed_header(database), Ok(true));
    #[cfg(unix)]
    if last.is_some() && is_sealed && has_log().contains(&true) {
        std::fs::set_permissions(database, PermissionsExt::from_mode(0o400))?;
    }
    let write = |path: PathBuf| {
        let plain = open(key, &std::fs::read(&path)?)?;
        *size += plain.len();
        let of_sqlite = database_of(&path).is_some() || plain.starts_with(b"SQLite format 3");
        let new = Beside::write(&path, &plain, cfg!(not(target_os = "linux")) && of_sqlite)?;
        #[cfg_attr(not(unix), allow(unused_mut))]
        let mut mode = std::fs::metadata(&path)?.permissions();
        #[cfg(unix)]
        mode.set_mode(mode.mode() | if is_program(&plain) { 0o700 } else { 0o600 });
        std::fs::set_permissions(&new.tmp, mode)?;
        Ok(new)
    };
    files.into_iter().chain(last).map(write).collect()
}

/// Puts the new files in their places, the database last, or the sealed logs back.
fn swap(unit: &[Beside], take: impl Fn(&Beside) -> io::Result<()>) -> io::Result<()> {
    let logs = unit.iter().take(unit.len().saturating_sub(1));
    let old = logs.map(|log| Beside::keep(&log.path));
    let old = old.collect::<io::Result<Vec<_>>>()?;
    for (done, new) in unit.iter().enumerate() {
        let taken = match sealed_header(&new.path) {
            Ok(true) if done == old.len() => {
                index_can_be_written(&new.path).and_then(|()| take(new))
            }
            Ok(true) => take(new),
            Ok(false) => Err(io::Error::other("a program changed it meanwhile")),
            Err(e) => Err(e),
        };
        if let Err(e) = taken {
            old[..done].iter().try_for_each(&take)?;
            return Err(e);
        }
    }
    Ok(())
}

/// An index that SQLite made while the database was read-only is so too.
fn index_can_be_written(_database: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        let index = beside(_database, "-shm");
        if std::fs::symlink_metadata(&index).is_ok_and(|m| m.is_file()) {
            std::fs::set_permissions(index, PermissionsExt::from_mode(0o600))?;
        }
    }
    Ok(())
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
    use std::os::unix::fs::symlink;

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
        // With the mark, a start looks only at the statistics.
        let later = || put_sealed(root, "chat/agent-envs/a1/later", b"text");
        let traces = root.join(DATABASE);
        let plain = fs::read(&traces).unwrap();
        start(root);
        assert!(is_sealed(&later()));
        start(root);
        assert!(is_sealed(&later()));
        // An earlier version was used again and sealed both, or nothing can be known from them.
        for state in ["sealed", "missing", "closed"] {
            match state {
                "sealed" => drop(put_sealed(root, DATABASE, &plain)),
                "missing" => fs::remove_file(&traces).unwrap(),
                _ => drop(put(root, DATABASE, &plain, 0o000)),
            }
            let later = later();
            start(root);
            assert_eq!(fs::read(&later).unwrap(), b"text", "{state}");
        }
        fs::set_permissions(&traces, fs::Permissions::from_mode(0o600)).unwrap();
        start(root);
        // Turning encryption off or on looks at all of them.
        for on in [false, true] {
            let later = later();
            match on {
                true => enable_with(root, KEY).unwrap(),
                false => disable_and_hold(root).unwrap(),
            };
            assert_eq!(fs::read(&later).unwrap(), b"text", "on: {on}");
        }
        // The mark is withdrawn before the first change; when it cannot be, nothing changes.
        let (later, chat) = (later(), root.join("chat"));
        fs::set_permissions(&chat, fs::Permissions::from_mode(0o500)).unwrap();
        assert!(open_again(root, &KEY, true).is_err());
        fs::set_permissions(&chat, fs::Permissions::from_mode(0o700)).unwrap();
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
        let left = "chat/agent-envs/a1/.rest-0123456789abcdef.tmp";
        let left = put(root, left, b"x", 0o600);
        start(root);
        assert_eq!(fs::read(&page).unwrap(), b"text");
        assert!(read_marker(root).unwrap().unwrap().programs_opened);
        assert!(!left.exists());
        let names = fs::read_dir(page.parent().unwrap()).unwrap();
        assert_eq!(names.count(), 1, "nothing is left beside it");
    }

    /// An earlier Cortex stopped halfway: some of each kind is encrypted and some is not.
    #[test]
    fn both_kinds_are_finished_after_turning_on_was_cut_short() {
        let name = "both_kinds_are_finished_after_turning_on_was_cut_short";
        if !alone_in("plain", name) {
            return;
        }
        for statistics_sealed in [true, false] {
            let dir = tempfile::tempdir().unwrap();
            let root = dir.path();
            let notes = put(root, NOTES, b"ours", 0o600);
            let chat = put_sealed(root, "chat/conversations/c.json", b"a chat");
            let tool = put_sealed(root, TOOL, b"#!/bin/sh\necho runs\n");
            let cookies = put(root, COOKIES, b"theirs", 0o600);
            let mut in_use = None;
            for (end, bytes) in killed_database() {
                let rel = format!("{DATABASE}{end}");
                match statistics_sealed {
                    true => put_sealed(root, &rel, &bytes),
                    false => put(root, &rel, &bytes, 0o600),
                };
            }
            if !statistics_sealed {
                in_use = Some(Connection::open(root.join(DATABASE)).unwrap());
                assert_eq!(rows(&root.join(DATABASE)), 3);
            }
            let mark = br#"{"enabled":true,"finished":false}"#;
            put(root, "chat/encryption.json", mark, 0o600);
            start(root);
            assert!(is_sealed(&notes) && is_sealed(&chat));
            assert_eq!(read(&notes).unwrap(), b"ours");
            assert_eq!(read(&chat).unwrap(), b"a chat");
            assert_eq!(says(&tool), "runs\n");
            assert_eq!(fs::read(&cookies).unwrap(), b"theirs");
            if let Some(open) = in_use {
                open.execute("INSERT INTO t VALUES (4)", []).unwrap();
            }
            let more = i64::from(!statistics_sealed);
            assert_eq!(rows(&root.join(DATABASE)), 3 + more);
            let mark = read_marker(root).unwrap().unwrap();
            assert!(mark.enabled && mark.finished && mark.programs_opened);
            let now = status(root);
            assert!(now.waiting.is_empty() && now.failed.is_empty());
        }
    }

    #[test]
    fn a_log_comes_before_its_database() {
        let wal = Path::new("/p/History-wal");
        assert_eq!(database_of(wal), Some("/p/History".into()));
        assert_eq!(database_of(Path::new("/p/History")), None);
        let dir = tempfile::tempdir().unwrap();
        let paths = ["", "-wal"].map(|end| put_sealed(dir.path(), &format!("db{end}"), b"x"));
        let unit = written(&paths[0], paths.clone().into(), &KEY, &mut 0).unwrap();
        assert!(unit.iter().map(|new| &new.path).eq([&paths[1], &paths[0]]));
    }

    const COOKIES: &str = "chat/browser-profiles/a1/Cookies";

    /// The files of a database whose program was killed in the middle of its work, and the sum
    /// that SQLite reads from them.
    fn killed_at_work(wal: bool) -> (Vec<(&'static str, Vec<u8>)>, i64) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("t.db");
        let open = Connection::open(&path).unwrap();
        let mode = if wal { "WAL" } else { "DELETE" };
        open.execute_batch(&format!(
            "PRAGMA journal_mode={mode}; PRAGMA cache_size=2; CREATE TABLE t (x, y);
             WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<200)
             INSERT INTO t SELECT i, zeroblob(500) FROM n;"
        ))
        .unwrap();
        // What was done is only in the log; with a journal, what to undo is only there.
        let (work, ends, sum): (_, &[&'static str], _) = match wal {
            true => (
                "PRAGMA wal_checkpoint(TRUNCATE);",
                &["", "-wal", "-shm"],
                220_100,
            ),
            false => ("BEGIN;", &["", "-journal"], 20_100),
        };
        open.execute_batch(&format!("{work} UPDATE t SET x = x + 1000;"))
            .unwrap();
        let read = |end| fs::read(dir.path().join(format!("t.db{end}"))).unwrap();
        (ends.iter().map(|end| (*end, read(end))).collect(), sum)
    }

    fn sum(database: &Path) -> rusqlite::Result<i64> {
        let open = Connection::open(database)?;
        let whole: String = open.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
        assert_eq!(whole, "ok");
        open.query_row("SELECT sum(x) FROM t", [], |r| r.get(0))
    }

    #[test]
    fn a_database_and_its_log_are_opened_together_or_not_at_all() {
        let name = "a_database_and_its_log_are_opened_together_or_not_at_all";
        if !alone_in("plain", name) {
            return;
        }
        for wal in [true, false] {
            let (files, whole) = killed_at_work(wal);
            // The one that cannot be opened: none, the database, its log.
            for fails in [None, Some(0), Some(1), wal.then_some(2)] {
                let dir = tempfile::tempdir().unwrap();
                let root = dir.path();
                enable_with(root, KEY).unwrap();
                let paths: Vec<_> = files
                    .iter()
                    .map(|(end, bytes)| put_sealed(root, &format!("{COOKIES}{end}"), bytes))
                    .collect();
                let sealed = fails.map(|i| (&paths[i], fs::read(&paths[i]).unwrap()));
                if let Some((path, bytes)) = &sealed {
                    fs::write(path, &bytes[..bytes.len() - 1]).unwrap();
                }
                // The index has nothing of its own, and SQLite makes it anew.
                let kept = || paths[..2].iter().map(|p| fs::read(p).unwrap()).collect();
                let before: Vec<_> = kept();
                start(root);
                if let Some((path, bytes)) = &sealed {
                    // A program that comes before the next start.
                    if fails != Some(2) {
                        assert!(sum(&paths[0]).is_err());
                    }
                    let after: Vec<_> = kept();
                    // A damaged index holds nothing back.
                    let held = fails != Some(2);
                    assert_eq!(before == after, held, "wal {wal}, fails {fails:?}");
                    if !held {
                        assert_eq!(sum(&paths[0]), Ok(whole), "with a damaged index");
                        continue;
                    }
                    // It can be opened now; the database is still read-only.
                    let mode = path.metadata().unwrap().permissions();
                    fs::remove_file(path).unwrap();
                    fs::write(path, bytes).unwrap();
                    fs::set_permissions(path, mode).unwrap();
                    start(root);
                }
                assert_eq!(sum(&paths[0]), Ok(whole), "wal {wal}, fails {fails:?}");
            }
        }
    }

    #[test]
    fn a_database_beside_an_open_log_is_kept_until_it_can_be_opened() {
        for wal in [true, false] {
            let (files, whole) = killed_at_work(wal);
            let dir = tempfile::tempdir().unwrap();
            let root = dir.path();
            // An earlier version was cut short after the database and before its log.
            for (end, bytes) in &files[1..] {
                put(root, &format!("{COOKIES}{end}"), bytes, 0o600);
            }
            let sealed = seal(&KEY, &files[0].1).unwrap();
            let database = put(root, COOKIES, &sealed[..sealed.len() - 1], 0o600);
            open_again(root, &KEY, true).unwrap();
            // A program comes before a start that can open it.
            let _ = sum(&database);
            assert!(fs::read(&database).unwrap() == sealed[..sealed.len() - 1]);
            fs::remove_file(&database).unwrap();
            put(root, COOKIES, &sealed, 0o400);
            open_again(root, &KEY, true).unwrap();
            assert_eq!(sum(&database), Ok(whole), "wal {wal}");
            // One that is whole and cannot be read at that moment stays as it is.
            let mode = |mode| fs::set_permissions(&database, fs::Permissions::from_mode(mode));
            put(root, &format!("{COOKIES}{}", files[1].0), b"log", 0o600);
            mode(0o200).unwrap();
            open_again(root, &KEY, true).unwrap();
            assert_eq!(
                database.metadata().unwrap().permissions().mode() & 0o777,
                0o200
            );
            mode(0o600).unwrap();
            // One that a program made anew beside an old log stays as it is.
            put_sealed(root, &format!("{COOKIES}{}", files[1].0), &files[1].1);
            open_again(root, &KEY, true).unwrap();
            assert_eq!(
                database.metadata().unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
    }

    #[test]
    fn a_swap_that_stops_loses_nothing_when_a_program_comes_first() {
        for wal in [true, false] {
            let (files, whole) = killed_at_work(wal);
            for (stops, ends) in [(0, false), (0, true), (1, false), (1, true)] {
                let dir = tempfile::tempdir().unwrap();
                let root = dir.path();
                let paths: BTreeSet<_> = files
                    .iter()
                    .map(|(end, bytes)| put_sealed(root, &format!("{COOKIES}{end}"), bytes))
                    .filter(|path| !path.to_string_lossy().ends_with("-shm"))
                    .collect();
                // There may be no index: then a program makes one.
                let _ = fs::remove_file(root.join(format!("{COOKIES}-shm")));
                let database = root.join(COOKIES);
                let sealed = fs::read(&database).unwrap();
                let unit = written(&database, paths.clone(), &KEY, &mut 0).unwrap();
                let count = std::cell::Cell::new(0);
                let swapped = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    swap(&unit, |file| {
                        count.set(count.get() + 1);
                        match count.get() == stops + 1 {
                            // Cortex ends here, or the disk refuses this one.
                            true if ends => panic!("ends"),
                            true => Err(io::Error::other("refused")),
                            false => file.take_place(),
                        }
                    })
                }));
                assert!(!matches!(swapped, Ok(Ok(()))));
                drop(unit);
                if !ends {
                    assert!(paths.iter().all(|path| is_sealed(path)));
                }
                // A program comes before the next start, and can write nothing.
                let mode = || database.metadata().unwrap().permissions().mode() & 0o777;
                assert_eq!(mode(), 0o400);
                let program = Connection::open(&database).unwrap();
                let _ = program.query_row("SELECT sum(x) FROM t", [], |r| r.get::<_, i64>(0));
                assert!(program.execute_batch("CREATE TABLE z (a);").is_err());
                // It is killed there.
                std::mem::forget(program);
                assert_eq!(
                    fs::read(&database).unwrap(),
                    sealed,
                    "wal {wal}, stops {stops}"
                );
                open_again(root, &KEY, false).unwrap();
                assert_eq!(mode(), 0o600, "it can be written again");
                assert_eq!(
                    sum(&database),
                    Ok(whole),
                    "wal {wal}, stops {stops}, ends {ends}"
                );
                let writes = Connection::open(&database).unwrap();
                let made = writes.execute_batch("CREATE TABLE z (a);");
                assert_eq!(made, Ok(()), "wal {wal}, stops {stops}, ends {ends}");
            }
        }
    }
}
