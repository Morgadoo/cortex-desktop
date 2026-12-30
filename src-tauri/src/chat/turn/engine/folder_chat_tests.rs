//! A Code chat in a folder that is not a task's worktree, in Automatic (change
//! `automatic-scope`): no command that may do more than read runs on this computer without
//! isolation or the person's one yes for the chat, in the foreground or left running, whatever
//! the folder's own reader answers.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use cortex_kernel::approval::code_auto::Decision;
use rig_core::test_utils::MockCompletionModel;
use serde_json::json;

use super::policy_tests::repository;
use super::turn_tests::{calls, request, run, says, tool_ends};
use super::*;
use crate::chat::folder_points::{self, FolderPick};
use crate::chat::grants;
use crate::chat::host::testing::TestHost;
use crate::tools::allowed_folder::AllowedFolder;
use crate::tools::connectors::bash::BashConnector;
use crate::tools::registry::ApprovalDecision;

/// One chat of the folder `repo`, on a computer where nothing isolates commands.
fn folder_chat(base: &Path) -> Option<(Arc<TestHost>, PathBuf)> {
    let host = Arc::new(TestHost::new());
    let repo = repository(&host, base)?;
    let mut without = sandbox::unsandboxed_for_test().lock().unwrap();
    without.push(host.dir.path().to_path_buf());
    host.registry
        .register(BashConnector::for_tests(host.dir.path(), base));
    Some((host, repo))
}

/// One turn in Automatic whose model makes `call`; what came back.
async fn turn(host: &Arc<TestHost>, repo: &Path, call: (&str, &str)) -> (String, bool) {
    // The last answer is for the reminder a turn that changed no file may get.
    let turns = vec![
        calls(call.0, json!({ "command": call.1 })),
        says("Done."),
        says("Nothing to change."),
    ];
    let model = MockCompletionModel::from_stream_turns(turns).erase();
    host.model("mock/main", model);
    let mut asked = request("Work here", ApprovalMode::Auto);
    asked.workdir = Some(repo.to_string_lossy().into_owned());
    run(host, &asked).await.unwrap();
    tool_ends(host).pop().unwrap()
}

/// What the folder's own reader says about `command` there.
fn reader(host: &TestHost, tool: &str, command: &str) -> Option<Decision> {
    let dir = host.dir.path();
    let chat = store::load_conversation(dir, "chat-1").unwrap();
    let folders = host.code_folders.lock().unwrap().clone();
    let runtime = crate::tools::session_scope::Runtime::Sandbox;
    let scope = crate::chat::scope::scope_for(&chat, None, None, &folders, runtime, Vec::new());
    let (connector, name) = match tool {
        terminal::START => ("terminal", "start"),
        _ => ("bash", "run"),
    };
    let tool = ChatTool {
        name: format!("{connector}__{name}"),
        description: String::new(),
        parameters: json!({}),
        connector_id: Some(connector.into()),
        tool_name: name.into(),
        read_only: false,
    };
    let input = json!({ "command": command });
    assert!(tools::code_auto::enabled(ApprovalMode::Auto, &scope, dir));
    tools::code_auto::decision(&scope, dir, "chat-1", &tool, &input, false)
}

/// The reader lets these run, and the kernel proves none of them to only read.
const COMMANDS: [&str; 4] = [
    "touch ran.txt",
    "echo x > ran.txt",
    "mkdir -p out",
    "git add a.txt",
];

#[tokio::test]
async fn no_command_runs_here_without_the_chats_yes() {
    for tool in ["bash__run", terminal::START] {
        let base = tempfile::tempdir().unwrap();
        let Some((host, repo)) = folder_chat(base.path()) else {
            return;
        };
        *host.answer.lock().unwrap() = ApprovalDecision::Deny;
        for (i, command) in COMMANDS.into_iter().enumerate() {
            let (text, failed) = turn(&host, &repo, (tool, command)).await;
            assert!(
                failed && text.contains("declined"),
                "{tool} {command}: {text}"
            );
            assert_eq!(
                host.approvals.lock().unwrap().len(),
                i + 1,
                "{tool} {command}"
            );
            // The reader would let it run: its answer is not enough here.
            let read = reader(&host, tool, command);
            assert_eq!(read, Some(Decision::Run), "{tool} {command}");
        }
        let reasons = host.reasons.lock().unwrap().clone();
        let isolates = |r: &String| r.contains(cortex_kernel::approval::OUTSIDE_SANDBOX);
        assert!(reasons.iter().all(isolates), "{reasons:?}");
        assert!(
            !repo.join("ran.txt").exists() && !repo.join("out").exists(),
            "{tool}"
        );
        assert!(host.terminals().list("chat-1").is_empty(), "{tool}");
        assert!(grants::list(host.dir.path()).is_empty(), "{tool}");
    }
}

#[tokio::test]
async fn a_command_proven_to_only_read_needs_no_card() {
    let base = tempfile::tempdir().unwrap();
    let Some((host, repo)) = folder_chat(base.path()) else {
        return;
    };
    *host.answer.lock().unwrap() = ApprovalDecision::Deny;
    for command in ["ls", "wc -l a.txt", "grep -n a a.txt | head -1"] {
        let (text, failed) = turn(&host, &repo, ("bash__run", command)).await;
        assert!(!failed, "{command}: {text}");
    }
    assert!(host.approvals.lock().unwrap().is_empty());
    // Naming a place outside the folder is no longer reading here, and Git can start
    // other programs, so it counts as reading only where it is isolated.
    for (i, command) in ["cat ../secret.txt", "git status"].into_iter().enumerate() {
        turn(&host, &repo, ("bash__run", command)).await;
        assert_eq!(host.approvals.lock().unwrap().len(), i + 1, "{command}");
    }
}

/// What the model runs in ordinary work: one card for the chat, whatever the commands print.
#[tokio::test]
async fn ordinary_commands_take_one_card() {
    let base = tempfile::tempdir().unwrap();
    let Some((host, repo)) = folder_chat(base.path()) else {
        return;
    };
    *host.answer.lock().unwrap() = ApprovalDecision::Once;
    for command in [
        "npm run build",
        "npm test 2>&1 | tail -20",
        "python3 -c 'print(1)'",
        "echo $(date) > when.txt",
        "for f in *.txt; do wc -l $f; done",
        "git ls-files | xargs ls",
        "sh -c 'exit 0' && git add -A && git commit -qm 'Work'",
    ] {
        let (text, _) = turn(&host, &repo, ("bash__run", command)).await;
        // No approval gate is attached to the test's registry, so its own card is this refusal.
        assert!(!text.contains("not approved"), "{command}: {text}");
        let cards = host.reasons.lock().unwrap().clone();
        assert_eq!(cards.len(), 1, "{command}: {cards:?}");
    }
    // The chat has read what commands printed, so a program that sends still asks about that.
    let away = "curl -s https://example.invalid/";
    let (text, _) = turn(&host, &repo, ("bash__run", away)).await;
    assert!(text.contains("not approved"), "{text}");
    // A server on this computer can be sent anything the person's own work needs to try it.
    if tools::code_auto::curl_is_direct() {
        for asks in ["", "-X POST -d 'name=x' "] {
            let command = format!("curl -s {asks}http://127.0.0.1:9/");
            let (text, _) = turn(&host, &repo, ("bash__run", &command)).await;
            assert!(!text.contains("not approved"), "{command}: {text}");
        }
    }
    assert_eq!(host.reasons.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn one_yes_covers_the_chats_commands_in_both_places_until_it_is_taken_back() {
    let base = tempfile::tempdir().unwrap();
    let Some((host, repo)) = folder_chat(base.path()) else {
        return;
    };
    *host.answer.lock().unwrap() = ApprovalDecision::Once;
    for call in [
        ("bash__run", "touch one.txt"),
        ("bash__run", "git add one.txt"),
        (terminal::START, "touch two.txt"),
    ] {
        let (text, failed) = turn(&host, &repo, call).await;
        assert!(!failed, "{call:?}: {text}");
    }
    assert_eq!(host.approvals.lock().unwrap().len(), 1, "one card");
    assert!(repo.join("one.txt").exists() && repo.join("two.txt").exists());
    // What leaves the folder still asks.
    *host.answer.lock().unwrap() = ApprovalDecision::Deny;
    turn(&host, &repo, ("bash__run", "git push")).await;
    assert_eq!(host.approvals.lock().unwrap().len(), 2);
    let kept = grants::list(host.dir.path());
    assert_eq!(kept.len(), 1, "{kept:?}");
    grants::revoke(host.dir.path(), &kept[0].id).unwrap();
    let (text, _) = turn(&host, &repo, ("bash__run", "touch three.txt")).await;
    assert!(text.contains("declined"), "{text}");
    assert!(!repo.join("three.txt").exists());
}

/// The chat's yes covers a delete by name once the whole folder is saved, and the file goes back.
#[tokio::test]
async fn the_chats_yes_covers_a_delete_that_goes_back() {
    let base = tempfile::tempdir().unwrap();
    let Some((host, repo)) = folder_chat(base.path()) else {
        return;
    };
    // Without that yes it asks.
    let (text, failed) = turn(&host, &repo, ("bash__run", "rm a.txt")).await;
    assert!(failed && text.contains("declined"), "{text}");
    *host.answer.lock().unwrap() = ApprovalDecision::Always;
    let (text, failed) = turn(&host, &repo, ("bash__run", "touch b.txt")).await;
    assert!(!failed, "{text}");
    *host.answer.lock().unwrap() = ApprovalDecision::Deny;
    assert_eq!(host.approvals.lock().unwrap().len(), 2);
    let (text, failed) = turn(&host, &repo, ("bash__run", "rm a.txt")).await;
    assert!(!failed && !repo.join("a.txt").exists(), "{text}");
    assert_eq!(host.approvals.lock().unwrap().len(), 2);
    let (dir, folder) = (host.dir.path(), AllowedFolder::from(repo.clone()));
    let newest = folder_points::list(dir, &folder, "chat-1").unwrap()[0].n;
    let plan = folder_points::plan_for(dir, &folder, "chat-1", newest).unwrap();
    let picked: Vec<_> = (plan.lines.into_iter())
        .map(|line| FolderPick {
            path: line.path,
            seen: line.seen,
        })
        .collect();
    let settings = Default::default();
    folder_points::go_back(dir, &folder, "chat-1", newest, &picked, &settings).unwrap();
    assert_eq!(std::fs::read_to_string(repo.join("a.txt")).unwrap(), "a\n");
}

/// Where the folder cannot be saved, or what goes is not named, the chat's yes covers no delete.
#[tokio::test]
async fn a_delete_that_cannot_go_back_asks_after_the_chats_yes() {
    let base = tempfile::tempdir().unwrap();
    let Some((host, repo)) = folder_chat(base.path()) else {
        return;
    };
    *host.answer.lock().unwrap() = ApprovalDecision::Always;
    let (text, failed) = turn(&host, &repo, ("bash__run", "touch b.txt")).await;
    assert!(!failed, "{text}");
    *host.answer.lock().unwrap() = ApprovalDecision::Deny;
    let (text, failed) = turn(&host, &repo, ("bash__run", "rm *.txt")).await;
    assert!(failed && text.contains("declined"), "{text}");
    let big = std::fs::File::create(repo.join("big.bin")).unwrap();
    big.set_len(257 * 1024 * 1024).unwrap();
    let (text, failed) = turn(&host, &repo, ("bash__run", "rm a.txt")).await;
    assert!(failed && text.contains("declined"), "{text}");
    assert_eq!(host.approvals.lock().unwrap().len(), 3);
    assert!(repo.join("a.txt").exists() && repo.join("b.txt").exists());
}
