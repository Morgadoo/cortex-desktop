//! A code task's commands and `run_code` (change `code-run-in-worktree`): they run in the task's
//! worktree, write nowhere else, and ask once per task while they stay in its sandbox.

use super::*;
use crate::chat::host::testing::TestHost;
use crate::chat::models::decisor::Decisor;
use crate::tools::registry::ApprovalDecision;
use crate::tools::session_scope::{Network, RootOrigin, ScopedRoot};

fn run_tool() -> ChatTool {
    ChatTool {
        name: "bash__run".into(),
        description: String::new(),
        parameters: json!({}),
        connector_id: Some("bash".into()),
        tool_name: "run".into(),
        read_only: false,
    }
}

fn task_scope(tree: &std::path::Path, network: Network) -> SessionScope {
    SessionScope {
        roots: vec![ScopedRoot {
            path: tree.to_path_buf(),
            write: true,
            shell: true,
            origin: RootOrigin::Worktree,
        }],
        network,
        ..SessionScope::global()
    }
}

async fn call(
    host: &TestHost,
    chat: &str,
    scope: &SessionScope,
    mode: ApprovalMode,
    input: Value,
) -> Outcome {
    execute_with(
        &Default::default(),
        host,
        std::sync::Arc::new(Decisor::new()),
        &run_tool(),
        input,
        mode,
        false,
        chat,
        scope,
        None,
        false,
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
    let host = TestHost::new();
    *host.answer.lock().unwrap() = ApprovalDecision::Once;
    let tree = tempfile::tempdir().unwrap();
    let offline = task_scope(tree.path(), Network::Off);
    let dir = host.dir.path();
    let sandboxed = crate::tools::connectors::bash::task_sandboxed(&offline, dir);
    for _ in 0..3 {
        call(
            &host,
            "task1",
            &offline,
            ApprovalMode::Ask,
            json!({ "command": "python3 -m pytest" }),
        )
        .await;
    }
    if !sandboxed {
        // No Podman and no bubblewrap here: commands are not isolated, and each one asks.
        assert_eq!(asked(&host), 3);
        return;
    }
    assert_eq!(asked(&host), 1, "one card for the task's test runs");
    assert!(host.reasons.lock().unwrap()[0].contains(crate::chat::approval::TASK_SANDBOX));
    assert!(crate::chat::grants::allowed(
        dir,
        "task1",
        task_commands::GRANT
    ));
    let kinds: Vec<_> = crate::chat::audit::entries(dir, None)
        .iter()
        .map(|e| e.kind)
        .collect();
    assert!(
        kinds.contains(&crate::chat::audit::Kind::Grant),
        "{kinds:?}"
    );
    // What the sandbox does not make safe still asks.
    call(
        &host,
        "task1",
        &offline,
        ApprovalMode::Ask,
        json!({ "command": "rm -rf build" }),
    )
    .await;
    assert_eq!(asked(&host), 2, "a recursive delete asks in every mode");
    let online = task_scope(tree.path(), Network::Open);
    call(
        &host,
        "task1",
        &online,
        ApprovalMode::Ask,
        json!({ "command": "pip install x" }),
    )
    .await;
    call(
        &host,
        "task1",
        &online,
        ApprovalMode::Ask,
        json!({ "command": "pip install y" }),
    )
    .await;
    assert_eq!(asked(&host), 4, "with the network on, each command asks");
    call(
        &host,
        "task2",
        &offline,
        ApprovalMode::Ask,
        json!({ "command": "true" }),
    )
    .await;
    assert_eq!(asked(&host), 5, "another task asks for itself");
    // "Refuse" keeps nothing.
    *host.answer.lock().unwrap() = ApprovalDecision::Deny;
    call(
        &host,
        "task3",
        &offline,
        ApprovalMode::Ask,
        json!({ "command": "true" }),
    )
    .await;
    assert!(!crate::chat::grants::allowed(
        dir,
        "task3",
        task_commands::GRANT
    ));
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
    let host = TestHost::new();
    // Whatever a card asks here (a path under `/etc` asks), the user says yes.
    *host.answer.lock().unwrap() = ApprovalDecision::Once;
    let cache = tempfile::tempdir().unwrap();
    host.registry
        .register(crate::tools::connectors::bash::BashConnector::for_tests(
            host.dir.path(),
            cache.path(),
        ));
    let tree = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    std::fs::write(
        tree.path().join("calc.py"),
        "def soma(a, b):\n    return a - b\n",
    )
    .unwrap();
    std::fs::write(
        tree.path().join("test_calc.py"),
        "import unittest\nfrom calc import soma\n\nclass T(unittest.TestCase):\n    def test_soma(self):\n        self.assertEqual(soma(2, 3), 5)\n",
    )
    .unwrap();
    let scope = task_scope(tree.path(), Network::Off);
    // `-B`: the fix keeps the file's size, so a cached bytecode file of the same second would hide it.
    let tests = || {
        call(
            &host,
            "t",
            &scope,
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
    let text = call(&host, "t", &scope, ApprovalMode::Auto, input)
        .await
        .text;
    let ran: Value = serde_json::from_str(&text).unwrap_or_else(|_| panic!("{text}"));
    let stdout = ran["stdout"].as_str().unwrap();
    assert!(!stdout.contains("wrote"), "{ran}");
    assert_eq!(stdout.matches("refused").count(), 2, "{ran}");
    assert!(!outside.path().join("x.txt").exists());
    assert!(std::fs::read_to_string(tree.path().join("calc.py"))
        .unwrap()
        .contains("a + b"));
    let passing: Value = serde_json::from_str(&tests().await.text).unwrap();
    assert_eq!(passing["exit_code"], 0, "{passing}");
    assert_ne!(passing["isolation"], "none", "{passing}");
}

/// A scheduled run of a code task set to pause for approval (U2-01, `ux-unattended-trust`):
/// its first sandboxed command waits on a card instead of being refused, the yes is the task's
/// grant, and later test runs go on without a card. Set to refuse, it refuses without one, and
/// what is hard to undo is refused even when it pauses (R6.4).
#[tokio::test]
async fn a_pausing_scheduled_task_asks_once_and_its_grant_covers_later_runs() {
    use crate::chat::scheduled_runs::{ScheduledRun, ScheduledRuns};
    for pauses in [true, false] {
        let host = TestHost::new();
        *host.answer.lock().unwrap() = ApprovalDecision::Once;
        let runs = host.state.part::<ScheduledRuns>();
        assert!(runs.begin(ScheduledRun {
            task_id: "t1".into(),
            title: "Nightly tests".into(),
            wait: pauses.then(|| std::time::Duration::from_secs(3600)),
            keep_awake: false,
        }));
        runs.attach("t1", "task1");
        let tree = tempfile::tempdir().unwrap();
        let offline = task_scope(tree.path(), Network::Off);
        let dir = host.dir.path();
        if !crate::tools::connectors::bash::task_sandboxed(&offline, dir) {
            return;
        }
        let mut results = Vec::new();
        for _ in 0..3 {
            let done = call(
                &host,
                "task1",
                &offline,
                ApprovalMode::Unattended,
                json!({ "command": "python3 -m pytest" }),
            )
            .await;
            results.push(done.text);
        }
        if !pauses {
            assert_eq!(asked(&host), 0, "a run set to refuse shows no card");
            assert!(results.iter().all(|t| t.contains("may not make changes")));
            assert!(!crate::chat::grants::allowed(
                dir,
                "task1",
                task_commands::GRANT
            ));
            continue;
        }
        assert_eq!(
            asked(&host),
            1,
            "one card, then the grant covers the next runs"
        );
        assert!(host.reasons.lock().unwrap()[0].contains(crate::chat::approval::TASK_SANDBOX));
        assert!(crate::chat::grants::allowed(
            dir,
            "task1",
            task_commands::GRANT
        ));
        assert!(results.iter().all(|t| !t.contains("may not make changes")));
        let risky = call(
            &host,
            "task1",
            &offline,
            ApprovalMode::Unattended,
            json!({ "command": "rm -rf build" }),
        )
        .await;
        assert_eq!(asked(&host), 1, "no card for what is hard to undo");
        assert!(risky.is_error && risky.text.contains("nobody is watching"));
    }
}
