//! A code task's background command (`terminal_start`). Found in R1.4's check in the app: on
//! this computer, "Do everything" let one write into another task's worktree. Now it runs in the
//! task's sandbox (change `sandboxed-background`), under the task's one approval; where no
//! sandbox runs, or the user chose this computer, it asks in every mode, the card says why and
//! keeps nothing, and a run nobody watches never starts one.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use rig_core::test_utils::MockCompletionModel;
use serde_json::json;

use super::turn_tests::{calls, request, run, says};
use super::*;
use crate::chat::host::testing::TestHost;
use crate::tools::registry::ApprovalDecision;

const MODEL: &str = "mock/main";

/// A host with one code task whose model asks to start `command`, then answers. Returns the
/// host, the task's chat and its worktree. None where git is missing.
fn task_with(command: &str) -> Option<(Arc<TestHost>, String, PathBuf, tempfile::TempDir)> {
    let git = |dir: &Path, args: &[&str]| {
        std::process::Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .env("GIT_AUTHOR_NAME", "t")
            .env("GIT_AUTHOR_EMAIL", "t@t")
            .env("GIT_COMMITTER_NAME", "t")
            .env("GIT_COMMITTER_EMAIL", "t@t")
            .status()
            .is_ok_and(|s| s.success())
    };
    let base = tempfile::tempdir().unwrap();
    let repo = base.path().canonicalize().unwrap().join("app");
    std::fs::create_dir_all(&repo).unwrap();
    if !git(&repo, &["init", "-q"]) {
        return None;
    }
    std::fs::write(repo.join("a.txt"), "a\n").unwrap();
    assert!(git(&repo, &["add", "."]) && git(&repo, &["commit", "-qm", "first"]));
    let host = Arc::new(TestHost::new());
    let config = host.dir.path();
    let approved = vec![repo.clone()];
    *host.code_folders.lock().unwrap() = approved.clone();
    let added = crate::chat::code::add_repo(
        config,
        &approved,
        &crate::chat::code::PickedFolders::default(),
        repo.to_str().unwrap(),
    )
    .unwrap();
    let task = crate::chat::code::create_task(
        config,
        &base.path().join("worktrees"),
        &approved,
        &added.id,
        "Serve",
    )
    .unwrap();
    host.model(
        MODEL,
        MockCompletionModel::from_stream_turns(vec![
            calls(terminal::START, json!({ "command": command })),
            says("Done."),
        ])
        .erase(),
    );
    Some((
        host,
        task.conversations[0].clone(),
        PathBuf::from(task.worktree),
        base,
    ))
}

fn in_task(chat: &str, tree: &Path, mode: ApprovalMode) -> TurnRequest {
    let mut asked = request("Start the server", mode);
    asked.conversation_id = chat.into();
    asked.workdir = Some(tree.to_string_lossy().into_owned());
    asked
}

/// Where no sandbox runs (macOS, Windows, Linux without bubblewrap), as a test makes it here.
fn without_sandbox(host: &TestHost) {
    crate::chat::sandbox::unsandboxed_for_test()
        .lock()
        .unwrap()
        .push(host.dir.path().to_path_buf());
}

/// Without a sandbox, "Do everything" asks before a task's background command, and the card
/// says it runs outside the sandbox and that it asks every time; refused, nothing runs, so a
/// write outside the worktree never happens.
#[tokio::test]
async fn a_task_background_command_asks_even_in_do_everything() {
    let outside = tempfile::tempdir().unwrap();
    let target = outside.path().join("from-task.txt");
    let command = format!("echo x > '{}'", target.display());
    let Some((host, chat, tree, _base)) = task_with(&command) else {
        return;
    };
    without_sandbox(&host);
    *host.answer.lock().unwrap() = ApprovalDecision::Deny;
    run(&host, &in_task(&chat, &tree, ApprovalMode::Auto))
        .await
        .unwrap();
    assert_eq!(host.approvals.lock().unwrap().len(), 1, "one card");
    let reasons = host.reasons.lock().unwrap().clone();
    assert!(
        reasons[0].contains(cortex_kernel::approval::OUTSIDE_SANDBOX),
        "{reasons:?}"
    );
    assert!(
        reasons[0].contains(crate::chat::approval::ONCE_ONLY),
        "no Always allow: {reasons:?}"
    );
    assert!(!target.exists());
}

/// Without a sandbox, a scheduled run allowed to make changes starts no background command in a
/// code task: nobody is there to see that it would run outside the sandbox.
#[tokio::test]
async fn a_scheduled_task_run_never_starts_a_background_command() {
    let Some((host, chat, tree, _base)) = task_with("true") else {
        return;
    };
    without_sandbox(&host);
    run(&host, &in_task(&chat, &tree, ApprovalMode::Autonomous))
        .await
        .unwrap();
    assert!(host.approvals.lock().unwrap().is_empty(), "no card");
    let saved = store::load_conversation(host.dir.path(), &chat).unwrap();
    let text = serde_json::to_string(&saved.messages).unwrap();
    assert!(text.contains("nobody is watching"), "{text}");
    assert!(text.contains("outside the task"), "{text}");
}

/// Waits up to five seconds for `path` to appear.
async fn appears(path: &Path) -> bool {
    for _ in 0..50 {
        if path.exists() {
            return true;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    false
}

/// Whether a code task's background command can run in a sandbox here.
fn sandbox_here() -> bool {
    crate::chat::sandbox::bubblewrap().is_some()
}

#[tokio::test]
async fn delegated_background_commands_inherit_the_task_scope_and_mode() {
    if !sandbox_here() {
        return;
    }
    for mode in [ApprovalMode::Auto, ApprovalMode::Ask] {
        let Some((host, chat, tree, _base)) = task_with("true") else {
            return;
        };
        let command = "wc -lc a.txt; grep -n '^a' a.txt";
        let model = MockCompletionModel::from_stream_turns(vec![
            calls(
                builtins::DELEGATE,
                json!({"tasks":[{"title":"Count", "instructions":"Inspect a.txt"}]}),
            ),
            calls(terminal::START, json!({"command":command})),
            says("I checked the file in the task and finished the requested inspection."),
            says("Done."),
        ]);
        host.model(MODEL, model.clone().erase());
        *host.answer.lock().unwrap() = ApprovalDecision::Deny;
        run(&host, &in_task(&chat, &tree, mode)).await.unwrap();
        let result = serde_json::to_string(&model.requests()[2].chat_history).unwrap();
        if mode == ApprovalMode::Auto {
            assert!(host.approvals.lock().unwrap().is_empty());
            assert!(result.contains("in the task's sandbox"), "{result}");
            assert!(result.contains("1:a"), "{result}");
        } else {
            assert_eq!(host.approvals.lock().unwrap().len(), 1);
            assert!(result.contains("declined"), "{result}");
        }
    }
}

#[tokio::test]
async fn a_worker_cannot_restore_a_terminal_disabled_by_the_parent() {
    let Some((host, chat, tree, _base)) = task_with("true") else {
        return;
    };
    let model = MockCompletionModel::from_stream_turns(vec![
        calls(
            builtins::DELEGATE,
            json!({"tasks":[{"title":"Count", "instructions":"Inspect a.txt"}]}),
        ),
        calls(terminal::START, json!({"command":"true"})),
        says("I could not start a command because the terminal was disabled."),
        says("Done."),
    ]);
    host.model(MODEL, model.clone().erase());
    let mut request = in_task(&chat, &tree, ApprovalMode::Auto);
    request.tools_off.push(terminal::START.into());
    run(&host, &request).await.unwrap();
    let result = serde_json::to_string(&model.requests()[2].chat_history).unwrap();
    assert!(result.contains("no tool named terminal_start"), "{result}");
    assert!(host.approvals.lock().unwrap().is_empty());
}

#[tokio::test]
async fn automatic_never_uses_a_task_grant_for_network_or_irreversible_commands() {
    for args in [
        json!({"command":"true", "network":true}),
        json!({"command":"git reset --hard"}),
    ] {
        let Some((host, chat, tree, _base)) = task_with("true") else {
            return;
        };
        crate::chat::grants::grant(host.dir.path(), &chat, tools::TASK_GRANT, None);
        host.model(
            MODEL,
            MockCompletionModel::from_stream_turns(vec![
                calls(terminal::START, args),
                says("Done."),
            ])
            .erase(),
        );
        *host.answer.lock().unwrap() = ApprovalDecision::Deny;
        run(&host, &in_task(&chat, &tree, ApprovalMode::Auto))
            .await
            .unwrap();
        assert_eq!(host.approvals.lock().unwrap().len(), 1);
        assert!(host.reasons.lock().unwrap()[0].contains(crate::chat::approval::ONCE_ONLY));
    }
}

#[tokio::test]
async fn automatic_asks_outside_a_task() {
    let host = Arc::new(TestHost::new());
    let folder = tempfile::tempdir().unwrap();
    let dir = folder.path().canonicalize().unwrap();
    *host.code_folders.lock().unwrap() = vec![dir.clone()];
    host.model(
        MODEL,
        MockCompletionModel::from_stream_turns(vec![
            calls(terminal::START, json!({"command":"true"})),
            says("Done."),
        ])
        .erase(),
    );
    *host.answer.lock().unwrap() = ApprovalDecision::Deny;
    run(&host, &in_task("plain-chat", &dir, ApprovalMode::Auto))
        .await
        .unwrap();
    assert_eq!(host.approvals.lock().unwrap().len(), 1);
    assert!(host.reasons.lock().unwrap()[0].contains(cortex_kernel::approval::OUTSIDE_SANDBOX));
}

/// In the sandbox, "Do everything" starts a task's background command without a card; it writes
/// in its worktree, and its writes outside it (another folder, the home folder) fail.
#[tokio::test]
async fn a_task_background_command_runs_in_the_sandbox() {
    if !sandbox_here() {
        return;
    }
    let outside = tempfile::tempdir().unwrap();
    let target = outside.path().join("from-task.txt");
    let command = format!(
        "echo x > '{}'; echo y > ~/from-task.txt; ls ~ > /dev/null 2>&1 && echo home-seen; \
         echo mine > inside.txt",
        target.display()
    );
    let Some((host, chat, tree, _base)) = task_with(&command) else {
        return;
    };
    run(&host, &in_task(&chat, &tree, ApprovalMode::Auto))
        .await
        .unwrap();
    assert!(host.approvals.lock().unwrap().is_empty(), "no card");
    assert!(
        appears(&tree.join("inside.txt")).await,
        "it ran in the worktree"
    );
    assert!(!target.exists());
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap();
    assert!(!home.join("from-task.txt").exists());
    let saved = store::load_conversation(host.dir.path(), &chat).unwrap();
    let text = serde_json::to_string(&saved.messages).unwrap();
    assert!(text.contains("in the task's sandbox"), "{text}");
    host.state.part::<terminal::Terminals>().stop_all();
}

/// "Always allow" on a sandboxed background command is kept in the task's chat only: its next one
/// starts without a card, and it is listed with the task's chat in Settings.
#[tokio::test]
async fn always_allow_on_a_sandboxed_background_command_is_kept_in_the_task() {
    if !sandbox_here() {
        return;
    }
    let Some((host, chat, tree, _base)) = task_with("echo one > one.txt") else {
        return;
    };
    *host.answer.lock().unwrap() = ApprovalDecision::Always;
    run(&host, &in_task(&chat, &tree, ApprovalMode::Ask))
        .await
        .unwrap();
    assert_eq!(host.approvals.lock().unwrap().len(), 1);
    assert!(appears(&tree.join("one.txt")).await);
    let dir = host.dir.path();
    let grants = crate::chat::grants::list(dir);
    assert!(
        grants.iter().any(|g| g.tool == "terminal__start"),
        "{grants:?}"
    );
    assert!(grants.iter().all(|g| g.conversation == chat), "{grants:?}");
    assert!(!crate::chat::grants::allowed(
        dir,
        "another-task",
        "terminal__start"
    ));
    // The next start in the same task: no card.
    host.model(
        MODEL,
        MockCompletionModel::from_stream_turns(vec![
            calls(terminal::START, json!({ "command": "echo two > two.txt" })),
            says("Done."),
        ])
        .erase(),
    );
    *host.answer.lock().unwrap() = ApprovalDecision::Deny;
    run(&host, &in_task(&chat, &tree, ApprovalMode::Ask))
        .await
        .unwrap();
    assert_eq!(host.approvals.lock().unwrap().len(), 1, "the grant answers");
    assert!(appears(&tree.join("two.txt")).await);
    host.state.part::<terminal::Terminals>().stop_all();
}

/// The user's choice to run background commands on this computer (advanced) brings the card back
/// in every mode, as where no sandbox runs.
#[tokio::test]
async fn on_this_computer_by_choice_a_task_background_command_asks() {
    let Some((host, chat, tree, _base)) = task_with("true") else {
        return;
    };
    let dir = host.dir.path();
    let mut settings = crate::chat::code::load_settings(dir);
    settings.background = crate::chat::code::TaskBackground::Computer;
    crate::chat::code::save_settings(dir, settings).unwrap();
    run(&host, &in_task(&chat, &tree, ApprovalMode::Auto))
        .await
        .unwrap();
    let reasons = host.reasons.lock().unwrap().clone();
    assert_eq!(reasons.len(), 1);
    assert!(
        reasons[0].contains(cortex_kernel::approval::OUTSIDE_SANDBOX),
        "{reasons:?}"
    );
}
