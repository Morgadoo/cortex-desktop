//! A code task's background command (`terminal_start`). Found in R1.4's check in the app: on
//! this computer, "Do everything" let one write into another task's worktree. Now it runs in the
//! task's sandbox (change `sandboxed-background`), under the task's one approval; where no
//! sandbox runs, or the user chose this computer, it asks in every mode, the card says why and
//! keeps nothing, and a run nobody watches never starts one.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use rig_core::test_utils::MockCompletionModel;
use serde_json::json;

use super::turn_tests::{calls, request, run, says, with_reviewer, with_reviewer_saying};
use super::*;
use crate::chat::host::testing::TestHost;
use crate::tools::registry::ApprovalDecision;

const MODEL: &str = "mock/main";

/// A host with one code task whose model asks to start `command`, then answers. Returns the
/// host, the task's chat and its worktree. None where git is missing.
pub(super) fn task_with(
    command: &str,
) -> Option<(Arc<TestHost>, String, PathBuf, tempfile::TempDir)> {
    let git = |dir: &Path, args: &[&str]| {
        cortex_machines::task_shell::host_git_at(dir)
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
    let approved = vec![repo.clone().into()];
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
    with_reviewer(&host, "ALLOW");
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

/// Without a sandbox, "Do everything" asks before a task's background command that writes outside
/// the worktree, and the card says so and that it asks every time; refused, nothing runs.
#[tokio::test]
async fn a_task_background_command_asks_even_in_do_everything() {
    let outside = tempfile::tempdir().unwrap();
    let target = outside.path().join("from-task.txt");
    let command = format!("echo x > '{}'", target.display());
    let Some((host, chat, tree, _base)) = task_with(&command) else {
        return;
    };
    strict(&host);
    without_sandbox(&host);
    *host.answer.lock().unwrap() = ApprovalDecision::Deny;
    run(&host, &in_task(&chat, &tree, ApprovalMode::Auto))
        .await
        .unwrap();
    assert_eq!(host.approvals.lock().unwrap().len(), 1, "one card");
    let reasons = host.reasons.lock().unwrap().clone();
    assert!(
        reasons[0].contains("outside the Code folder"),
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
    assert!(
        text.contains(cortex_kernel::approval::OUTSIDE_SANDBOX),
        "{text}"
    );
}

/// Waits up to five seconds for `path` to appear.
/// U2-01: in a scheduled run a background command waits on a card when the run pauses for
/// approval, is refused when it does not, and what is hard to undo waits on one in either mode.
#[tokio::test]
async fn background_commands_ask_in_a_pausing_run() {
    if !sandbox_here() {
        return;
    }
    for (command, pauses, mode, cards, runs) in [
        ("true", true, ApprovalMode::Unattended, 1, true),
        ("true", false, ApprovalMode::Unattended, 0, false),
        ("true", false, ApprovalMode::Autonomous, 0, true),
        ("rm -rf .", false, ApprovalMode::Autonomous, 0, false),
        ("rm -rf .", true, ApprovalMode::Unattended, 1, true),
        ("rm -rf .", true, ApprovalMode::Autonomous, 1, true),
    ] {
        let Some((host, chat, tree, _base)) = task_with(command) else {
            return;
        };
        let scheduled = host
            .state
            .part::<crate::chat::scheduled_runs::ScheduledRuns>();
        scheduled.begin(crate::chat::scheduled_runs::ScheduledRun {
            task_id: "t1".into(),
            title: "Serve".into(),
            wait: pauses.then(|| std::time::Duration::from_secs(3600)),
            keep_awake: false,
        });
        scheduled.attach("t1", &chat);
        super::unattended_tests::save_routine(&host, mode == ApprovalMode::Autonomous);
        *host.answer.lock().unwrap() = ApprovalDecision::Once;
        run(&host, &in_task(&chat, &tree, mode)).await.unwrap();
        let case = format!("{command} pauses={pauses} {mode:?}");
        assert_eq!(host.approvals.lock().unwrap().len(), cards, "{case}");
        assert_eq!(!host.terminals().list(&chat).is_empty(), runs, "{case}");
        host.state.part::<terminal::Terminals>().stop_all();
    }
}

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
    if !crate::chat::sandbox::here_for_test() {
        return;
    }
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
async fn automatic_asks_for_this_computer_outside_a_task() {
    let host = Arc::new(TestHost::new());
    with_reviewer(&host, "ALLOW");
    strict(&host);
    let folder = tempfile::tempdir().unwrap();
    let dir = folder.path().canonicalize().unwrap();
    *host.code_folders.lock().unwrap() = vec![dir.clone().into()];
    host.model(
        MODEL,
        MockCompletionModel::from_stream_turns(vec![
            calls(
                terminal::START,
                json!({"command":"true", "on_computer":true}),
            ),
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

/// In the sandbox a task's background command writes in its worktree, and its writes outside it
/// (another folder, the home folder) fail, even after a yes to the card that names them.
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
    *host.answer.lock().unwrap() = ApprovalDecision::Once;
    run(&host, &in_task(&chat, &tree, ApprovalMode::Auto))
        .await
        .unwrap();
    let reasons = host.reasons.lock().unwrap().clone();
    assert_eq!(reasons.len(), 1, "{reasons:?}");
    assert!(
        reasons[0].contains("outside the Code folder"),
        "{reasons:?}"
    );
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
    // Only what the card says: isolated commands (owner's decision, 22/12).
    assert!(
        grants.len() == 1 && grants[0].tool == "task_commands",
        "{grants:?}"
    );
    assert!(grants.iter().all(|g| g.conversation == chat), "{grants:?}");
    assert!(!crate::chat::grants::allowed(
        dir,
        "another-task",
        "task_commands"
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
    settings.ask_more_often = true;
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

/// A model that delegates one task whose worker calls `terminal_start` with `args`, reports, and
/// lets the parent answer.
fn delegating(host: &TestHost, args: serde_json::Value) -> MockCompletionModel {
    let model = MockCompletionModel::from_stream_turns(vec![
        calls(
            builtins::DELEGATE,
            json!({"tasks":[{"title":"Serve", "instructions":"Start the server"}]}),
        ),
        calls(terminal::START, args),
        says("I started the command in the task and finished the requested work there."),
        says("Done."),
    ]);
    host.model(MODEL, model.clone().erase());
    model
}

/// What the worker's `terminal_start` returned, as its next request carried it.
fn worker_result(model: &MockCompletionModel) -> String {
    serde_json::to_string(&model.requests()[2].chat_history).unwrap()
}

/// A worker's background command is the task's: listed with the task's chat, and stopped when
/// the worker reports, so the delegate call leaves no process running in the worktree.
#[tokio::test]
async fn a_workers_background_command_stops_when_it_reports() {
    let Some((host, chat, tree, _base)) = task_with("true") else {
        return;
    };
    without_sandbox(&host);
    let model = delegating(&host, json!({"command":"sleep 30"}));
    *host.answer.lock().unwrap() = ApprovalDecision::Once;
    run(&host, &in_task(&chat, &tree, ApprovalMode::Ask))
        .await
        .unwrap();
    assert!(
        worker_result(&model).contains("Started in the background"),
        "{}",
        worker_result(&model)
    );
    let terminals = host.terminals();
    let listed = terminals.list(&chat);
    assert_eq!(listed.len(), 1, "the task's chat lists it: {listed:?}");
    assert_eq!(listed[0].status, terminal::CommandStatus::Stopped);
    assert!(terminals.running_in(std::slice::from_ref(&chat)).is_empty());
}

/// A worker's yes to a sandboxed background command is kept with the task's chat, not with the
/// worker's temporary conversation, which is deleted when it reports.
#[tokio::test]
async fn a_workers_grant_is_kept_with_the_task_chat() {
    if !sandbox_here() {
        return;
    }
    let Some((host, chat, tree, _base)) = task_with("true") else {
        return;
    };
    delegating(&host, json!({"command":"echo w > w.txt"}));
    *host.answer.lock().unwrap() = ApprovalDecision::Always;
    run(&host, &in_task(&chat, &tree, ApprovalMode::Ask))
        .await
        .unwrap();
    assert_eq!(host.approvals.lock().unwrap().len(), 1);
    let grants = crate::chat::grants::list(host.dir.path());
    // Only what the card says: isolated commands (owner's decision, 22/12).
    assert!(
        grants.len() == 1 && grants[0].tool == "task_commands",
        "{grants:?}"
    );
    assert!(grants.iter().all(|g| g.conversation == chat), "{grants:?}");
}

/// A worker of a scheduled run starts an offline command in the sandbox without a card.
#[tokio::test]
async fn a_scheduled_runs_worker_starts_an_offline_command_in_the_sandbox() {
    if !sandbox_here() {
        return;
    }
    let Some((host, chat, tree, _base)) = task_with("true") else {
        return;
    };
    let model = delegating(&host, json!({"command":"echo w > w.txt"}));
    run(&host, &in_task(&chat, &tree, ApprovalMode::Autonomous))
        .await
        .unwrap();
    assert!(host.approvals.lock().unwrap().is_empty(), "no card");
    let result = worker_result(&model);
    assert!(result.contains("in the task's sandbox"), "{result}");
    assert!(appears(&tree.join("w.txt")).await);
}

/// A scheduled run's background command that asks for the network is not started, and the model
/// is told why, not that someone declined it.
#[tokio::test]
async fn a_scheduled_run_says_why_a_network_command_did_not_start() {
    if !sandbox_here() {
        return;
    }
    let Some((host, chat, tree, _base)) = task_with("true") else {
        return;
    };
    host.model(
        MODEL,
        MockCompletionModel::from_stream_turns(vec![
            calls(terminal::START, json!({"command":"true", "network":true})),
            says("Done."),
        ])
        .erase(),
    );
    run(&host, &in_task(&chat, &tree, ApprovalMode::Autonomous))
        .await
        .unwrap();
    assert!(host.approvals.lock().unwrap().is_empty(), "no card");
    let saved = store::load_conversation(host.dir.path(), &chat).unwrap();
    let text = serde_json::to_string(&saved.messages).unwrap();
    assert!(text.contains("it can use the network"), "{text}");
    assert!(!text.contains("declined"), "{text}");
    assert!(host.terminals().list(&chat).is_empty());
}

/// A worker of a turn in Plan mode starts nothing.
#[tokio::test]
async fn a_workers_command_in_plan_mode_starts_nothing() {
    let Some((host, chat, tree, _base)) = task_with("true") else {
        return;
    };
    let model = delegating(&host, json!({"command":"true"}));
    run(&host, &in_task(&chat, &tree, ApprovalMode::Plan))
        .await
        .unwrap();
    assert!(host.approvals.lock().unwrap().is_empty());
    let result = worker_result(&model);
    assert!(result.contains("Plan mode"), "{result}");
    assert!(host.terminals().list(&chat).is_empty());
}

fn strict(host: &TestHost) {
    let mut settings = crate::chat::code::load_settings(host.dir.path());
    settings.ask_more_often = true;
    crate::chat::code::save_settings(host.dir.path(), settings).unwrap();
}

/// Without isolation one yes covers the chat's background commands too, and taking it back stops
/// what it left running (`automatic-scope`).
#[tokio::test]
async fn a_background_command_without_isolation_runs_under_the_chats_yes() {
    let Some((host, chat, tree, _base)) = task_with("echo ok > local.txt; sleep 30") else {
        return;
    };
    without_sandbox(&host);
    *host.answer.lock().unwrap() = ApprovalDecision::Once;
    run(&host, &in_task(&chat, &tree, ApprovalMode::Auto))
        .await
        .unwrap();
    let reasons = host.reasons.lock().unwrap().clone();
    assert_eq!(reasons.len(), 1, "{reasons:?}");
    assert!(
        reasons[0].contains(cortex_kernel::approval::OUTSIDE_SANDBOX),
        "{reasons:?}"
    );
    assert!(appears(&tree.join("local.txt")).await);
    let terminals = host.terminals();
    let running = || !terminals.running_in(std::slice::from_ref(&chat)).is_empty();
    assert!(running());
    let grants = crate::chat::grants::list(host.dir.path());
    assert_eq!(grants.len(), 1, "{grants:?}");
    terminals
        .revoke_grant(host.dir.path(), &grants[0].id)
        .unwrap();
    for _ in 0..50 {
        if !running() {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    panic!("the command still runs");
}

#[tokio::test]
async fn code_auto_background_checks_the_effect_even_on_the_host() {
    let Some((host, chat, tree, _base)) = task_with("git push") else {
        return;
    };
    without_sandbox(&host);
    *host.answer.lock().unwrap() = ApprovalDecision::Deny;
    run(&host, &in_task(&chat, &tree, ApprovalMode::Auto))
        .await
        .unwrap();
    assert_eq!(host.approvals.lock().unwrap().len(), 1);
    assert!(host.reasons.lock().unwrap()[0].contains(cortex_kernel::approval::PUBLISHES_WORK));
}

#[tokio::test]
async fn automatic_reviews_background_commands_before_starting() {
    if !crate::chat::sandbox::here_for_test() {
        return;
    }
    let Some((host, chat, tree, _base)) = task_with("mkdir src") else {
        return;
    };
    let reviewer = with_reviewer(&host, "ASK: unexpected target");
    *host.answer.lock().unwrap() = ApprovalDecision::Deny;
    run(&host, &in_task(&chat, &tree, ApprovalMode::Auto))
        .await
        .unwrap();
    assert_eq!(host.approvals.lock().unwrap().len(), 1);
    assert!(format!("{:?}", reviewer.requests()[0]).contains("mkdir src"));
    assert!(!tree.join("src").exists());
}

/// Where nothing isolates it, a command left running that could send what the chat has read asks
/// about that too, as the Shell's do, although the chat may work without isolation.
#[tokio::test]
async fn after_outside_content_a_background_command_that_can_send_asks() {
    let sends = "curl -s https://example.invalid/";
    for (command, cards) in [(sends, 1), ("sleep 30", 0)] {
        let Some((host, chat, tree, _base)) = task_with(command) else {
            return;
        };
        without_sandbox(&host);
        crate::chat::grants::grant(
            host.dir.path(),
            &chat,
            crate::chat::grants::WITHOUT_ISOLATION,
            None,
        );
        let read = cortex_tools::exposure::Scope::of(None, Some(&chat));
        host.registry.record_exposure("bash", "run", read, None);
        *host.answer.lock().unwrap() = ApprovalDecision::Deny;
        run(&host, &in_task(&chat, &tree, ApprovalMode::Auto))
            .await
            .unwrap();
        assert_eq!(host.approvals.lock().unwrap().len(), cards, "{command}");
        let started = !host.terminals().list(&chat).is_empty();
        assert_eq!(started, cards == 0, "{command}");
        host.state.part::<terminal::Terminals>().stop_all();
    }
}

/// The check is asked again, once, when its answer comes back empty: thinking can take the whole
/// reply. The card says whether the check asked or gave no clear answer.
#[tokio::test]
async fn an_empty_answer_of_the_check_is_asked_for_once_more() {
    if !crate::chat::sandbox::here_for_test() {
        return;
    }
    let unclear = cortex_kernel::approval::NO_CLEAR_ANSWER;
    let asks = "the reviewer model you chose wants you to look at it";
    for (answers, times, reason) in [
        (["", "ALLOW", "", ""], 2, None),
        (["", "ASK: unexpected target", "", ""], 2, Some(asks)),
        (["", "", "ALLOW", "ALLOW"], 2, Some(unclear)),
        (["Fine.", "ALLOW", "ALLOW", "ALLOW"], 1, Some(unclear)),
    ] {
        let Some((host, chat, tree, _base)) = task_with("mkdir src") else {
            return;
        };
        let reviewer = with_reviewer_saying(&host, &answers);
        *host.answer.lock().unwrap() = ApprovalDecision::Deny;
        run(&host, &in_task(&chat, &tree, ApprovalMode::Auto))
            .await
            .unwrap();
        assert_eq!(reviewer.requests().len(), times, "{answers:?}");
        let cards = host.reasons.lock().unwrap().clone();
        let why = cards.iter().map(|card| card.split("; ").next().unwrap());
        assert_eq!(Vec::from_iter(why), Vec::from_iter(reason), "{answers:?}");
    }
}

/// A headless code run is offered what its prompt tells it to use: in a container the terminal,
/// whose commands stay running when the run ends; on this computer neither, and nothing stays.
#[tokio::test]
async fn a_headless_run_offers_the_tools_its_prompt_names() {
    use crate::chat::cli::headless_code::{request, stop_background, Place};
    let terminal_tools = [terminal::START, terminal::READ, terminal::STOP];
    for (place, unwatched) in [
        (Place::Container, Unwatched::Container),
        (Place::Worktree, Unwatched::Worktree),
    ] {
        let container = place == Place::Container;
        let host = Arc::new(TestHost::new());
        let folder = tempfile::tempdir().unwrap();
        let dir = folder.path().canonicalize().unwrap();
        *host.code_folders.lock().unwrap() = vec![dir.clone().into()];
        // A container run answers every card yes.
        *host.answer.lock().unwrap() = ApprovalDecision::Once;
        let mut turns = vec![calls(terminal::START, json!({"command":"sleep 30"}))];
        turns.extend((0..30).map(|_| says("The server is running; the task is done.")));
        let model = MockCompletionModel::from_stream_turns(turns);
        host.model(MODEL, model.clone().erase());
        let args = crate::chat::cli::headless::Args {
            prompt: "Leave the server running.".into(),
            ..Default::default()
        };
        let workdir = dir.to_string_lossy().into_owned();
        let asked = request(&args, place, MODEL.into(), "headless-test", workdir);
        run(&host, &asked).await.unwrap();

        let offered: Vec<String> = model.requests()[0]
            .tools
            .iter()
            .map(|t| t.name.to_string())
            .collect();
        // Every name the unwatched-run rules put between backticks.
        for named in prompt::unwatched_rules(unwatched)
            .split('`')
            .skip(1)
            .step_by(2)
        {
            assert!(offered.iter().any(|t| t == named), "{place:?}: {named}");
        }
        for tool in terminal_tools {
            assert_eq!(
                offered.iter().filter(|t| *t == tool).count(),
                usize::from(container),
                "{place:?}: {tool} in {offered:?}"
            );
        }

        let terminals = host.terminals();
        stop_background(&terminals, place, "headless-test")
            .await
            .unwrap();
        let left = terminals.running_in(&["headless-test".into()]);
        assert_eq!(left.len(), usize::from(container), "{place:?}: {left:?}");
        for command in left {
            terminals.stop(&command).unwrap();
        }
        // On this computer whatever is still running is taken down with the run.
        let workdir = dir.to_string_lossy().into_owned();
        terminals
            .start("headless-test", &workdir, "sleep 30", &[], false)
            .unwrap();
        stop_background(&terminals, Place::Worktree, "headless-test")
            .await
            .unwrap();
        assert!(terminals.running_in(&["headless-test".into()]).is_empty());
    }
}

/// In a trial the model waited for its build with `sleep 840`, however soon the build ended.
#[cfg(unix)]
#[tokio::test]
async fn reading_a_background_command_can_wait_for_its_end() {
    let Some((host, chat, worktree, _base)) = task_with("true") else {
        return;
    };
    let terminals = host.state.part::<terminal::Terminals>();
    let start = |line: &str| {
        let dir = worktree.to_str().unwrap();
        terminals.start(&chat, dir, line, &[], false).unwrap()
    };
    for (line, wait, says_ended) in [
        ("sleep 1; echo built", 60, true),
        ("sleep 30; echo built", 1, false),
    ] {
        let id = start(line);
        let read = json!({ "id": id, "wait": wait });
        let model = MockCompletionModel::from_stream_turns(vec![
            calls(terminal::READ, read),
            says("Done."),
        ]);
        host.model(MODEL, model.clone().erase());
        let began = std::time::Instant::now();
        let mut asked = request("Build it", ApprovalMode::Auto);
        asked.conversation_id.clone_from(&chat);
        run(&host, &asked).await.unwrap();
        assert!(began.elapsed() < std::time::Duration::from_secs(20));
        let sent = serde_json::to_string(model.requests()[1].chat_history.last().unwrap()).unwrap();
        assert_eq!(sent.contains("exited (exit 0)"), says_ended, "{sent}");
        assert_eq!(sent.contains("Status: running"), !says_ended, "{sent}");
    }
    terminals.stop_all();
}
