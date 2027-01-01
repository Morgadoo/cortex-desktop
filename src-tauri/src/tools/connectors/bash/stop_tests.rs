//! That nothing of an isolated command is left once it is stopped, whatever moment that is and
//! whoever started it.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use cortex_machines::task_shell::{processes_with, PrefixRunner, Runner, DEFAULT_IMAGE};
use serde_json::json;
use tokio::time::timeout;

use super::isolation::Backends;
use super::tests::{task_scope, with_places};
use super::*;
use crate::chat::sandbox::bubblewrap;
use crate::chat::terminal::{CommandStatus, Terminals};

struct Setup {
    base: tempfile::TempDir,
    tree: tempfile::TempDir,
    connector: BashConnector,
}

/// Under the user's cache, so that the host's Podman sees the same paths from a toolbox.
fn setup() -> Setup {
    let cache = PathBuf::from(std::env::var("HOME").unwrap()).join(".cache");
    std::fs::create_dir_all(&cache).unwrap();
    let dir = || {
        let mut dir = tempfile::Builder::new();
        dir.prefix("cortex-stop-test-").tempdir_in(&cache).unwrap()
    };
    let base = dir();
    let connector = with_places(BashConnector::new(false, Vec::new()), base.path());
    Setup {
        tree: dir(),
        base,
        connector,
    }
}

impl Setup {
    /// Runs `line`; `Err` when the turn is stopped after `stop`, which drops the call.
    async fn run(
        &self,
        backends: &Backends,
        line: &str,
        limit: Duration,
        stop: Duration,
    ) -> Result<Result<Value, ToolError>, tokio::time::error::Elapsed> {
        let scope = task_scope(self.tree.path(), Network::Off);
        let input = json!({ "command": line, "timeout": limit.as_millis() as u64 });
        let run = self
            .connector
            .run_task_command_with(input, &scope, backends);
        timeout(stop, run).await
    }

    fn started(&self) -> bool {
        self.tree.path().join("started").exists()
    }
}

pub(super) fn only(bwrap: PathBuf) -> Backends {
    Backends {
        podman: None,
        bwrap: Some(bwrap),
        mounts_open: crate::chat::sandbox::mounts_open_folders(),
    }
}

/// A command that does not end by itself or when it is asked to, with a process in a session of its
/// own. All of it can be found by `tag`.
pub(super) fn endless(tag: &str) -> String {
    let apart = format!("setsid sh -c ': {tag}; sleep 300; :' &");
    format!(": {tag}; trap '' TERM INT HUP; echo x > started; {apart} while :; do sleep 300; done")
}

pub(super) fn tag() -> String {
    format!("cortex-stop-{}", uuid::Uuid::new_v4().simple())
}

pub(super) async fn soon(wanted: impl Fn() -> bool) -> bool {
    let since = Instant::now();
    while since.elapsed() < Duration::from_secs(15) {
        if wanted() {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    false
}

/// What is left of the command after a moment. It is ended here, for the next test.
pub(super) async fn left(tag: &str) -> Vec<(i32, String)> {
    if soon(|| processes_with(tag).is_empty()).await {
        return Vec::new();
    }
    let left = processes_with(tag);
    for (pid, _) in &left {
        let _ = std::process::Command::new("kill")
            .args(["-9", &pid.to_string()])
            .status();
    }
    left
}

/// A bubblewrap that stays for good between having made the sandbox and letting it start: it says
/// how the sandbox is doing into a pipe that is full.
fn held(bwrap: &Path, at: &Path) -> PathBuf {
    let (script, pipe) = (at.join("held-bwrap"), at.join("full"));
    let text = format!(
        "#!/bin/sh\nmkfifo '{pipe}'\nexec 9<>'{pipe}'\n\
         dd if=/dev/zero of='{pipe}' bs=4096 count=512 oflag=nonblock 2>/dev/null\n\
         exec '{bwrap}' --json-status-fd 9 \"$@\"\n",
        pipe = pipe.display(),
        bwrap = bwrap.display(),
    );
    cortex_machines::testing::program(&script, &text);
    script
}

const LONG: Duration = Duration::from_secs(600);

#[tokio::test(flavor = "multi_thread")]
async fn a_command_stopped_while_its_sandbox_is_made_leaves_nothing() {
    let Some(bwrap) = bubblewrap() else { return };
    let second = Duration::from_secs(1);
    for (limit, stop) in [(second, LONG), (LONG, second)] {
        let (s, tag) = (setup(), tag());
        let backends = only(held(bwrap, s.base.path()));
        let ran = s.run(&backends, &endless(&tag), limit, stop).await;
        assert_eq!(ran.is_ok(), stop == LONG, "{ran:?}");
        assert_eq!(left(&tag).await, [], "limit {limit:?}, stop {stop:?}");
        assert!(!s.started());
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_command_stopped_at_any_moment_leaves_nothing() {
    let Some(bwrap) = bubblewrap() else { return };
    for after in [1, 5, 10, 15, 20, 30, 50, 100, 400] {
        let after = Duration::from_millis(after);
        for (limit, stop) in [(after, LONG), (LONG, after)] {
            let (s, tag) = (setup(), tag());
            let backends = only(bwrap.clone());
            let ran = s.run(&backends, &endless(&tag), limit, stop).await;
            // By then nothing is left, and the folder's empty `.git` went too.
            if let Ok(ran) = ran {
                assert!(ran.is_err(), "{ran:?}");
                assert_eq!(processes_with(&tag), [], "limit {limit:?}");
                assert!(!s.tree.path().join(".git").exists());
            }
            assert_eq!(left(&tag).await, [], "limit {limit:?}, stop {stop:?}");
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_background_command_is_stopped_once_nothing_of_it_is_left() {
    if !crate::chat::sandbox::here_for_test() {
        return;
    }
    let s = setup();
    let scope = task_scope(s.tree.path(), Network::Off);
    let (config, cache) = (s.base.path().join("config"), s.base.path().join("cache"));
    for after in [0, 5, 10, 20, 50, 400] {
        for quits in [false, true] {
            let tag = tag();
            let line = endless(&tag);
            let Some(isolated) =
                in_task_sandbox(&scope, &config, &cache, &line, &[], None).unwrap()
            else {
                return;
            };
            let terminals = Arc::new(Terminals::default());
            let id = terminals.start_isolated("chat", &line, isolated).unwrap();
            tokio::time::sleep(Duration::from_millis(after)).await;
            match quits {
                true => terminals.stop_all(),
                false => terminals.stop(&id).unwrap(),
            }
            let status = || terminals.get(&id).unwrap().status;
            assert!(soon(|| status() != CommandStatus::Running).await);
            assert_eq!(processes_with(&tag), [], "after {after} ms, quits: {quits}");
            assert!(quits || status() == CommandStatus::Stopped);
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_program_of_run_code_is_stopped_with_all_it_started() {
    use crate::chat::sandbox::run;
    if bubblewrap().is_none() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let bench = crate::chat::workbench::Bench::default();
    for (limit, stop) in [(1, 60_000), (60, 5), (60, 40), (60, 500)] {
        let tag = tag();
        // The program is in a file: a process says the tag for it.
        let code = format!(
            "setsid sh -c ': {tag}; sleep 300; :' &\nsh -c '{}'",
            endless_words(&tag)
        );
        let args = json!({ "language": "bash", "code": code, "timeout_seconds": limit });
        let ran = timeout(
            Duration::from_millis(stop),
            run(&bench, dir.path(), "conv", &args),
        )
        .await;
        if let Ok(out) = &ran {
            assert!(
                out.text.contains("was stopped after 1 seconds"),
                "{}",
                out.text
            );
            assert_eq!(processes_with(&tag), []);
        }
        assert_eq!(ran.is_ok(), stop == 60_000);
        // One stopped early may not have come to say its tag: its sandbox is found by its folder.
        let workspace = dir.path().to_str().unwrap();
        assert_eq!(left(&tag).await, []);
        assert_eq!(left(workspace).await, [], "limit {limit} s, stop {stop} ms");
    }
}

fn endless_words(tag: &str) -> String {
    format!(": {tag}; while :; do sleep 300; done")
}

/// Podman, where its plain image is already here (a test never downloads one).
/// Without it, the log says which test did not run there.
pub(super) fn podman_here() -> Option<Backends> {
    let prefix = crate::chat::workbench::podman_prefix().filter(|prefix| {
        let asked = ["image", "exists", DEFAULT_IMAGE];
        let there = PrefixRunner(prefix).podman(&asked, Duration::from_secs(30));
        there.is_ok_and(|ran| ran.ok)
    });
    if prefix.is_none() {
        cortex_machines::testing::skipped("no Podman with the plain image");
    }
    Some(Backends {
        podman: Some(prefix?.to_vec()),
        ..Default::default()
    })
}

#[tokio::test(flavor = "multi_thread")]
async fn a_container_stopped_at_any_moment_is_gone() {
    let Some(backends) = podman_here() else {
        return;
    };
    let mut started = 0;
    for after in [1, 60, 120, 160, 200, 240, 280, 320, 400, 600, 1_500] {
        let after = Duration::from_millis(after);
        for (limit, stop) in [(after, LONG), (LONG, after)] {
            let (s, tag) = (setup(), tag());
            let ran = s.run(&backends, &endless(&tag), limit, stop).await;
            if let Ok(ran) = ran {
                assert!(ran.is_err(), "{ran:?}");
                assert_eq!(processes_with(&tag), [], "limit {limit:?}");
            }
            assert_eq!(left(&tag).await, [], "limit {limit:?}, stop {stop:?}");
            let git = s.tree.path().join(".git");
            assert!(
                soon(|| !git.exists()).await,
                "limit {limit:?}, stop {stop:?}"
            );
            started += usize::from(s.started());
        }
    }
    assert!(started > 0, "none came to run");
}
