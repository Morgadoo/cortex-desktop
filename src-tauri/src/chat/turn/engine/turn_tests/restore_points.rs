//! The restore point of a code task's chat, in complete turns.

use super::*;
use crate::chat::code::CodeTask;

/// A chat of a new code task, with the replies of `turns`.
fn task_chat(
    turns: Vec<Vec<MockStreamEvent>>,
) -> Option<(Arc<TestHost>, tempfile::TempDir, CodeTask, TurnRequest)> {
    if std::process::Command::new("git")
        .arg("--version")
        .output()
        .is_err()
    {
        return None;
    }
    let host = Arc::new(TestHost::new());
    let base = tempfile::tempdir().unwrap();
    let repo = base.path().canonicalize().unwrap().join("app");
    std::fs::create_dir_all(&repo).unwrap();
    let git = |args: &[&str]| {
        let ok = cortex_machines::task_shell::host_git_at(&repo)
            .args(args)
            .env("GIT_AUTHOR_NAME", "t")
            .env("GIT_AUTHOR_EMAIL", "t@t")
            .env("GIT_COMMITTER_NAME", "t")
            .env("GIT_COMMITTER_EMAIL", "t@t")
            .status()
            .unwrap()
            .success();
        assert!(ok, "git {args:?}");
    };
    git(&["init", "-q", "-b", "main"]);
    std::fs::write(repo.join("a.txt"), "a\n").unwrap();
    git(&["add", "."]);
    git(&["commit", "-qm", "first"]);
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
        "Edit",
    )
    .unwrap();
    let chat = task.conversations[0].clone();
    let mut asked = request("Start something", ApprovalMode::Ask);
    asked.conversation_id = chat.clone();
    asked.workdir = Some(task.worktree.clone());
    host.model(MODEL, MockCompletionModel::from_stream_turns(turns).erase());
    Some((host, base, task, asked))
}

/// A code task's chat gets a restore point before the first step of a turn that may edit files,
/// once per turn; a turn that only answers gets none (R3.6).
#[tokio::test]
async fn a_turn_that_edits_a_task_s_files_makes_a_restore_point_first() {
    let Some((host, _base, task, asked)) = task_chat(vec![
        calls(terminal::START, json!({ "command": "true" })),
        says("Started."),
        says("Nothing to change."),
    ]) else {
        return;
    };
    let (config, chat) = (host.dir.path(), asked.conversation_id.clone());
    // Turn 1 starts a command (declined here, but it could have changed files).
    run(&host, &asked).await.unwrap();
    let points = crate::chat::code::list_points(config, &chat).unwrap();
    assert_eq!(points.len(), 1, "{points:?}");
    assert_eq!(points[0].kind, crate::chat::code::CheckpointKind::Turn);
    assert_eq!(points[0].turn, Some(1));
    assert_eq!(points[0].conversation.as_deref(), Some(chat.as_str()));
    // Turn 2 only answers, after a change by hand: still one point.
    std::fs::write(
        std::path::Path::new(&task.worktree).join("a.txt"),
        "changed\n",
    )
    .unwrap();
    let mut second = request("And now?", ApprovalMode::Ask);
    second.conversation_id = chat.clone();
    second.workdir = Some(task.worktree.clone());
    run(&host, &second).await.unwrap();
    assert_eq!(
        crate::chat::code::list_points(config, &chat).unwrap().len(),
        1
    );
}

/// Where a changed file needs a filter that only the repository names, no point is made: the
/// chat says so, with what to do, and the turn goes on.
#[tokio::test]
async fn a_turn_without_a_restore_point_says_so() {
    let Some((host, _base, task, asked)) = task_chat(vec![
        calls(terminal::START, json!({ "command": "true" })),
        says("Started."),
    ]) else {
        return;
    };
    let tree = std::path::Path::new(&task.worktree);
    let git = |args: &[&str]| {
        let mut git = cortex_machines::task_shell::host_git_at(tree);
        git.args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"]);
        assert!(git.args(args).status().unwrap().success(), "git {args:?}");
    };
    std::fs::write(tree.join(".gitattributes"), "a.txt filter=own\n").unwrap();
    git(&["add", "."]);
    git(&["commit", "-qm", "attributes"]);
    git(&["config", "filter.own.clean", "cat"]);
    std::fs::write(tree.join("a.txt"), "changed\n").unwrap();

    run(&host, &asked).await.unwrap();
    let chat = &asked.conversation_id;
    assert!(crate::chat::code::list_points(host.dir.path(), chat)
        .unwrap()
        .is_empty());
    let saved = store::load_conversation(host.dir.path(), chat).unwrap();
    let [(_, said)] = saved.notices.as_slice() else {
        panic!("{:?}", saved.notices);
    };
    assert!(
        said.starts_with("This turn has no restore point,"),
        "{said}"
    );
    assert!(said.contains("“own”") && said.contains("git config --global"));
    assert!(host.events().iter().any(|e| matches!(
        e, ChatEvent::Notice { text, .. } if text == said
    )));
    assert!(!tool_ends(&host).is_empty());
}
