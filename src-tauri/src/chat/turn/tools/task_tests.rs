//! A code task's commands and `run_code` (change `code-run-in-worktree`): they run in the task's
//! worktree, write nowhere else, and ask once per task while they stay in its sandbox.

use super::isolation_tests::{setup, tool, Task};
use super::test_calls::execute_with;
use super::*;
use crate::chat::host::testing::TestHost;
use crate::chat::models::decisor::Decisor;
use crate::tools::registry::ApprovalDecision;

fn run_tool() -> ChatTool {
    tool("bash", "run", false)
}

/// Turns the network on for the commands of every code task (Settings → Code).
fn turn_the_network_on(host: &TestHost) {
    let online = crate::chat::code::TaskSettings {
        shell_network: crate::chat::code::ShellNetwork::Always,
        ..Default::default()
    };
    crate::chat::code::save_settings(host.dir.path(), online).unwrap();
}

async fn call(host: &TestHost, task: &Task, mode: ApprovalMode, input: Value) -> Outcome {
    execute_with(
        host,
        std::sync::Arc::new(Decisor::new()),
        &run_tool(),
        input,
        mode,
        &task.chat,
        &task.scope,
        &crate::chat::computer::Target::Host,
    )
    .await
}

fn asked(host: &TestHost) -> usize {
    host.approvals.lock().unwrap().len()
}

/// Running a task's tests three times asks once; the yes is a grant of the task's chat in the
/// activity log. With the network on, a recursive delete, or in another task, it asks again.
#[tokio::test]
async fn a_task_asks_once_for_the_commands_of_its_sandbox() {
    let Some(s) = setup() else { return };
    let host = &s.host;
    let dir = host.dir.path();
    let ask =
        |task, command: &str| call(host, task, ApprovalMode::Ask, json!({ "command": command }));
    // "Refuse" keeps nothing.
    *host.answer.lock().unwrap() = ApprovalDecision::Deny;
    ask(&s.beta, "touch a").await;
    assert_eq!(asked(host), 1);
    assert!(crate::chat::grants::list(dir).is_empty());
    *host.answer.lock().unwrap() = ApprovalDecision::Once;
    if !crate::tools::connectors::bash::task_sandboxed(&s.alpha.scope, dir) {
        eprintln!("not checked here: no sandbox runs on this computer");
        return;
    }
    for _ in 0..3 {
        ask(&s.alpha, "python3 -m pytest").await;
    }
    assert_eq!(asked(host), 2, "one card for the task's test runs");
    assert!(host.reasons.lock().unwrap()[1].contains(crate::chat::approval::TASK_SANDBOX));
    let covered = |task: &Task| crate::chat::grants::allowed(dir, &task.chat, TASK_GRANT);
    assert!(covered(&s.alpha));
    let kinds: Vec<_> = crate::chat::audit::entries(dir, None)
        .iter()
        .map(|e| e.kind)
        .collect();
    assert!(
        kinds.contains(&crate::chat::audit::Kind::Grant),
        "{kinds:?}"
    );
    // What the sandbox does not make safe still asks.
    ask(&s.alpha, "rm -rf build").await;
    assert_eq!(asked(host), 3, "a recursive delete asks in every mode");
    assert!(!covered(&s.beta));
    ask(&s.beta, "true").await;
    assert_eq!(asked(host), 4, "another task asks for itself");
    turn_the_network_on(host);
    ask(&s.alpha, "pip install x").await;
    ask(&s.alpha, "pip install y").await;
    assert_eq!(asked(host), 6, "with the network on, each command asks");
}

/// `run_code` in a task becomes a `run` whose program goes to its interpreter as written.
#[test]
fn run_code_becomes_the_same_program_on_standard_input() {
    let input = from_run_code(
        &json!({ "language": "py", "code": "print('a $HOME `x`')\n", "timeout_seconds": 900 }),
    )
    .unwrap();
    let command = input["command"].as_str().unwrap();
    let (head, rest) = command.split_once('\n').unwrap();
    assert!(head.starts_with("python3 - <<'CORTEX_"), "{head}");
    let end = head
        .trim_start_matches("python3 - <<'")
        .trim_end_matches('\'');
    assert_eq!(rest, format!("print('a $HOME `x`')\n{end}"));
    assert_eq!(input["timeout"], 120_000, "the Shell connector's limit");
    assert!(from_run_code(&json!({ "language": "cobol", "code": "x" })).is_err());
    assert!(from_run_code(&json!({ "language": "python", "code": " " })).is_err());
}

/// Through the real connector and sandbox: the project's failing test fails, `run_code` reads
/// and fixes the code in the worktree, a write outside it is refused, and the test passes. Skipped
/// where bubblewrap or Python is missing.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn run_code_and_the_tests_run_in_the_worktree_and_write_nowhere_else() {
    if crate::chat::sandbox::bubblewrap().is_none()
        || crate::chat::sandbox::find_program("python3").is_none()
    {
        return;
    }
    let Some(s) = setup() else { return };
    let (host, tree) = (&s.host, &s.alpha.tree);
    // Whatever a card asks here (a path under `/etc` asks), the user says yes.
    *host.answer.lock().unwrap() = ApprovalDecision::Once;
    let outside = tempfile::tempdir().unwrap();
    std::fs::write(tree.join("calc.py"), "def soma(a, b):\n    return a - b\n").unwrap();
    std::fs::write(
        tree.join("test_calc.py"),
        "import unittest\nfrom calc import soma\n\nclass T(unittest.TestCase):\n    def test_soma(self):\n        self.assertEqual(soma(2, 3), 5)\n",
    )
    .unwrap();
    // `-B`: the fix keeps the file's size, so a cached bytecode file of the same second would hide it.
    let tests = || {
        call(
            host,
            &s.alpha,
            ApprovalMode::Auto,
            json!({ "command": "python3 -B -m unittest -q test_calc" }),
        )
    };
    let first = tests().await.text;
    let failing: Value = serde_json::from_str(&first).unwrap_or_else(|_| panic!("{first}"));
    assert_ne!(failing["exit_code"], 0, "{failing}");
    let fix = format!(
        "import pathlib\np = pathlib.Path('calc.py')\np.write_text(p.read_text().replace('a - b', 'a + b'))\n\
         for target in ['{}/x.txt', '/etc/x.txt']:\n    try:\n        open(target, 'w').write('x')\n        print('wrote', target)\n    except OSError:\n        print('refused', target)\n",
        outside.path().display()
    );
    let input = from_run_code(&json!({ "language": "python", "code": fix })).unwrap();
    let text = call(host, &s.alpha, ApprovalMode::Auto, input).await.text;
    let ran: Value = serde_json::from_str(&text).unwrap_or_else(|_| panic!("{text}"));
    let stdout = ran["stdout"].as_str().unwrap();
    assert!(!stdout.contains("wrote"), "{ran}");
    assert_eq!(stdout.matches("refused").count(), 2, "{ran}");
    assert!(!outside.path().join("x.txt").exists());
    assert!(std::fs::read_to_string(tree.join("calc.py"))
        .unwrap()
        .contains("a + b"));
    let passing: Value = serde_json::from_str(&tests().await.text).unwrap();
    assert_eq!(passing["exit_code"], 0, "{passing}");
    assert_ne!(passing["isolation"], "none", "{passing}");
}

/// A scheduled run of a code task set to pause for approval (U2-01, `ux-unattended-trust`):
/// its first sandboxed command waits on a card instead of being refused, the yes is the task's
/// grant, and later test runs go on without a card. Set to refuse, it refuses without one, and
/// what is hard to undo asks each time where it pauses.
#[tokio::test]
async fn a_pausing_scheduled_task_asks_once_and_its_grant_covers_later_runs() {
    use crate::chat::scheduled_runs::{ScheduledRun, ScheduledRuns};
    for pauses in [true, false] {
        let Some(s) = setup() else { return };
        let (host, task) = (&s.host, &s.alpha);
        *host.answer.lock().unwrap() = ApprovalDecision::Once;
        let runs = host.state.part::<ScheduledRuns>();
        assert!(runs.begin(ScheduledRun {
            task_id: "t1".into(),
            title: "Nightly tests".into(),
            wait: pauses.then(|| std::time::Duration::from_secs(3600)),
            keep_awake: false,
        }));
        runs.attach("t1", &task.chat);
        let dir = host.dir.path();
        if !crate::tools::connectors::bash::task_sandboxed(&task.scope, dir) {
            return;
        }
        let mut results = Vec::new();
        for _ in 0..3 {
            let done = call(
                host,
                task,
                ApprovalMode::Unattended,
                json!({ "command": "python3 -m pytest" }),
            )
            .await;
            results.push(done.text);
        }
        if !pauses {
            assert_eq!(asked(host), 0, "a run set to refuse shows no card");
            assert!(results.iter().all(|t| t.contains("may not make changes")));
            assert!(!crate::chat::grants::allowed(dir, &task.chat, TASK_GRANT));
            continue;
        }
        assert_eq!(
            asked(host),
            1,
            "one card, then the grant covers the next runs"
        );
        assert!(host.reasons.lock().unwrap()[0].contains(crate::chat::approval::TASK_SANDBOX));
        assert!(crate::chat::grants::allowed(dir, &task.chat, TASK_GRANT));
        assert!(results.iter().all(|t| !t.contains("may not make changes")));
        let risky = call(
            host,
            task,
            ApprovalMode::Unattended,
            json!({ "command": "rm -rf build" }),
        )
        .await;
        assert_eq!(asked(host), 2, "a card of its own for what is hard to undo");
        assert!(!risky.text.contains("nobody is watching"), "{}", risky.text);
    }
}
