//! Commands that only read never ask (change `dogfood-fixes-1`): in a code task's sandbox any
//! read-only command runs without a card, even before the task's first yes; one that writes still
//! asks; and on this computer a read-only command that names a path outside its folder asks.

use super::isolation_tests::{setup, Task};
use super::test_calls::execute_with;
use super::*;
use crate::chat::host::testing::TestHost;
use crate::chat::models::decisor::Decisor;
#[cfg(unix)]
use crate::chat::sandbox;
use crate::tools::registry::ApprovalDecision;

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

async fn call(host: &TestHost, task: &Task, command: &str) -> Outcome {
    execute_with(
        host,
        std::sync::Arc::new(Decisor::new()),
        &run_tool(),
        json!({ "command": command }),
        ApprovalMode::Ask,
        &task.chat,
        &task.scope,
        &crate::chat::computer::Target::Host,
    )
    .await
}

fn asked(host: &TestHost) -> usize {
    host.approvals.lock().unwrap().len()
}

#[tokio::test]
async fn in_a_task_s_sandbox_reading_never_asks_and_writing_does() {
    let Some(s) = setup() else { return };
    let (host, task) = (&s.host, &s.alpha);
    *host.answer.lock().unwrap() = ApprovalDecision::Deny;
    std::fs::write(task.tree.join("a.ts"), "const runs = 1;\n").unwrap();
    if !crate::tools::connectors::bash::task_sandboxed(&task.scope, host.dir.path()) {
        // No sandbox here: a task's commands run on this computer and the test has nothing to say.
        return;
    }
    for command in [
        "grep -rn runs .",
        "sed -n '1,5p' a.ts",
        "ls -la && wc -l a.ts",
        "cat a.ts | head -1",
    ] {
        let got = call(host, task, command).await;
        assert!(!got.text.contains("declined"), "{command}: {}", got.text);
    }
    assert_eq!(asked(host), 0, "no card for reading");
    for command in [
        "sed -i 's/1/2/' a.ts",
        "grep runs a.ts > out.txt",
        "npm test",
    ] {
        call(host, task, command).await;
    }
    assert_eq!(asked(host), 3, "each write asks (and was refused here)");
    assert_eq!(
        std::fs::read_to_string(task.tree.join("a.ts")).unwrap(),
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
    // And the kernel's rule sees the same, for Plan too.
    assert!(reads_only(&run, &input("grep -rn x src")));
    assert!(!reads_only(&run, &input("cat /etc/passwd")));
    // Git can start other programs, so it counts as reading only where it is isolated.
    assert!(!reads_only(&run, &input("git diff")));
    assert!(!task_commands::reads_only(&run, &input("git diff"), false));
    assert!(task_commands::reads_only(&run, &input("git diff"), true));
}

/// A link in the folder leads where it points, however the command gets to it: by name, by a
/// pattern, in an option, after `cd`, or by an option that follows every link.
#[cfg(unix)]
#[tokio::test]
async fn on_this_computer_reading_through_a_link_out_of_the_folder_asks() {
    let Some(s) = setup() else { return };
    let (host, task) = (&s.host, &s.alpha);
    {
        let mut without = sandbox::unsandboxed_for_test().lock().unwrap();
        without.push(host.dir.path().to_path_buf());
    }
    *host.answer.lock().unwrap() = ApprovalDecision::Deny;
    let outside = tempfile::tempdir().unwrap();
    std::fs::write(outside.path().join("private.txt"), "PRIVATE\n").unwrap();
    std::fs::write(task.tree.join("own.txt"), "own\n").unwrap();
    std::fs::create_dir(task.tree.join("sub")).unwrap();
    let link = |to: &std::path::Path, name: &str| {
        std::os::unix::fs::symlink(to, task.tree.join(name)).unwrap();
    };
    link(&outside.path().join("private.txt"), "link.txt");
    link(&outside.path().join("private.txt"), "sub/inner.txt");
    link(outside.path(), "folder");
    link(std::path::Path::new("own.txt"), "same.txt");
    for (n, command) in [
        "cat link.txt",
        "cat own.txt link.txt",
        "head -n 5 ./link.txt",
        "cat folder/private.txt",
        "cd folder && cat private.txt",
        "cd sub && cat inner.txt",
        "cat l*.txt",
        "cat sub/*",
        "grep --file=link.txt own.txt",
        "grep -flink.txt own.txt",
        "grep -R PRIVATE .",
        "rg --follow PRIVATE",
        "find -L . -name private.txt",
        "diff -r sub folder",
        "wc --files0-from=own.txt",
        "cd && ls",
    ]
    .into_iter()
    .enumerate()
    {
        let got = call(host, task, command).await;
        assert!(!got.text.contains("PRIVATE"), "{command}: {}", got.text);
        assert_eq!(asked(host), n + 1, "{command}: {}", got.text);
    }
    let before = asked(host);
    for command in [
        "cat own.txt",
        "cat same.txt",
        "cat o*.txt",
        "cd sub && ls",
        "grep -rn own .",
        "find . -name '*.txt'",
    ] {
        let got = call(host, task, command).await;
        assert!(!got.is_error, "{command}: {}", got.text);
    }
    assert_eq!(asked(host), before, "what stays in the folder never asks");
}
