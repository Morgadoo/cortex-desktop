//! Commands that only read never ask (change `dogfood-fixes-1`): in a code task's sandbox any
//! read-only command runs without a card, even before the task's first yes; one that writes still
//! asks; and on this computer a read-only command that names a path outside its folder asks.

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

async fn call(host: &TestHost, scope: &SessionScope, command: &str) -> Outcome {
    execute_with(
        &Default::default(),
        host,
        std::sync::Arc::new(Decisor::new()),
        &run_tool(),
        json!({ "command": command }),
        ApprovalMode::Ask,
        false,
        "task1",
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

#[tokio::test]
async fn in_a_task_s_sandbox_reading_never_asks_and_writing_does() {
    let host = TestHost::new();
    *host.answer.lock().unwrap() = ApprovalDecision::Deny;
    let tree = tempfile::tempdir().unwrap();
    std::fs::write(tree.path().join("a.ts"), "const runs = 1;\n").unwrap();
    let scope = SessionScope {
        roots: vec![ScopedRoot {
            path: tree.path().to_path_buf(),
            write: true,
            shell: true,
            origin: RootOrigin::Worktree,
        }],
        network: Network::Off,
        ..SessionScope::global()
    };
    if !crate::tools::connectors::bash::task_sandboxed(&scope, host.dir.path()) {
        // No sandbox here: a task's commands run on this computer and the test has nothing to say.
        return;
    }
    for command in [
        "grep -rn runs .",
        "sed -n '1,5p' a.ts",
        "ls -la && wc -l a.ts",
        "cat a.ts | head -1",
    ] {
        let got = call(&host, &scope, command).await;
        assert!(!got.text.contains("declined"), "{command}: {}", got.text);
    }
    assert_eq!(asked(&host), 0, "no card for reading");
    for command in [
        "sed -i 's/1/2/' a.ts",
        "grep runs a.ts > out.txt",
        "npm test",
    ] {
        call(&host, &scope, command).await;
    }
    assert_eq!(asked(&host), 3, "each write asks (and was refused here)");
    assert_eq!(
        std::fs::read_to_string(tree.path().join("a.ts")).unwrap(),
        "const runs = 1;\n"
    );
}

#[test]
fn on_this_computer_only_commands_kept_in_their_folder_read_only() {
    let run = run_tool();
    let input = |c: &str| json!({ "command": c });
    assert!(task_commands::reads_only(
        &run,
        &input("grep -rn x src"),
        false
    ));
    assert!(!task_commands::reads_only(
        &run,
        &input("cat ~/.ssh/id_ed25519"),
        false
    ));
    assert!(
        task_commands::reads_only(&run, &input("cat /etc/hostname"), true),
        "sandbox: no home there"
    );
    assert!(!task_commands::reads_only(&run, &input("rm -rf x"), true));
    // And the kernel's rule sees the same for the approval modes, Plan included.
    assert!(!needs_approval(
        &run,
        &input("grep -rn x src"),
        ApprovalMode::Plan
    ));
    // Git reads settings that can name programs, so on this computer it asks (owner's decision,
    // 22/12).
    assert!(task_commands::reads_only(&run, &input("git diff"), true));
    assert!(needs_approval(&run, &input("git diff"), ApprovalMode::Plan));
    assert!(needs_approval(
        &run,
        &input("cat /etc/passwd"),
        ApprovalMode::Plan
    ));
}
