use std::io::BufRead;
use std::path::Path;
use std::time::Instant;

use rustix::process::kill_process;

use super::super::processes_with;
use super::*;

/// Starts `command`, a bubblewrap, in the group and with the files its keeper needs.
pub(in super::super) fn started(command: &mut Command, start: ForSandbox) -> Child {
    for file in &start.files {
        rustix::io::fcntl_setfd(file, rustix::io::FdFlags::empty()).unwrap();
    }
    command.process_group(start.group).spawn().unwrap()
}

fn bwrap_runs() -> bool {
    Command::new("bwrap")
        .args(["--unshare-all", "--ro-bind", "/", "/", "true"])
        .output()
        .is_ok_and(|out| out.status.success())
}

/// `line` in a sandbox like a task's.
fn sandbox(start: &ForSandbox, line: &str) -> Command {
    let mut command = Command::new("bwrap");
    command
        .args(&start.args)
        .args(["--unshare-all", "--die-with-parent", "--new-session"])
        .args(["--ro-bind", "/", "/", "--proc", "/proc", "--dev", "/dev"])
        .args(["--", "sh", "-c", line])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    command
}

fn tag() -> String {
    use std::sync::atomic::{AtomicU32, Ordering};
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let next = NEXT.fetch_add(1, Ordering::Relaxed);
    format!("cortex-keeper-{}-{next}-", std::process::id())
}

/// It does not end when asked nicely, and has a process in a session of its own.
fn endless(tag: &str) -> String {
    let apart = format!("setsid sh -c ': {tag}; sleep 300; :' &");
    format!(": {tag}; trap '' TERM INT HUP; {apart} while :; do sleep 300; done")
}

/// Whether `wanted` came true within some seconds.
fn soon(wanted: impl Fn() -> bool) -> bool {
    let since = Instant::now();
    while since.elapsed() < Duration::from_secs(10) {
        if wanted() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    false
}

/// What is left of the command after a moment. It is ended here, for the next test.
fn left(tag: &str) -> Vec<(i32, String)> {
    if soon(|| processes_with(tag).is_empty()) {
        return Vec::new();
    }
    let left = processes_with(tag);
    for (pid, _) in &left {
        let _ = kill_process(Pid::from_raw(*pid).unwrap(), Signal::KILL);
    }
    left
}

/// The moments between a command's start and its first instruction.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Moment {
    /// Bubblewrap has made the sandbox's first process and not said so.
    Made,
    /// The first process waits at the gate, known to the app and to the `sh`.
    AtGate,
    /// It was let through and has not done anything yet.
    LetThrough,
    Running,
}

const MOMENTS: [Moment; 4] = [
    Moment::Made,
    Moment::AtGate,
    Moment::LetThrough,
    Moment::Running,
];

/// A command that stays at one moment for as long as `pipe` is open.
struct Held {
    keeper: Keeper,
    bwrap: Child,
    first: Option<Pid>,
    pipe: Option<(PipeReader, PipeWriter)>,
}

fn hold(moment: Moment, tag: &str) -> Held {
    let (keeper, mut start) = Keeper::of_sandbox(None).unwrap();
    // Bubblewrap is given another pipe than its keeper's, which holds it there.
    let (reader, mut writer) = std::io::pipe().unwrap();
    let instead = match moment {
        Moment::Made => {
            fill(&mut writer);
            Some((0, OwnedFd::from(writer.try_clone().unwrap())))
        }
        Moment::AtGate | Moment::LetThrough => {
            Some((1, OwnedFd::from(reader.try_clone().unwrap())))
        }
        Moment::Running => None,
    };
    if let Some((file, pipe)) = instead {
        start.args[2 * file + 1] = pipe.as_raw_fd().to_string().into();
        start.files[file] = pipe;
    }
    let bwrap = started(&mut sandbox(&start, &endless(tag)), start);
    let mut held = Held {
        first: None,
        pipe: (moment != Moment::Running).then_some((reader, writer)),
        bwrap,
        keeper,
    };
    let processes = if moment == Moment::Running { 4 } else { 2 };
    assert!(
        soon(|| processes_with(tag).len() >= processes),
        "{moment:?}"
    );
    if moment != Moment::Made {
        let Kept::Sandbox(sandbox) = &held.keeper.kept else {
            unreachable!()
        };
        assert!(soon(|| lock(sandbox).first.is_some()), "{moment:?}");
        let bwrap = Some(held.bwrap.id().cast_signed());
        held.first = processes_with(tag)
            .into_iter()
            .find(|(pid, _)| parent_of(*pid) == bwrap)
            .and_then(|(pid, _)| Pid::from_raw(pid));
    }
    if let (Moment::LetThrough, Some(first), Some(pipe)) = (moment, held.first, &mut held.pipe) {
        kill_process(first, Signal::STOP).unwrap();
        pipe.1.write_all(b"1").unwrap();
    }
    held
}

/// Until it takes nothing more.
fn fill(pipe: &mut PipeWriter) {
    use rustix::fs::{fcntl_setfl, OFlags};
    fcntl_setfl(&*pipe, OFlags::NONBLOCK).unwrap();
    while pipe.write(&[b' '; 512]).is_ok() {}
    fcntl_setfl(&*pipe, OFlags::empty()).unwrap();
}

fn parent_of(pid: i32) -> Option<i32> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    stat.rsplit(") ").next()?.split(' ').nth(1)?.parse().ok()
}

#[test]
fn a_stop_at_any_moment_leaves_nothing() {
    if !bwrap_runs() {
        return;
    }
    for moment in MOMENTS {
        let tag = tag();
        let mut held = hold(moment, &tag);
        held.keeper.stop();
        held.bwrap.wait().unwrap();
        held.keeper.wait(Duration::from_secs(10));
        assert_eq!(left(&tag), [], "{moment:?}");
    }
}

/// Whoever waits hears of the end when no process is left, also without a `.git` to see to.
#[test]
fn the_wait_lasts_until_no_process_is_left() {
    if !bwrap_runs() {
        return;
    }
    let tag = tag();
    let mut held = hold(Moment::Running, &tag);
    let (since, limit) = (Instant::now(), Duration::from_millis(300));
    held.keeper.wait(limit);
    assert!(since.elapsed() >= limit, "it did not wait");
    held.keeper.stop();
    held.keeper.wait(Duration::from_secs(10));
    // Bubblewrap says the tag too, and is this process's own to collect.
    held.bwrap.wait().unwrap();
    assert_eq!(processes_with(&tag), []);
}

/// That these are the moments to look at: when only bubblewrap ends, a process stays at each of
/// them, and after the third one the command runs.
#[test]
fn ending_bubblewrap_alone_is_not_enough() {
    if !bwrap_runs() {
        return;
    }
    for moment in [Moment::Made, Moment::AtGate, Moment::LetThrough] {
        let tag = tag();
        let mut held = hold(moment, &tag);
        held.bwrap.kill().unwrap();
        held.bwrap.wait().unwrap();
        match moment {
            Moment::LetThrough => {
                kill_process(held.first.unwrap(), Signal::CONT).unwrap();
                let runs = || {
                    let all = processes_with(&tag);
                    all.iter().any(|(_, words)| words.starts_with("sh -c"))
                };
                assert!(soon(runs), "the command did not start");
            }
            _ => {
                std::thread::sleep(Duration::from_millis(300));
                assert!(!processes_with(&tag).is_empty(), "{moment:?}");
            }
        }
        drop(held);
        assert_eq!(left(&tag), [], "{moment:?}");
    }
}

/// Run by the next test in a process of its own, which then ends as in a crash.
#[test]
fn a_process_that_crashes() {
    let Ok(asked) = std::env::var("CORTEX_TEST_CRASH") else {
        return;
    };
    let (moment, tag) = asked.split_once(' ').unwrap();
    let _held = match moment.parse::<usize>() {
        Ok(moment) => (Some(hold(MOMENTS[moment], tag)), None),
        Err(_) => (None, Some(container(Path::new(tag)))),
    };
    println!("held");
    std::thread::sleep(Duration::from_secs(60));
}

fn crash(asked: &str) {
    let mut app = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "--nocapture"])
        .arg("task_shell::keeper::tests::a_process_that_crashes")
        .env("CORTEX_TEST_CRASH", asked)
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let said = std::io::BufReader::new(app.stdout.take().unwrap()).lines();
    let mut said = said.map_while(Result::ok);
    assert!(said.any(|line| line.contains("held")), "{asked}");
    app.kill().unwrap();
    app.wait().unwrap();
}

#[test]
fn a_crash_at_any_moment_leaves_nothing() {
    if !bwrap_runs() {
        return;
    }
    for (at, moment) in MOMENTS.into_iter().enumerate() {
        let tag = tag();
        crash(&format!("{at} {tag}"));
        assert_eq!(left(&tag), [], "{moment:?}");
    }
}

/// Stops after some milliseconds, wherever the start is by then.
#[test]
fn many_stops_leave_nothing() {
    if !bwrap_runs() {
        return;
    }
    let rounds = std::env::var("CORTEX_TEST_STOPS").map_or(4, |n| n.parse().unwrap());
    for after in [0, 1, 2, 3, 5, 8, 12, 20, 50] {
        for _ in 0..rounds {
            let tag = tag();
            let (keeper, start) = Keeper::of_sandbox(None).unwrap();
            let mut bwrap = started(&mut sandbox(&start, &endless(&tag)), start);
            std::thread::sleep(Duration::from_millis(after));
            keeper.stop();
            bwrap.wait().unwrap();
            keeper.wait(Duration::from_secs(10));
            assert_eq!(left(&tag), [], "after {after} ms");
        }
    }
}

#[test]
fn a_command_runs_and_ends_as_it_does_alone() {
    if !bwrap_runs() {
        return;
    }
    let ran = |line: &str| {
        let (keeper, start) = Keeper::of_sandbox(None).unwrap();
        let mut command = sandbox(&start, line);
        command.stdout(Stdio::piped()).stderr(Stdio::piped());
        let out = started(&mut command, start).wait_with_output().unwrap();
        keeper.ended();
        keeper.wait(Duration::from_secs(10));
        let said = |text: Vec<u8>| String::from_utf8(text).unwrap();
        (out.status.code(), said(out.stdout), said(out.stderr))
    };
    let line = "echo out; echo err >&2; exit 7";
    let expected = (Some(7), "out\n".to_string(), "err\n".to_string());
    assert_eq!(ran(line), expected);
    // Bubblewrap that cannot start says so itself.
    let args = ["--ro-bind", "/nowhere", "/x", "true"];
    let alone = Command::new("bwrap").args(args).output().unwrap();
    for _ in 0..20 {
        let (keeper, start) = Keeper::of_sandbox(None).unwrap();
        let mut command = Command::new("bwrap");
        command.args(&start.args).args(args);
        command.stderr(Stdio::piped());
        let out = started(&mut command, start).wait_with_output().unwrap();
        drop(command);
        keeper.wait(Duration::from_secs(10));
        assert_eq!(
            (out.status.code(), out.stderr),
            (alone.status.code(), alone.stderr.clone())
        );
    }
}

/// What only this command may use goes at once when it is stopped, has ended or is dropped, and
/// not before.
#[test]
fn what_is_held_for_a_command_goes_with_it() {
    let ends: [fn(Keeper) -> Option<Keeper>; 3] = [
        |keeper| {
            keeper.stop();
            Some(keeper)
        },
        |keeper| {
            keeper.ended();
            Some(keeper)
        },
        |keeper| {
            drop(keeper);
            None
        },
    ];
    let dir = podman_dir();
    let podman = OsString::from(dir.path().join("no-podman"));
    for end in ends {
        for sandbox in [true, false] {
            let keeper = match sandbox {
                true => Keeper::of_sandbox(None).unwrap().0,
                false => {
                    let prefix = [podman.clone()];
                    Keeper::of_container(&prefix, "name", Vec::new(), None)
                        .unwrap()
                        .0
                }
            };
            let held = Arc::new(());
            keeper.hold(Box::new(held.clone()));
            assert_eq!(Arc::strong_count(&held), 2);
            let _keeper = end(keeper);
            assert_eq!(Arc::strong_count(&held), 1, "sandbox: {sandbox}");
        }
    }
}

/// Another program that has the number by then is left alone.
#[test]
fn the_sh_ends_only_the_process_it_was_told_of() {
    let mut other = Command::new("sleep").arg("60").spawn().unwrap();
    let stat = std::fs::read_to_string(format!("/proc/{}/stat", other.id())).unwrap();
    let born = stat
        .rsplit(") ")
        .next()
        .unwrap()
        .split(' ')
        .nth(19)
        .unwrap();
    let mut after = |born: &str| {
        let (lifeline, mut line) = std::io::pipe().unwrap();
        let mut watch = Command::new(SHELL);
        watch.args(["-c", WATCH]).stdin(lifeline).process_group(0);
        let mut watch = watch.spawn().unwrap();
        writeln!(line, "{} {born}", other.id()).unwrap();
        drop(line);
        watch.wait().unwrap();
        std::thread::sleep(Duration::from_millis(50));
        other.try_wait().unwrap().is_some()
    };
    assert!(!after("1"));
    assert!(after(born));
}

/// A Podman in `dir` whose container is there only a while after its client started, and whose
/// client stays until the container is gone. `said` has what was asked of it.
fn container(dir: &Path) -> (Keeper, Child) {
    let podman = dir.join("podman");
    let text = "#!/bin/sh\ncd \"${0%/*}\" || exit\necho \"$*\" >> said\ncase $1 in\n\
        run) sleep 0.3; : > made; while [ -e made ]; do sleep 0.02; done; echo out; exit 7;;\n\
        rm) rm -f made;;\nesac\n";
    crate::testing::program(&podman, text);
    let args = ["run", "a b", "$HOME"].map(OsString::from).to_vec();
    let folder = dir.join("folder");
    let git = KeptGit::of(&folder, &folder, &dir.join("notes")).unwrap();
    let (keeper, start) = Keeper::of_container(&[podman.into()], "name", args, git).unwrap();
    let mut client = Command::new(start.program);
    client.args(start.args).stdin(start.input);
    let client = client.stdout(Stdio::piped()).spawn().unwrap();
    (keeper, client)
}

fn podman_dir() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("folder")).unwrap();
    dir
}

#[test]
fn a_container_goes_even_when_it_is_not_there_yet() {
    for after in [0, 100, 600] {
        let dir = podman_dir();
        let at = |name: &str| dir.path().join(name);
        let (keeper, mut client) = container(dir.path());
        std::thread::sleep(Duration::from_millis(after));
        assert!(at("folder/.git").exists());
        keeper.stop();
        // The client ended by itself: the runtime never waits for one that is gone.
        assert_eq!(client.wait().unwrap().code(), Some(7), "after {after} ms");
        keeper.wait(Duration::from_secs(10));
        assert!(!at("made").exists() && !at("folder/.git").exists());
        let said = std::fs::read_to_string(at("said")).unwrap();
        assert!(said.contains("rm --force --ignore --time 0 name"), "{said}");
        assert_eq!(left(at("podman").to_str().unwrap()), []);
    }
}

#[test]
fn a_container_that_ended_by_itself_keeps_its_answer() {
    let dir = podman_dir();
    let (keeper, client) = container(dir.path());
    assert!(soon(|| dir.path().join("made").exists()));
    std::fs::remove_file(dir.path().join("made")).unwrap();
    let out = client.wait_with_output().unwrap();
    assert_eq!(
        (out.status.code(), out.stdout.as_slice()),
        (Some(7), &b"out\n"[..])
    );
    let said = std::fs::read_to_string(dir.path().join("said")).unwrap();
    assert_eq!(said, "run a b $HOME\n");
    keeper.ended();
    keeper.wait(Duration::from_secs(10));
    assert!(!dir.path().join("folder/.git").exists());
    assert_eq!(left(dir.path().join("podman").to_str().unwrap()), []);
}

#[test]
fn a_container_goes_after_a_crash() {
    let dir = podman_dir();
    crash(&format!("container {}", dir.path().display()));
    assert_eq!(left(dir.path().join("podman").to_str().unwrap()), []);
    assert!(!dir.path().join("made").exists());
}
