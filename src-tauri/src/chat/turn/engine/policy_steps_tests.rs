//! Twenty ordinary steps of a code task in Automatic, with its real sandbox (change
//! `automatic-scope`, row V7): how many cards they take, and how long. Run with `--nocapture` to
//! read the time, the baseline that the one decision is compared with.

use std::sync::Arc;

use rig_core::test_utils::MockCompletionModel;
use serde_json::json;

use super::policy_tests::{code_task, repository};
use super::turn_tests::{calls, request, run, says, tool_ends};
use super::*;
use crate::chat::host::testing::TestHost;
use crate::tools::connectors::bash::{sandbox_available, BashConnector};
use crate::tools::connectors::filesystem::FilesystemConnector;
use crate::tools::registry::ApprovalDecision;

/// The calls, in order. A sandboxed task has no repository inside it, so its `git commit` runs
/// and reports that; what counts here is that nobody is asked.
fn steps(tree: &std::path::Path) -> Vec<(&'static str, Value)> {
    let file = |name: &str| tree.join(name);
    let sh = |command: &str| ("bash__run", json!({ "command": command }));
    let write = |name: &str, content: &str| {
        (
            "filesystem__fs_write",
            json!({ "path": file(name), "content": content }),
        )
    };
    let read = |name: &str| ("filesystem__fs_read", json!({ "path": file(name) }));
    vec![
        read("a.txt"),
        sh("ls"),
        write("sum.sh", "echo $(( $1 + $2 ))\n"),
        read("sum.sh"),
        write("check.sh", "test \"$(sh sum.sh 2 2)\" = 4 && echo passed\n"),
        sh("sh check.sh"),
        sh("mkdir -p build"),
        write("build/out.txt", "built\n"),
        sh("cat build/out.txt"),
        (
            sandbox::RUN_CODE,
            json!({ "language": "bash", "code": "sh sum.sh 3 4" }),
        ),
        write("a.txt", "a\nb\n"),
        sh("grep -c b a.txt"),
        sh("cp a.txt copy.txt"),
        (
            terminal::START,
            json!({ "command": "echo ready > ready.txt" }),
        ),
        sh("rm -rf build"),
        sh("rm copy.txt"),
        sh("sh check.sh | tail -1"),
        write("notes.md", "How to add two numbers.\n"),
        read("notes.md"),
        sh("git commit -am 'Add a sum script'"),
    ]
}

#[tokio::test]
async fn twenty_reversible_steps_take_no_card() {
    if !sandbox_available() || sandbox::bubblewrap().is_none() {
        eprintln!("not checked here: twenty steps need bubblewrap");
        return;
    }
    let cards = twenty_steps(true).await;
    assert!(cards.is_empty(), "{cards:?}");
}

/// Where nothing isolates the task, one yes covers the same twenty steps.
#[tokio::test]
async fn twenty_reversible_steps_take_one_card_without_isolation() {
    let cards = twenty_steps(false).await;
    assert_eq!(cards.len(), 1, "{cards:?}");
    assert!(cards[0].contains("nothing isolates it"), "{cards:?}");
}

/// Runs the twenty steps and returns the reasons of the cards they took, each allowed once.
async fn twenty_steps(isolated: bool) -> Vec<String> {
    let host = Arc::new(TestHost::new());
    let base = tempfile::tempdir().unwrap();
    let cache = tempfile::tempdir().unwrap();
    let Some(repo) = repository(&host, base.path()) else {
        panic!("this test needs git");
    };
    if !isolated {
        let mut without = sandbox::unsandboxed_for_test().lock().unwrap();
        without.push(host.dir.path().to_path_buf());
    }
    *host.answer.lock().unwrap() = ApprovalDecision::Once;
    let (chat, tree) = code_task(&host, base.path(), &repo);
    host.registry
        .register(FilesystemConnector::in_app_data(base.path()));
    host.registry
        .register(BashConnector::for_tests(host.dir.path(), cache.path()));

    let steps = steps(&tree);
    assert_eq!(steps.len(), 20);
    let mut turns: Vec<_> = steps
        .iter()
        .map(|(name, input)| calls(name, input.clone()))
        .collect();
    turns.push(says("Done."));
    host.model(
        "mock/main",
        MockCompletionModel::from_stream_turns(turns).erase(),
    );
    let mut asked = request("Add a sum script", ApprovalMode::Auto);
    asked.conversation_id = chat;
    asked.workdir = Some(tree.to_string_lossy().into_owned());
    asked.max_steps = Some(30);

    let started = std::time::Instant::now();
    run(&host, &asked).await.unwrap();
    eprintln!("twenty steps took {:?}", started.elapsed());

    let ends = tool_ends(&host);
    assert_eq!(ends.len(), 20, "{ends:?}");
    for ((name, input), (text, failed)) in steps.iter().zip(&ends).take(19) {
        assert!(!failed, "{name} {input}: {text}");
    }
    assert!(ends[5].0.contains("passed") && ends[16].0.contains("passed"));
    assert!(!tree.join("build").exists() && !tree.join("copy.txt").exists());
    assert!(tree.join("ready.txt").exists() && tree.join("notes.md").exists());
    let reasons = host.reasons.lock().unwrap().clone();
    assert_eq!(reasons.len(), host.approvals.lock().unwrap().len());
    reasons
}
