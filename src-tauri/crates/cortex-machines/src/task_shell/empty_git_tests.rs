use std::os::fd::AsRawFd;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use super::super::{
    bwrap_args, environment, host_entry, keeper::tests::started, system_mounts, Checked, Keeper,
    Program, TaskShell,
};
use super::*;

struct Setup {
    _dir: tempfile::TempDir,
    folder: PathBuf,
    notes: PathBuf,
    cache: PathBuf,
}

fn setup() -> Setup {
    let dir = tempfile::tempdir().unwrap();
    let base = dir.path().canonicalize().unwrap();
    let at = |name: &str| base.join(name);
    for name in ["folder", "cache"] {
        std::fs::create_dir(at(name)).unwrap();
    }
    Setup {
        folder: at("folder"),
        notes: at("notes"),
        cache: at("cache"),
        _dir: dir,
    }
}

impl Setup {
    fn keep(&self) -> KeptGit {
        KeptGit::of(&self.folder, &self.folder, &self.notes)
            .unwrap()
            .unwrap()
    }

    fn git(&self) -> PathBuf {
        self.folder.join(".git")
    }

    fn noted(&self) -> usize {
        std::fs::read_dir(&self.notes).map_or(0, |notes| notes.count())
    }

    fn at(&self, name: &str) -> PathBuf {
        self.folder.with_file_name(name)
    }

    /// Gives the folder the name `to`, and its own name to another one.
    fn swap(&self, to: &str) -> PathBuf {
        let moved = self.at(to);
        std::fs::rename(&self.folder, &moved).unwrap();
        std::fs::create_dir(&self.folder).unwrap();
        moved
    }

    /// Starts `line` isolated in the folder; `None` where bubblewrap cannot run.
    fn start(&self, line: &str) -> Option<(Child, Keeper)> {
        let bwrap = crate::detect::find_on_path("bwrap")?;
        let spec = TaskShell {
            worktree: &self.folder,
            made_here: false,
            workdir: &self.folder,
            network: false,
            program: Program::Shell(line),
            timeout_secs: 30,
            checked: Checked::default(),
            packages: None,
        };
        let kept = spec.check(&self.folder, &self.notes).unwrap().unwrap();
        let args = bwrap_args(
            &spec,
            Some(kept.path()),
            &self.cache,
            system_mounts(&host_entry),
        );
        let (keeper, start) = Keeper::of_sandbox(Some(kept)).unwrap();
        let mut command = Command::new(bwrap);
        command
            .args(start.args.clone())
            .args(args)
            .env_clear()
            .envs(environment(&self.folder))
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        Some((started(&mut command, start), keeper))
    }
}

fn bwrap_runs() -> bool {
    Command::new("bwrap")
        .args(["--unshare-all", "--ro-bind", "/", "/", "true"])
        .output()
        .is_ok_and(|out| out.status.success())
}

#[test]
fn it_goes_with_the_last_command_that_has_it() {
    let s = setup();
    let (first, second) = (s.keep(), s.keep());
    assert!(first.is_empty_one() && s.git().is_dir());
    drop(first);
    assert!(s.git().is_dir(), "the second one still has it");
    drop(second);
    assert!(!s.git().exists());
    assert_eq!(s.noted(), 0);
    // Another copy of the app does not know who made it, and still keeps it from going.
    let (ours, theirs) = (s.keep(), {
        let other = s.notes.with_extension("other");
        KeptGit::of(&s.folder, &s.folder, &other).unwrap().unwrap()
    });
    drop(ours);
    assert!(s.git().is_dir());
    drop(theirs);
    assert!(s.git().is_dir(), "not the one that made it");
    drop(s.keep());
    assert!(!s.git().exists());
}

/// A program that the app starts has a copy of each of its files, and with it the lock, until it
/// becomes that program. A command that ends in that moment still lets go of the folder.
#[test]
fn a_program_being_started_does_not_keep_it() {
    let s = setup();
    let other = s.notes.with_extension("other");
    let (ours, theirs) = (
        s.keep(),
        KeptGit::of(&s.folder, &s.folder, &other).unwrap().unwrap(),
    );
    let copy = |kept: &KeptGit| kept.hold.as_ref().unwrap().git.try_clone().unwrap();
    let copies = (copy(&ours), copy(&theirs));
    drop(ours);
    // Not the one that made it, so it leaves it; it must not leave its lock behind either.
    drop(theirs);
    drop(s.keep());
    assert!(!s.git().exists());
    drop(copies);
}

#[test]
fn only_an_empty_one_that_the_app_made_goes() {
    // The person's own, empty.
    let s = setup();
    std::fs::create_dir(s.git()).unwrap();
    drop(s.keep());
    assert!(s.git().is_dir());
    // Another one, empty too, that took its place while a command had it.
    let s = setup();
    let kept = s.keep();
    std::fs::rename(s.git(), s.folder.join("was")).unwrap();
    std::fs::create_dir(s.git()).unwrap();
    drop(kept);
    assert!(s.git().is_dir());
    assert_eq!(s.noted(), 0);
    // One that became a repository while a command had it.
    let s = setup();
    let kept = s.keep();
    std::fs::write(s.git().join("HEAD"), "ref: refs/heads/main\n").unwrap();
    drop(kept);
    assert!(s.git().join("HEAD").exists());
    assert_eq!(s.noted(), 0);
    // A repository, and a worktree's file.
    assert!(!s.keep().is_empty_one());
    std::fs::remove_dir_all(s.git()).unwrap();
    std::fs::write(s.git(), "gitdir: /nowhere\n").unwrap();
    assert!(!s.keep().is_empty_one());
    drop(s.keep());
    assert!(s.git().is_file());
}

/// The name leads to another folder from the moment the folder is held, and again later: the
/// `.git` is made in the one held, and goes from there.
#[test]
fn it_is_in_the_folder_held_open_whatever_its_name() {
    let s = setup();
    let held = std::fs::File::open(&s.folder).unwrap();
    let open = PathBuf::from(format!("/proc/self/fd/{}", held.as_raw_fd()));
    let moved = s.swap("moved");
    let kept = KeptGit::of(&s.folder, &open, &s.notes).unwrap().unwrap();
    assert!(moved.join(".git").is_dir() && !s.git().exists());
    // A person's own, in the folder that has the name now.
    std::fs::create_dir(s.git()).unwrap();
    // Another command in the same folder, by its new name.
    let second = KeptGit::of(&moved, &moved, &s.notes).unwrap().unwrap();
    drop(kept);
    assert!(moved.join(".git").is_dir(), "the second one still has it");
    let again = s.at("again");
    std::fs::rename(&moved, &again).unwrap();
    drop(second);
    assert!(!again.join(".git").exists() && s.git().is_dir());
    assert_eq!(s.noted(), 0);
}

/// Commands that really run, in a folder that moves meanwhile: one ends by itself, one is stopped.
#[test]
fn it_goes_from_a_folder_that_moved_while_the_command_ran() {
    if !bwrap_runs() {
        return;
    }
    for stopped in [false, true] {
        let s = setup();
        let line = "echo in > started; while [ ! -e go ]; do sleep 0.01; done";
        let (mut child, keeper) = s.start(line).unwrap();
        while !s.folder.join("started").exists() {
            std::thread::sleep(Duration::from_millis(5));
        }
        let moved = s.swap("moved");
        std::fs::create_dir(s.git()).unwrap();
        assert!(moved.join(".git").is_dir());
        match stopped {
            true => keeper.stop(),
            false => std::fs::write(moved.join("go"), "").unwrap(),
        }
        child.wait().unwrap();
        keeper.wait(Duration::from_secs(10));
        assert!(!moved.join(".git").exists(), "stopped: {stopped}");
        assert!(s.git().is_dir(), "a person's own");
        assert_eq!(s.noted(), 0);
    }
}

/// As the end of the app does: the lock goes, and the folder and its note stay. Let go of by hand,
/// as a program that another test starts right now has a copy of the file for a moment.
fn crash(mut kept: KeptGit) {
    if let Some(hold) = kept.hold.take() {
        rustix::fs::flock(&hold.git, rustix::fs::FlockOperation::Unlock).unwrap();
    }
}

/// The app is gone and the folder has another name: the next command there takes the `.git` with
/// it, or the next start does when the folder is back.
#[test]
fn what_a_crash_left_in_a_folder_that_moved_goes_too() {
    for back in [false, true] {
        let s = setup();
        crash(s.keep());
        let moved = s.swap("moved");
        std::fs::create_dir(s.git()).unwrap();
        remove_left(&s.notes, &|_| panic!("no container had it"));
        // The one at the old place is a person's, empty as it is.
        assert!(s.git().is_dir() && moved.join(".git").is_dir());
        assert_eq!(s.noted(), 1);
        if back {
            std::fs::rename(&s.folder, s.at("theirs")).unwrap();
            std::fs::rename(&moved, &s.folder).unwrap();
            remove_left(&s.notes, &|_| panic!("no container had it"));
            assert!(!s.git().exists() && s.at("theirs/.git").is_dir());
        } else {
            drop(KeptGit::of(&moved, &moved, &s.notes).unwrap().unwrap());
            assert!(!moved.join(".git").exists() && s.git().is_dir());
        }
        assert_eq!(s.noted(), 0);
    }
}

/// Notes of an earlier version, and of a file system that does not tell folders apart, go by path.
#[test]
fn a_note_by_path_is_still_read() {
    let s = setup();
    std::fs::create_dir(s.git()).unwrap();
    linux::write_note(&linux::note_by_path(&s.notes, &s.git()), &s.git());
    remove_left(&s.notes, &|_| panic!("no container had it"));
    assert_eq!((s.git().exists(), s.noted()), (false, 0));
    linux::write_note(&linux::note_by_path(&s.notes, &s.git()), &s.git());
    remove_left(&s.notes, &|_| panic!("no container had it"));
    assert_eq!(s.noted(), 0);
}

#[test]
fn what_a_crash_left_goes_at_the_next_start() {
    let s = setup();
    let left = |containers: &[&str]| {
        let kept = s.keep();
        for name in containers {
            kept.in_container(name);
        }
        crash(kept);
        assert!(s.git().is_dir());
    };
    left(&[]);
    remove_left(&s.notes, &|_| panic!("no container had it"));
    assert_eq!((s.git().exists(), s.noted()), (false, 0));
    // A container that cannot be shown to be gone may still have it.
    left(&["cortex-task-a", "cortex-task-b"]);
    remove_left(&s.notes, &|name| name == "cortex-task-a");
    assert_eq!((s.git().exists(), s.noted()), (true, 1));
    // So may a command of another copy of the app.
    let running = s.keep();
    remove_left(&s.notes, &|_| true);
    assert_eq!((s.git().exists(), s.noted()), (true, 1));
    running.leave();
    std::fs::remove_dir(s.git()).unwrap();
    remove_left(&s.notes, &|_| true);
    assert_eq!(s.noted(), 0);
}

/// A process that a command leaves behind goes on for a moment after bubblewrap has ended. The
/// `.git` stays until it is gone, and no command ever finds the name free.
#[test]
fn it_stays_until_the_last_process_of_a_sandbox_is_gone() {
    if !bwrap_runs() {
        return;
    }
    let s = setup();
    let busy = "while :; do mkdir .git/x 2>/dev/null && echo in > got; \
                mv .git moved 2>/dev/null && echo moved > got; \
                rmdir .git 2>/dev/null && echo gone > got; done";
    let mut running = Vec::new();
    for _ in 0..8 {
        let left_behind = format!("({busy}) & ({busy}) & ({busy}) & sleep 0.05");
        running.push(s.start(&left_behind).unwrap());
        running.push(s.start(busy).unwrap());
        let (mut ended, last) = running.remove(0);
        ended.wait().unwrap();
        last.wait(Duration::from_secs(10));
        assert!(s.git().is_dir(), "others still have it");
        // One is stopped as it starts.
        let (mut endless, last) = running.pop().unwrap();
        last.stop();
        endless.wait().unwrap();
        last.wait(Duration::from_secs(10));
        running.push(s.start("sleep 0.1").unwrap());
    }
    for (mut child, last) in running {
        child.wait().unwrap();
        last.wait(Duration::from_secs(10));
    }
    assert!(!s.git().exists());
    let got = std::fs::read_to_string(s.folder.join("got")).unwrap_or_default();
    assert_eq!(got, "");
    assert_eq!(std::fs::read_dir(&s.folder).unwrap().count(), 0);
}

#[test]
fn it_goes_when_the_sandbox_does_not_start() {
    let s = setup();
    let (keeper, start) = Keeper::of_sandbox(Some(s.keep())).unwrap();
    assert!(s.git().is_dir());
    drop(start);
    keeper.wait(Duration::from_secs(10));
    assert!(!s.git().exists());
}
