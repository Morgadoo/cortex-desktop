//! A code task's background command (`terminal_start`) runs on this computer, outside the
//! sandbox its `run` gets: found in R1.4's check in the app, where "Do everything" let one write
//! into another task's worktree. In a code task it asks in every mode, the card says why, and a
//! run nobody watches never starts one.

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

/// "Do everything" asks before a task's background command, and the card says it runs outside
/// the sandbox; refused, nothing runs, so a write outside the worktree never happens.
#[tokio::test]
async fn a_task_background_command_asks_even_in_do_everything() {
    let outside = tempfile::tempdir().unwrap();
    let target = outside.path().join("from-task.txt");
    let command = format!("echo x > '{}'", target.display());
    let Some((host, chat, tree, _base)) = task_with(&command) else {
        return;
    };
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
    assert!(!target.exists());
}

/// A scheduled run allowed to make changes starts no background command in a code task: nobody
/// is there to see that it would run outside the sandbox.
#[tokio::test]
async fn a_scheduled_task_run_never_starts_a_background_command() {
    let Some((host, chat, tree, _base)) = task_with("true") else {
        return;
    };
    run(&host, &in_task(&chat, &tree, ApprovalMode::Autonomous))
        .await
        .unwrap();
    assert!(host.approvals.lock().unwrap().is_empty(), "no card");
    let saved = store::load_conversation(host.dir.path(), &chat).unwrap();
    let text = serde_json::to_string(&saved.messages).unwrap();
    assert!(text.contains("nobody is watching"), "{text}");
    assert!(text.contains("outside the task"), "{text}");
}
