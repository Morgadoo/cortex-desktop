use super::*;

const NOW: &str = "2026-12-31T10:00:00Z";
/// Set in a process that a test starts: the root of its store, and what it does there.
const CHILD: &str = "CORTEX_TEST_STORE";
/// Somebody waits for the file.
static WAITED: AtomicBool = AtomicBool::new(false);

fn now() -> DateTime<Utc> {
    NOW.parse().unwrap()
}

fn sha256(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

fn announced(bytes: &[u8]) -> Checksum {
    Checksum::sha256(&sha256(bytes)).unwrap()
}

fn key(file: &str) -> FileKey {
    FileKey::of(&AskedFile {
        ecosystem: Ecosystem::Npm,
        name: "left".into(),
        version: "1.0.0".into(),
        file: file.into(),
        only_metadata: false,
    })
}

struct World {
    base: tempfile::TempDir,
    files: Files,
}

impl World {
    fn new() -> Self {
        let base = tempfile::tempdir().unwrap();
        let files = Files::new(base.path().join("packages"));
        Self { base, files }
    }

    fn root(&self) -> PathBuf {
        self.base.path().join("packages")
    }

    fn keep(&self, file: &str, bytes: &[u8]) -> Result<(), NotKept> {
        keep(&self.files, file, bytes, announced(bytes))
    }

    fn open(&self, file: &str, bytes: &[u8]) -> Kept {
        self.files
            .open(&key(file), &announced(bytes), now(), &WAITED)
            .unwrap()
    }

    fn path_of(&self, bytes: &[u8]) -> PathBuf {
        self.root().join("files/sha256").join(sha256(bytes))
    }

    /// Everything that is no folder, from the root.
    fn all(&self) -> Vec<PathBuf> {
        let mut found = Vec::new();
        let mut waiting = vec![self.root()];
        while let Some(at) = waiting.pop() {
            for entry in fs::read_dir(at).into_iter().flatten().flatten() {
                match entry.file_type().unwrap().is_dir() {
                    true => waiting.push(entry.path()),
                    false => found.push(entry.path()),
                }
            }
        }
        found
    }
}

fn keep(files: &Files, file: &str, bytes: &[u8], checksum: Checksum) -> Result<(), NotKept> {
    let mut incoming = files.receive(key(file), checksum, now())?;
    for part in bytes.chunks(7) {
        incoming.write(part)?;
    }
    incoming.keep()
}

fn whole(kept: Kept) -> Vec<u8> {
    let Kept::Whole { mut file, size } = kept else {
        panic!("{kept:?}");
    };
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).unwrap();
    assert_eq!(bytes.len() as u64, size);
    bytes
}

#[test]
fn a_file_is_kept_once_and_served_as_it_was() {
    let world = World::new();
    assert!(matches!(world.open("left-1.tgz", b"one"), Kept::NotHere));
    world.keep("left-1.tgz", b"one").unwrap();
    world.keep("left-1.tgz", b"one").unwrap();
    assert_eq!(whole(world.open("left-1.tgz", b"one")), b"one");
    // The file and what was first seen of it: nothing is left on its way in.
    assert_eq!(world.all().len(), 2);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let mode = |path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(world.path_of(b"one")), 0o444);
        assert_eq!(mode(world.root()), 0o700);
    }
}

#[test]
fn a_file_that_is_not_the_one_announced_is_not_kept() {
    let world = World::new();
    let kept = keep(&world.files, "left-1.tgz", b"other", announced(b"one"));
    assert!(matches!(kept, Err(NotKept::NotAsAnnounced)));
    let cut = keep(&world.files, "left-1.tgz", b"on", announced(b"one"));
    assert!(matches!(cut, Err(NotKept::NotAsAnnounced)));
    assert_eq!(world.all(), Vec::<PathBuf>::new());
}

#[test]
fn a_version_keeps_the_bytes_it_had_the_first_time() {
    let world = World::new();
    world.keep("left-1.tgz", b"one").unwrap();
    // The registry now announces, and sends, other bytes for the same file.
    let other = world.keep("left-1.tgz", b"other");
    assert!(matches!(other, Err(NotKept::ChangedSinceFirst)));
    assert!(matches!(
        world.open("left-1.tgz", b"other"),
        Kept::NotAsAnnounced
    ));
    assert_eq!(whole(world.open("left-1.tgz", b"one")), b"one");
    // Also when the file itself was removed meanwhile.
    fs::remove_file(world.path_of(b"one")).unwrap();
    assert!(matches!(world.open("left-1.tgz", b"one"), Kept::NotHere));
    let other = world.keep("left-1.tgz", b"other");
    assert!(matches!(other, Err(NotKept::ChangedSinceFirst)));
    // Another version may have any.
    world.keep("left-2.tgz", b"other").unwrap();
}

#[test]
fn of_two_that_see_a_file_first_only_one_is() {
    let folder = tempfile::tempdir().unwrap();
    for turn in 0..200 {
        let path = folder.path().join(format!("{turn}.json"));
        let start = std::sync::Barrier::new(4);
        let seen: Vec<String> = std::thread::scope(|scope| {
            let see = |n: u8| {
                let (path, start) = (&path, &start);
                scope.spawn(move || {
                    start.wait();
                    first_seen(path, key("left-1.tgz"), &sha256(&[n])).unwrap()
                })
            };
            let all: Vec<_> = (0..4).map(see).collect();
            all.into_iter().map(|one| one.join().unwrap()).collect()
        });
        assert!(seen.iter().all(|one| *one == seen[0]), "{seen:?}");
    }
}

#[test]
fn a_file_that_is_too_large_is_not_taken_in() {
    let world = World::new();
    let checksum = announced(b"one");
    let mut incoming = world
        .files
        .receive(key("left-1.tgz"), checksum, now())
        .unwrap();
    incoming.place.1 = LARGEST - 1;
    incoming.write(b"o").unwrap();
    assert!(matches!(incoming.write(b"n"), Err(NotKept::TooLarge)));
    drop(incoming);
    assert_eq!(world.all(), Vec::<PathBuf>::new());
}

#[cfg(unix)]
#[test]
fn a_file_changed_on_disk_is_never_served_and_can_come_again() {
    use std::os::unix::fs::PermissionsExt as _;
    let world = World::new();
    for change in [&b"0ne"[..], b"", b"one more"] {
        world.keep("left-1.tgz", b"one").unwrap();
        let path = world.path_of(b"one");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
        fs::write(&path, change).unwrap();
        // Looking takes nothing away: by then, the good one of another command may be there.
        for _ in 0..2 {
            assert!(matches!(world.open("left-1.tgz", b"one"), Kept::Damaged));
            assert!(path.exists());
        }
        world.keep("left-1.tgz", b"one").unwrap();
        assert_eq!(whole(world.open("left-1.tgz", b"one")), b"one");
    }
}

#[test]
fn a_damaged_record_of_the_first_time_is_written_again() {
    let world = World::new();
    world.keep("left-1.tgz", b"one").unwrap();
    let record = world.root().join("first");
    let record = fs::read_dir(record).unwrap().next().unwrap().unwrap();
    for text in ["", "{}", "{\"sha256\": \"../../../etc/passwd\"}"] {
        fs::write(record.path(), text).unwrap();
        assert!(matches!(world.open("left-1.tgz", b"one"), Kept::NotHere));
        world.keep("left-1.tgz", b"one").unwrap();
        assert_eq!(whole(world.open("left-1.tgz", b"one")), b"one");
    }
    // One that is whole and names a path is not followed.
    let first = First {
        key: key("left-1.tgz"),
        sha256: "../../../outside".into(),
    };
    let outside = world.base.path().join("outside");
    fs::write(&outside, b"one").unwrap();
    fs::write(record.path(), serde_json::to_vec(&first).unwrap()).unwrap();
    assert!(matches!(world.open("left-1.tgz", b"one"), Kept::NotHere));
    assert!(outside.exists());
}

#[cfg(unix)]
#[test]
fn a_link_is_neither_followed_nor_written_through() {
    use std::os::unix::fs::symlink;
    let world = World::new();
    let outside = world.base.path().join("outside");
    fs::write(&outside, b"one").unwrap();
    world.keep("left-1.tgz", b"one").unwrap();
    let path = world.path_of(b"one");
    // In the place of a file, even with the right contents.
    fs::remove_file(&path).unwrap();
    symlink(&outside, &path).unwrap();
    assert!(matches!(world.open("left-1.tgz", b"one"), Kept::Damaged));
    world.keep("left-1.tgz", b"one").unwrap();
    assert!(fs::symlink_metadata(&path).unwrap().is_file());
    assert_eq!(whole(world.open("left-1.tgz", b"one")), b"one");
    assert_eq!(fs::read(&outside).unwrap(), b"one");
    // In the place of each folder of the store.
    let elsewhere = world.base.path().join("elsewhere");
    fs::create_dir(&elsewhere).unwrap();
    for folder in ["files/sha256", "files", "incoming", "first", ""] {
        let at = world.root().join(folder);
        let aside = world.base.path().join("aside");
        fs::rename(&at, &aside).unwrap();
        symlink(&elsewhere, at.components().as_path()).unwrap();
        assert!(world.keep("left-2.tgz", b"two").is_err(), "{folder}");
        assert_eq!(fs::read_dir(&elsewhere).unwrap().count(), 0, "{folder}");
        fs::remove_file(at.components().as_path()).unwrap();
        fs::rename(&aside, &at).unwrap();
    }
    world.keep("left-2.tgz", b"two").unwrap();
}

#[test]
fn the_packages_take_no_more_than_their_limit() {
    let mut world = World::new();
    world.keep("left-1.tgz", b"one").unwrap();
    // Counted anew, as after another start.
    world.files = Files::new(world.root());
    world.files.most = 10;
    let too_much = world.keep("left-2.tgz", b"eight by");
    assert!(matches!(too_much, Err(NotKept::Full)), "{too_much:?}");
    // What did not enter takes nothing, and the same one again no more.
    world.keep("left-3.tgz", b"seven b").unwrap();
    let full = world.keep("left-4.tgz", b"x");
    assert!(matches!(full, Err(NotKept::Full)), "{full:?}");
    assert_eq!(whole(world.open("left-1.tgz", b"one")), b"one");
    world.files.most = 20;
    for _ in 0..3 {
        world.keep("left-3.tgz", b"seven b").unwrap();
    }
    let used = world.files.used.get().unwrap();
    assert_eq!(used.load(Ordering::Relaxed), 10);
}

#[test]
fn hashing_ends_when_nobody_waits_for_the_file() {
    let world = World::new();
    world.keep("left-1.tgz", b"one").unwrap();
    let (key, checksum) = (key("left-1.tgz"), announced(b"one"));
    let left = world
        .files
        .open(&key, &checksum, now(), &AtomicBool::new(true));
    assert!(left.is_err());
}

#[test]
fn a_file_says_when_it_was_last_used() {
    let world = World::new();
    world.keep("left-1.tgz", b"one").unwrap();
    let used = || fs::metadata(world.path_of(b"one")).unwrap().modified();
    assert_eq!(DateTime::<Utc>::from(used().unwrap()), now());
    let later = now() + TimeDelta::days(3);
    let kept = world
        .files
        .open(&key("left-1.tgz"), &announced(b"one"), later, &WAITED);
    assert!(matches!(kept, Ok(Kept::Whole { .. })));
    assert_eq!(DateTime::<Utc>::from(used().unwrap()), later);
}

#[test]
fn what_a_crash_left_goes_after_a_day_and_what_is_coming_stays() {
    let world = World::new();
    world.keep("left-1.tgz", b"one").unwrap();
    let time = |hours| (now() - TimeDelta::hours(hours)).into();
    for (name, hours) in [("left-by-a-crash", 25), ("still-coming", 1)] {
        let file = File::create(world.root().join("incoming").join(name)).unwrap();
        file.set_modified(time(hours)).unwrap();
    }
    world.keep("left-2.tgz", b"two").unwrap();
    let left: Vec<_> = fs::read_dir(world.root().join("incoming"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(left, ["still-coming"]);
}

/// This test program again, to run only [`the_other_process`].
#[cfg(unix)]
fn other_process(root: &Path, does: &str, first: &str) -> std::process::Command {
    let mut command = std::process::Command::new("sh");
    let program = std::env::current_exe().unwrap();
    command
        .args(["-c", &format!("{first} exec \"$0\" \"$@\"")])
        .arg(program)
        .args(["files::tests::the_other_process", "--exact", "--nocapture"])
        .env(CHILD, format!("{does}:{}", root.display()))
        .stdout(std::process::Stdio::piped());
    command
}

fn large() -> Vec<u8> {
    (0..400_000_u32).flat_map(u32::to_le_bytes).collect()
}

/// Does nothing unless another test started it.
#[test]
fn the_other_process() {
    let Ok(asked) = std::env::var(CHILD) else {
        return;
    };
    let (does, root) = asked.split_once(':').unwrap();
    let files = Files::new(root.into());
    let bytes = large();
    match does {
        "keep" => {
            for turn in 0..20 {
                keep(&files, "left-1.tgz", &bytes, announced(&bytes)).unwrap();
                keep(&files, &format!("{turn}.tgz"), b"one", announced(b"one")).unwrap();
                let kept = files.open(&key("left-1.tgz"), &announced(&bytes), now(), &WAITED);
                assert_eq!(whole(kept.unwrap()), bytes);
            }
        }
        "answers" => {
            let now = Utc::now();
            for _ in 0..40 {
                files
                    .keep_answer(Ecosystem::Npm, "left", &bytes, now)
                    .unwrap();
                let kept = files.answer(Ecosystem::Npm, "left", usize::MAX).unwrap();
                assert_eq!(kept.1, bytes);
            }
        }
        "no room for an answer" => {
            let noise: Vec<u8> = (0..20_000_u32)
                .flat_map(|n| Sha256::digest(n.to_le_bytes()))
                .collect();
            let now = Utc::now();
            assert!(files
                .keep_answer(Ecosystem::Npm, "left", &noise, now)
                .is_err());
            assert!(files.answer(Ecosystem::Npm, "left", 1).is_none());
        }
        "no room" => {
            let kept = keep(&files, "left-1.tgz", &bytes, announced(&bytes));
            assert!(matches!(kept, Err(NotKept::Disk(_))), "{kept:?}");
        }
        "half" => {
            let checksum = announced(&bytes);
            let mut incoming = files.receive(key("left-1.tgz"), checksum, now()).unwrap();
            incoming.write(&bytes[..bytes.len() / 2]).unwrap();
            println!("half way");
            std::thread::sleep(std::time::Duration::from_secs(60));
        }
        other => panic!("{other}"),
    }
}

#[cfg(unix)]
#[test]
fn several_processes_can_use_it_at_once() {
    let world = World::new();
    let started: Vec<_> = (0..4)
        .map(|_| other_process(&world.root(), "keep", "").spawn().unwrap())
        .collect();
    for process in started {
        let ended = process.wait_with_output().unwrap();
        assert!(ended.status.success(), "{ended:?}");
    }
    assert_eq!(whole(world.open("left-1.tgz", &large())), large());
    // Two contents, and what was first seen of 21 files.
    assert_eq!(world.all().len(), 23);
}

/// A limit on the size of a file stands for a full disk: writing fails half way in the same way.
#[cfg(unix)]
#[test]
fn a_disk_without_room_leaves_nothing_behind() {
    let world = World::new();
    let limit = "trap '' XFSZ; ulimit -f 100;";
    let ended = other_process(&world.root(), "no room", limit)
        .output()
        .unwrap();
    assert!(ended.status.success(), "{ended:?}");
    assert_eq!(world.all(), Vec::<PathBuf>::new());
    assert!(matches!(world.open("left-1.tgz", &large()), Kept::NotHere));
}

#[cfg(unix)]
#[test]
fn a_process_killed_half_way_leaves_no_file_to_serve() {
    use std::io::BufRead as _;
    let world = World::new();
    let mut process = other_process(&world.root(), "half", "").spawn().unwrap();
    let said = io::BufReader::new(process.stdout.take().unwrap());
    assert!(said.lines().any(|line| line.unwrap().contains("half way")));
    process.kill().unwrap();
    process.wait().unwrap();
    assert_eq!(world.all().len(), 1);
    assert!(matches!(world.open("left-1.tgz", &large()), Kept::NotHere));
    world.keep("left-1.tgz", &large()).unwrap();
    assert_eq!(whole(world.open("left-1.tgz", &large())), large());
}

/// An answer is there whole or not at all, whoever reads it at that moment.
#[cfg(unix)]
#[test]
fn several_processes_can_keep_one_answer() {
    let world = World::new();
    let started: Vec<_> = (0..4)
        .map(|_| other_process(&world.root(), "answers", "").spawn().unwrap())
        .collect();
    for process in started {
        let ended = process.wait_with_output().unwrap();
        assert!(ended.status.success(), "{ended:?}");
    }
    assert_eq!(world.all().len(), 1);
}

#[cfg(unix)]
#[test]
fn an_answer_for_which_there_is_no_room_leaves_nothing_behind() {
    let world = World::new();
    let limit = "trap '' XFSZ; ulimit -f 100;";
    let ended = other_process(&world.root(), "no room for an answer", limit).output();
    let ended = ended.unwrap();
    assert!(ended.status.success(), "{ended:?}");
    assert_eq!(world.all(), Vec::<PathBuf>::new());
}

#[cfg(unix)]
#[test]
fn a_folder_that_others_could_read_is_closed_to_them() {
    use std::os::unix::fs::PermissionsExt as _;
    let world = World::new();
    world.keep("left-1.tgz", b"one").unwrap();
    let all = ["", "files", "files/sha256", "first", "incoming"];
    for folder in all {
        let open = fs::Permissions::from_mode(0o755);
        fs::set_permissions(world.root().join(folder), open).unwrap();
    }
    world.keep("left-2.tgz", b"two").unwrap();
    for folder in all {
        let found = fs::metadata(world.root().join(folder)).unwrap();
        assert_eq!(found.permissions().mode() & 0o777, 0o700, "{folder}");
    }
}

#[test]
fn a_file_is_known_to_be_here_until_it_goes() {
    let world = World::new();
    assert!(!world.files.has(&key("left-1.tgz")));
    world.keep("left-1.tgz", b"one").unwrap();
    assert!(world.files.has(&key("left-1.tgz")) && !world.files.has(&key("left-2.tgz")));
    fs::remove_file(world.path_of(b"one")).unwrap();
    assert!(!world.files.has(&key("left-1.tgz")));
}
