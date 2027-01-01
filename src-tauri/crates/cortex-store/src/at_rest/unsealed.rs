//! Plain files where Cortex keeps encrypted ones. While encryption is being turned on they are
//! what is left to encrypt. Once that is finished Cortex writes none, so one that is there came
//! from somewhere else (a backup of before, most often) and waits for the person.

use std::io;
use std::path::{Component, Path, PathBuf};

use serde::Serialize;

use super::{
    covered_or_why_not, held_key_for, mode_lock, not_converted, read_marker, replace, save_mark,
    seal, sealed_header, sealed_path, Marker, KEYS,
};

/// Under the settings folder, encrypted, and never asked about: what Cortex first writes in the
/// clear, or did before, and says nothing of the person or is gone after its run.
const NOT_ASKED: &[&str] = &[
    "chat/activity-days.incomplete",
    "chat/audit/temporary",
    "chat/repos/ports.lock",
    "chat/restore-points",
    "chat/wikipedia-wait.json",
    "chat/workbench",
];

/// A file that could not be encrypted, and why.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Failed {
    /// From the settings folder, with `/`.
    pub path: String,
    pub reason: String,
}

/// What the last start, or turning encryption on, did with the plain files.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Sealed {
    pub encrypted: usize,
    pub failed: Vec<Failed>,
    /// Plain files that came after everything was encrypted.
    pub waiting: Vec<String>,
}

impl Sealed {
    /// How many files were encrypted, or that not all of them could be.
    pub(super) fn all(self) -> Result<usize, String> {
        match self.failed.first() {
            None => Ok(self.encrypted),
            Some(first) => Err(format!(
                "{} could not be encrypted, the first is {}: {}",
                self.failed.len(),
                first.path,
                first.reason
            )),
        }
    }
}

/// Whether `path` is a file that Cortex itself writes encrypted while encryption is on.
pub(super) fn is_ours(root: &Path, path: &Path) -> bool {
    let Ok(rel) = path.strip_prefix(root) else {
        return false;
    };
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    // What a save that was cut short left is read by nothing.
    let temporary = name.ends_with(".tmp") || name.starts_with(".tmp");
    rel.starts_with("chat")
        && sealed_path(root, path, true)
        && !not_converted(root, path)
        && !NOT_ASKED.iter().any(|p| rel.starts_with(p))
        && !temporary
        && !crate::data_folder::SYSTEM_FILES.contains(&&*name)
}

/// A file that only keeps two writers apart (`file_lock::one_at_a_time`). It holds nothing, and
/// encrypting it would put another file in its place, which no longer keeps them apart.
pub(super) fn is_lock(path: &Path) -> bool {
    path.extension().is_some_and(|ext| ext == "lock")
        && std::fs::metadata(path).is_ok_and(|m| m.len() == 0)
}

fn is_finished(root: &Path) -> io::Result<bool> {
    Ok(read_marker(root)?.is_some_and(|m| m.enabled && m.finished))
}

/// Whether there is a file at `path` that holds something and is not encrypted. An empty one says
/// nothing, and is what a reader sees of a file that is being written.
fn is_plain(path: &Path) -> io::Result<bool> {
    let gone = |e: &io::Error| e.kind() == io::ErrorKind::NotFound;
    match std::fs::metadata(path) {
        Ok(m) if !m.is_file() || m.len() == 0 => return Ok(false),
        Err(e) if gone(&e) => return Ok(false),
        Err(e) => return Err(e),
        Ok(_) => {}
    }
    match sealed_header(path) {
        Err(e) if gone(&e) => Ok(false),
        sealed => Ok(!sealed?),
    }
}

/// Whether the file at `path` waits for the person. The mark is read on both sides of the file:
/// the switch may be changing meanwhile, and writes it before the first file and after the last.
pub(super) fn waits_in(root: &Path, path: &Path) -> io::Result<bool> {
    Ok(is_ours(root, path) && is_finished(root)? && is_plain(path)? && is_finished(root)?)
}

/// The same for a path in any open or locked profile; `false` outside them.
pub fn waits(path: &Path) -> io::Result<bool> {
    let root = KEYS.read().unwrap().profile(path).map(Path::to_path_buf);
    root.map_or(Ok(false), |root| waits_in(&root, path))
}

/// Fails for a file that waits for the person.
pub fn check(path: &Path) -> io::Result<()> {
    match waits(path)? {
        true => Err(refused()),
        false => Ok(()),
    }
}

/// A refusal reads as a damaged file: kept as it is, and never taken for a missing one.
pub(super) fn refused() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "this file is not encrypted and the others are, so it was left as it is; Settings → Privacy says what to do",
    )
}

fn named(root: &Path, path: &Path) -> String {
    let rel = path.strip_prefix(root).unwrap_or(path);
    let parts: Vec<_> = rel.iter().map(|part| part.to_string_lossy()).collect();
    parts.join("/")
}

/// The files that wait for the person now.
pub(super) fn waiting(root: &Path, files: &[PathBuf]) -> Vec<String> {
    let waits = |path: &&PathBuf| waits_in(root, path).unwrap_or(false);
    files.iter().filter(waits).map(|p| named(root, p)).collect()
}

/// With the mode lock held, encrypts the files left in the clear, and once none of Cortex's own is
/// left, records it. After that those of Cortex are left as they are. One that fails does not stop
/// the others. Never rewrites a snapshot of an already sealed audit segment.
pub(super) fn seal_plain_files(root: &Path, key: &[u8; 32], all: bool) -> io::Result<Sealed> {
    let finished = all && is_finished(root)?;
    let mut done = Sealed::default();
    let mut left = false;
    for file in covered_or_why_not(root, all) {
        let (path, sealed) = match file {
            Ok(path) => {
                let sealed = match finished.then(|| waits_in(root, &path)) {
                    Some(Ok(true)) => {
                        done.waiting.push(named(root, &path));
                        continue;
                    }
                    Some(Err(e)) => Err(e),
                    _ => seal_file(&path, key),
                };
                (path, sealed)
            }
            Err((path, e)) => (path, Err(e)),
        };
        match sealed {
            Ok(true) if is_ours(root, &path) => done.encrypted += 1,
            Ok(_) => {}
            // An audit pending head can be promoted after enumeration.
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => {
                // One that is never asked about is said too, but does not keep the conversion
                // open: files from elsewhere would then be encrypted without asking.
                let ours = is_ours(root, &path);
                left |= ours;
                if !ours && !all {
                    log::warn!("{} was not encrypted: {e}", path.display());
                    continue;
                }
                done.failed.push(Failed {
                    path: named(root, &path),
                    reason: e.to_string(),
                });
            }
        }
    }
    if all && !finished && !left {
        let mark = Marker {
            finished: true,
            ..read_marker(root)?.unwrap_or_default()
        };
        if let Err(e) = save_mark(root, &mark) {
            done.failed.push(Failed {
                path: named(root, &super::marker_path(root)),
                reason: e.to_string(),
            });
        }
    }
    Ok(done)
}

/// Encrypts the file at `path` if it is not; whether it did.
fn seal_file(path: &Path, key: &[u8; 32]) -> io::Result<bool> {
    if sealed_header(path)? {
        return Ok(false);
    }
    let data = std::fs::read(path)?;
    if data.starts_with(super::MAGIC) {
        return Ok(false);
    }
    replace(path, &seal(key, &data)?)?;
    Ok(true)
}

/// The person chose to use the files at `paths`, as [`Sealed::waiting`] names them: encrypts them.
/// One that does not wait is left alone.
pub fn accept(root: &Path, paths: &[String]) -> Result<usize, String> {
    let _mode = mode_lock(root).map_err(|e| e.to_string())?;
    let key = held_key_for(root)
        .ok_or("The key is not available, so the files cannot be encrypted. Nothing changed.")?;
    let mut accepted = 0;
    let mut failed = Vec::new();
    for rel in paths {
        let path = root.join(rel);
        let inside = Path::new(rel)
            .components()
            .all(|part| matches!(part, Component::Normal(_)));
        let is_file = || std::fs::symlink_metadata(&path).is_ok_and(|m| m.is_file());
        if !inside || !is_file() || !waits_in(root, &path).unwrap_or(false) {
            continue;
        }
        match seal_file(&path, &key) {
            Ok(_) => accepted += 1,
            Err(e) => failed.push(format!("{rel}: {e}")),
        }
    }
    match failed.is_empty() {
        true => Ok(accepted),
        false => Err(failed.join("; ")),
    }
}

/// Copies a file to another place in the profile. Where encryption is on, the copy of a file that
/// Cortex encrypts is encrypted, also when the file is not yet.
pub fn copy(from: &Path, to: &Path) -> io::Result<()> {
    check(from)?;
    let ours = KEYS
        .read()
        .unwrap()
        .profile(from)
        .is_some_and(|root| is_ours(root, from));
    if !ours || sealed_header(from)? {
        return std::fs::copy(from, to).map(drop);
    }
    super::write(to, std::fs::read(from)?)
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::plain::{OF_PROGRAMS, PLAIN};
    use super::super::*;
    use super::*;
    use std::fs;

    const KEY: [u8; 32] = [23; 32];
    const NOTES: &str = "chat/memories.json";

    /// The key is process-wide: runs the test `name` alone in a process of its own.
    fn alone(name: &str) -> bool {
        alone_in("unsealed", name)
    }

    pub(in crate::at_rest) fn alone_in(module: &str, name: &str) -> bool {
        if std::env::var_os("CORTEX_UNSEALED_TEST").is_some() {
            return true;
        }
        let name = format!("at_rest::{module}::tests::{name}");
        let ran = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", &name])
            .env("CORTEX_UNSEALED_TEST", "1")
            .status()
            .unwrap();
        assert!(ran.success());
        false
    }

    /// An encrypted profile with one file, and that file.
    fn encrypted() -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        enable_with(dir.path(), KEY).unwrap();
        let notes = dir.path().join(NOTES);
        write(&notes, "ours").unwrap();
        (dir, notes)
    }

    #[test]
    fn a_plain_file_in_an_encrypted_profile_waits_for_the_person() {
        if !alone("a_plain_file_in_an_encrypted_profile_waits_for_the_person") {
            return;
        }
        let (dir, notes) = encrypted();
        let root = dir.path();
        fs::write(&notes, "from elsewhere").unwrap();
        for start in 0..2 {
            let refused = read(&notes).unwrap_err();
            assert_eq!(refused.kind(), io::ErrorKind::InvalidData, "start {start}");
            assert!(!crate::error::StoreError::read(&notes, refused).is_locked());
            assert!(write(&notes, "replacement").is_err());
            assert!(remove_file(&notes).is_err());
            assert_eq!(fs::read(&notes).unwrap(), b"from elsewhere");
            assert_eq!(status(root).waiting, [NOTES]);
            // Neither a start nor turning on what is on decides for the person.
            unlock(root.to_owned(), Some(KEY));
            enable_with(root, KEY).unwrap();
        }
        // The rest goes on.
        let other = root.join("chat/projects.json");
        write(&other, "[]").unwrap();
        assert_eq!(read(&other).unwrap(), b"[]");

        // Only what was shown is accepted, and only in the folder.
        fs::write(&other, "later").unwrap();
        let outside = dir.path().join("chat/../elsewhere");
        fs::write(&outside, "x").unwrap();
        let shown = [NOTES.to_string(), "chat/../elsewhere".into()];
        assert_eq!(accept(root, &shown).unwrap(), 1);
        assert_eq!(read(&notes).unwrap(), b"from elsewhere");
        assert!(fs::read(&notes).unwrap().starts_with(MAGIC));
        assert_eq!(fs::read(&outside).unwrap(), b"x");
        assert_eq!(status(root).waiting, ["chat/projects.json"]);
        write(&notes, "changed").unwrap();
        assert_eq!(read(&notes).unwrap(), b"changed");

        // Without the key it is refused too, and cannot be accepted.
        unlock(root.to_owned(), None);
        assert_eq!(read(&other).unwrap_err().kind(), io::ErrorKind::InvalidData);
        assert!(accept(root, &["chat/projects.json".into()]).is_err());
        assert_eq!(fs::read(&other).unwrap(), b"later");
    }

    #[test]
    fn files_of_programs_and_empty_ones_are_not_asked_about() {
        if !alone("files_of_programs_and_empty_ones_are_not_asked_about") {
            return;
        }
        let (dir, notes) = encrypted();
        let root = dir.path();
        fs::write(&notes, "").unwrap();
        assert_eq!(read(&notes).unwrap(), b"");
        write(&notes, "again").unwrap();
        for rel in OF_PROGRAMS.iter().chain(PLAIN).chain(NOT_ASKED) {
            let path = root.join(rel);
            if path.exists() {
                continue;
            }
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, "kept by a program").unwrap();
            assert_eq!(read(&path).unwrap(), b"kept by a program", "{rel}");
        }
        for rel in ["chat/.save-1.tmp", "chat/.DS_Store", "evals/suite.json"] {
            let path = root.join(rel);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, "x").unwrap();
            assert_eq!(read(&path).unwrap(), b"x", "{rel}");
        }
        assert!(status(root).waiting.is_empty());
    }

    /// What becomes of each kind of file when encryption is turned on over it, and of one that
    /// something else puts there later. Nothing of Cortex's stays plain without a word.
    #[test]
    fn each_kind_of_file_has_its_rule() {
        if !alone("each_kind_of_file_has_its_rule") {
            return;
        }
        let asked = [
            "chat/artifact-store/a.json",
            "chat/conversations/c.json",
            "chat/packages/list.gz",
            "chat/packages/state.json",
            "chat/project-notes/a.json",
            "chat/sync-kept/0123/chat/memories.json",
            "chat/sync-kept/artifacts/0123/manifest.json",
            "chat/sync-state.json",
            "chat/sync.json",
        ];
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let put = |rel: &str| {
            let path = root.join(rel);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, "words").unwrap();
        };
        let inside = |rel: &&str| match Path::new(rel).extension() {
            Some(_) => rel.to_string(),
            None => format!("{rel}/a.json"),
        };
        let not_asked: Vec<String> = NOT_ASKED.iter().map(inside).collect();
        // From the middle: some disks list files as they were made, others the newest first.
        let of_programs = || OF_PROGRAMS.iter().copied();
        let of_cortex = || not_asked.iter().map(String::as_str);
        let mixed = || asked[4..].iter().chain(&asked[..4]).copied();
        let all = || mixed().chain(of_programs()).chain(of_cortex());
        all().for_each(put);
        enable_with(root, KEY).unwrap();
        for rel in asked.into_iter().chain(of_cortex()) {
            assert!(is_sealed(&root.join(rel)), "{rel}");
        }
        for _ in 0..2 {
            all().for_each(put);
            unlock(root.to_owned(), Some(KEY));
            assert_eq!(status(root).waiting, asked);
            assert!(of_cortex().all(|rel| is_sealed(&root.join(rel))));
            for rel in of_programs() {
                assert_eq!(fs::read(root.join(rel)).unwrap(), b"words", "{rel}");
            }
        }
    }

    /// What only keeps two writers apart holds nothing. Encrypted, it would be another file, and a
    /// writer that holds the old one would no longer keep the others out.
    #[test]
    fn a_lock_is_neither_encrypted_nor_counted() {
        if !alone("a_lock_is_neither_encrypted_nor_counted") {
            return;
        }
        let (dir, _) = encrypted();
        let root = dir.path();
        let files = [
            "chat/providers.json",
            "chat/openapi/servers.json",
            "chat/libraries/one/library.json",
        ];
        for file in files {
            crate::file_lock::one_at_a_time(&root.join(file), || ()).unwrap();
        }
        let before = status(root);
        unlock(root.to_owned(), Some(KEY));
        let now = status(root);
        assert_eq!((before.plain, now.plain, now.encrypted_at_start), (0, 0, 0));
        for file in files {
            let lock = root.join(file).with_extension("lock");
            assert_eq!(fs::read(lock).unwrap(), b"", "{file}");
        }
    }

    #[test]
    fn a_conversion_that_stopped_is_finished_at_the_next_start() {
        if !alone("a_conversion_that_stopped_is_finished_at_the_next_start") {
            return;
        }
        let (dir, notes) = encrypted();
        let root = dir.path();
        // As it is when it stops halfway, and as a Cortex from before this record left it.
        for mark in [
            r#"{"enabled":true,"finished":false}"#,
            r#"{"enabled":true}"#,
        ] {
            fs::write(marker_path(root), mark).unwrap();
            fs::write(&notes, "left to encrypt").unwrap();
            assert_eq!(read(&notes).unwrap(), b"left to encrypt");
            assert!(status(root).waiting.is_empty());
            unlock(root.to_owned(), Some(KEY));
            assert!(fs::read(&notes).unwrap().starts_with(MAGIC));
            assert_eq!(read(&notes).unwrap(), b"left to encrypt");
            assert_eq!(status(root).encrypted_at_start, 1);
            assert!(read_marker(root).unwrap().unwrap().finished);
            unlock(root.to_owned(), Some(KEY));
            assert_eq!(status(root).encrypted_at_start, 0);
        }
        // Off, plain files are what there is; on again, they are encrypted.
        disable_and_hold(root).unwrap();
        fs::write(&notes, "written while off").unwrap();
        assert_eq!(read(&notes).unwrap(), b"written while off");
        enable_with(root, KEY).unwrap();
        assert_eq!(read(&notes).unwrap(), b"written while off");
        assert!(status(root).waiting.is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn a_file_that_cannot_be_encrypted_is_named_and_stops_no_other() {
        use std::os::unix::fs::PermissionsExt as _;
        if !alone("a_file_that_cannot_be_encrypted_is_named_and_stops_no_other") {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let files = ["chat/a.json", "chat/kept/b.json", "chat/z.json"].map(|f| root.join(f));
        for file in &files {
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, "plain").unwrap();
        }
        let kept = files[1].parent().unwrap();
        fs::set_permissions(kept, fs::Permissions::from_mode(0o500)).unwrap();
        if fs::write(kept.join("probe"), "").is_ok() {
            return; // An administrator can write anywhere.
        }
        let error = enable_with(root, KEY).unwrap_err();
        assert!(error.contains("chat/kept/b.json"), "{error}");
        for _ in 0..2 {
            assert!(is_sealed(&files[0]) && is_sealed(&files[2]));
            assert_eq!(read(&files[1]).unwrap(), b"plain");
            assert!(write(files[1].with_file_name("new.json"), "x").is_err());
            let now = status(root);
            assert_eq!(now.failed.len(), 1);
            assert_eq!(now.failed[0].path, "chat/kept/b.json");
            assert!(now.waiting.is_empty() && !read_marker(root).unwrap().unwrap().finished);
            unlock(root.to_owned(), Some(KEY));
        }
        // Nor does it hide a file that waits.
        fs::set_permissions(kept, fs::Permissions::from_mode(0o700)).unwrap();
        unlock(root.to_owned(), Some(KEY));
        fs::write(&files[0], "from elsewhere").unwrap();
        fs::set_permissions(kept, fs::Permissions::from_mode(0o000)).unwrap();
        assert_eq!(status(root).waiting, ["chat/a.json"]);
        fs::set_permissions(kept, fs::Permissions::from_mode(0o700)).unwrap();
        accept(root, &["chat/a.json".into()]).unwrap();
        assert!(is_sealed(&files[1]) && status(root).failed.is_empty());
        assert!(read_marker(root).unwrap().unwrap().finished);
    }

    #[cfg(unix)]
    #[test]
    fn a_file_that_is_never_asked_about_is_named_when_it_cannot_be_encrypted() {
        use std::os::unix::fs::PermissionsExt as _;
        if !alone("a_file_that_is_never_asked_about_is_named_when_it_cannot_be_encrypted") {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let left = root.join("chat/workbench/run-1.env");
        let folder = left.parent().unwrap();
        fs::create_dir_all(folder).unwrap();
        fs::write(&left, "TOKEN=x").unwrap();
        fs::set_permissions(folder, fs::Permissions::from_mode(0o500)).unwrap();
        if fs::write(folder.join("probe"), "").is_ok() {
            return; // An administrator can write anywhere.
        }
        assert!(enable_with(root, KEY).is_err());
        // The rest is finished: a file from elsewhere still waits for the person.
        fs::write(root.join(NOTES), "from elsewhere").unwrap();
        for _ in 0..2 {
            let now = status(root);
            assert_eq!(now.failed.len(), 1);
            assert_eq!(now.failed[0].path, "chat/workbench/run-1.env");
            assert_eq!(now.waiting, [NOTES]);
            unlock(root.to_owned(), Some(KEY));
        }
        fs::set_permissions(folder, fs::Permissions::from_mode(0o700)).unwrap();
        unlock(root.to_owned(), Some(KEY));
        assert!(is_sealed(&left) && status(root).failed.is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn a_start_that_cannot_record_that_all_is_encrypted_says_so() {
        use std::os::unix::fs::PermissionsExt as _;
        if !alone("a_start_that_cannot_record_that_all_is_encrypted_says_so") {
            return;
        }
        let (dir, _) = encrypted();
        let root = dir.path();
        let chat = root.join("chat");
        fs::write(marker_path(root), r#"{"enabled":true}"#).unwrap();
        fs::set_permissions(&chat, fs::Permissions::from_mode(0o500)).unwrap();
        if fs::write(chat.join("probe"), "").is_ok() {
            return; // An administrator can write anywhere.
        }
        unlock(root.to_owned(), Some(KEY));
        let failed = status(root).failed;
        fs::set_permissions(&chat, fs::Permissions::from_mode(0o700)).unwrap();
        assert_eq!(failed.len(), 1);
        assert_eq!(failed[0].path, "chat/encryption.json");
        unlock(root.to_owned(), Some(KEY));
        assert!(status(root).failed.is_empty() && is_finished(root).unwrap());
    }
}
