//! R1.4's check in the app, without a model: two code tasks on two repositories, each calling the
//! tools through the turn's own path with the scope its chat gets. Neither sees the other's
//! worktree, a task's command writes nowhere outside its worktree, and a command permission
//! granted in one task is neither the other task's nor a change to what every chat may use.

use std::path::{Path, PathBuf};
use std::process::Command;

use super::*;
use crate::chat::host::testing::TestHost;
use crate::chat::models::decisor::Decisor;
use crate::chat::turn::scope::scope_for;
use crate::tools::connectors::bash::BashConnector;
use crate::tools::connectors::filesystem::FilesystemConnector;
use crate::tools::registry::ApprovalDecision;
use crate::tools::session_scope::{RootOrigin, Runtime};

/// One code task as the turn sees it: its chat, its worktree and the scope its tools get.
struct Task {
    chat: String,
    tree: PathBuf,
    scope: SessionScope,
}

/// Two repositories, a task in each, and the tools a chat has, laid out as the app does: the
/// worktrees in the app's data, nothing open to every chat.
struct Setup {
    host: TestHost,
    /// The repositories and the app's data live here.
    _base: tempfile::TempDir,
    _cache: tempfile::TempDir,
    alpha: Task,
    beta: Task,
    /// The account's settings file, which only Settings → Permissions writes.
    settings: PathBuf,
}

fn git(dir: &Path, args: &[&str]) {
    let done = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@t")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@t")
        .output()
        .unwrap();
    assert!(done.status.success(), "git {args:?}: {done:?}");
}

/// A repository with one commit and a file only its own tasks should read.
fn repository(base: &Path, name: &str) -> PathBuf {
    let dir = base.join(name);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "-q"]);
    std::fs::write(dir.join("notes.txt"), format!("secret-of-{name}")).unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-qm", "first"]);
    dir
}

/// None where git is missing.
fn setup() -> Option<Setup> {
    if Command::new("git").arg("--version").output().is_err() {
        return None;
    }
    let host = TestHost::new();
    let config = host.dir.path().to_path_buf();
    let base = tempfile::tempdir().unwrap();
    let root = base.path().canonicalize().unwrap();
    let approved = [repository(&root, "alpha"), repository(&root, "beta")];
    let data = root.join("data");
    let worktrees = data.join("worktrees");
    std::fs::create_dir_all(&worktrees).unwrap();
    // What the user set in Settings: approved Code folders and nothing open to every chat.
    let settings = config.join("accounts").join("local").join("settings.json");
    std::fs::create_dir_all(settings.parent().unwrap()).unwrap();
    let folders: Vec<_> = approved.iter().map(|p| p.to_string_lossy()).collect();
    std::fs::write(
        &settings,
        json!({ "filesystem_allowed_roots": [], "code_folders": folders }).to_string(),
    )
    .unwrap();
    let chosen = crate::chat::code::PickedFolders::default();
    let task = |repo: &Path, title: &str| {
        let added =
            crate::chat::code::add_repo(&config, &approved, &chosen, repo.to_str().unwrap())
                .unwrap();
        let made = crate::chat::code::create_task(&config, &worktrees, &approved, &added.id, title)
            .unwrap();
        let chat = crate::chat::store::load_conversation(&config, &made.conversations[0]).unwrap();
        let scope = scope_for(&chat, None, None, &approved, Runtime::Sandbox, Vec::new());
        Task {
            chat: chat.id.clone(),
            tree: PathBuf::from(&made.worktree),
            scope,
        }
    };
    let (alpha, beta) = (
        task(&approved[0], "Fix alpha"),
        task(&approved[1], "Fix beta"),
    );
    let cache = tempfile::tempdir().unwrap();
    host.registry
        .register(FilesystemConnector::in_app_data(&data));
    host.registry
        .register(BashConnector::for_tests(&config, cache.path()));
    Some(Setup {
        host,
        _base: base,
        _cache: cache,
        alpha,
        beta,
        settings,
    })
}

fn tool(connector: &str, name: &str, read_only: bool) -> ChatTool {
    ChatTool {
        name: format!("{connector}__{name}"),
        description: String::new(),
        parameters: json!({}),
        connector_id: Some(connector.into()),
        tool_name: name.into(),
        read_only,
    }
}

/// A call from `task`'s chat, as its turn makes it.
async fn call(
    host: &TestHost,
    task: &Task,
    tool: &ChatTool,
    mode: ApprovalMode,
    input: Value,
) -> Outcome {
    execute_with(
        host,
        std::sync::Arc::new(Decisor::new()),
        tool,
        input,
        mode,
        false,
        &task.chat,
        &task.scope,
        None,
        false,
        &crate::chat::computer::Target::Host,
    )
    .await
}

fn asked(host: &TestHost) -> usize {
    host.approvals.lock().unwrap().len()
}

/// Each task's chat gets its own worktree, to read, write and run commands in, and nothing else.
#[test]
fn each_task_chat_gets_only_its_own_worktree() {
    let Some(s) = setup() else { return };
    for (task, other) in [(&s.alpha, &s.beta), (&s.beta, &s.alpha)] {
        assert_eq!(task.scope.roots.len(), 1, "{:?}", task.scope);
        let root = &task.scope.roots[0];
        assert_eq!(root.path, task.tree);
        assert_eq!(root.origin, RootOrigin::Worktree);
        assert!(root.write && root.shell);
        assert!(!task.scope.roots.iter().any(|r| r.path == other.tree));
    }
}

/// Task A asked to read, search or write in task B's worktree is refused, and nothing of B's
/// reaches it; its own worktree works. The same holds the other way round.
#[tokio::test]
async fn a_task_cannot_read_list_or_write_another_tasks_worktree() {
    let Some(s) = setup() else { return };
    let (read, search, write) = (
        tool("filesystem", "fs_read", true),
        tool("filesystem", "fs_search", true),
        tool("filesystem", "fs_write", false),
    );
    for (task, other, mine, theirs) in [
        (&s.alpha, &s.beta, "secret-of-alpha", "secret-of-beta"),
        (&s.beta, &s.alpha, "secret-of-beta", "secret-of-alpha"),
    ] {
        let own = call(
            &s.host,
            task,
            &read,
            ApprovalMode::Auto,
            json!({ "path": task.tree.join("notes.txt") }),
        )
        .await;
        assert!(!own.is_error && own.text.contains(mine), "{}", own.text);
        let peek = call(
            &s.host,
            task,
            &read,
            ApprovalMode::Auto,
            json!({ "path": other.tree.join("notes.txt") }),
        )
        .await;
        assert!(
            peek.is_error && !peek.text.contains(theirs),
            "{}",
            peek.text
        );
        // Through `..` from its own worktree.
        let relative = format!(
            "../../{}/{}/notes.txt",
            other
                .tree
                .parent()
                .unwrap()
                .file_name()
                .unwrap()
                .to_string_lossy(),
            other.tree.file_name().unwrap().to_string_lossy()
        );
        let climbed = call(
            &s.host,
            task,
            &read,
            ApprovalMode::Auto,
            json!({ "path": relative }),
        )
        .await;
        assert!(
            climbed.is_error && !climbed.text.contains(theirs),
            "{}",
            climbed.text
        );
        let listed = call(
            &s.host,
            task,
            &search,
            ApprovalMode::Auto,
            json!({ "query": "notes", "root": other.tree }),
        )
        .await;
        assert!(listed.is_error, "{}", listed.text);
        // A search over everything it may use finds its own file and not the other's.
        let everything = call(
            &s.host,
            task,
            &search,
            ApprovalMode::Auto,
            json!({ "query": "secret-of", "mode": "content" }),
        )
        .await;
        assert!(
            everything.text.contains(mine) && !everything.text.contains(theirs),
            "{}",
            everything.text
        );
        let planted = other.tree.join("planted.txt");
        let wrote = call(
            &s.host,
            task,
            &write,
            ApprovalMode::Auto,
            json!({ "path": planted, "content": "x" }),
        )
        .await;
        assert!(wrote.is_error, "{}", wrote.text);
        assert!(!planted.exists());
    }
}

/// A task's command starts in its worktree and cannot be pointed at the other task's; in its
/// sandbox, a write outside the worktree fails while one inside works. The sandbox part is skipped
/// where neither Podman nor bubblewrap can run.
#[tokio::test]
async fn a_task_command_cannot_write_outside_its_worktree() {
    let Some(s) = setup() else { return };
    let run = tool("bash", "run", false);
    let moved = call(
        &s.host,
        &s.alpha,
        &run,
        ApprovalMode::Auto,
        json!({ "command": "true", "workdir": s.beta.tree }),
    )
    .await;
    assert!(moved.is_error, "{}", moved.text);
    if !crate::tools::connectors::bash::task_sandboxed(&s.alpha.scope, s.host.dir.path()) {
        return;
    }
    let (theirs, beside) = (
        s.beta.tree.join("from-alpha.txt"),
        s.beta.tree.parent().unwrap().join("from-alpha.txt"),
    );
    let command = format!(
        "echo mine > inside.txt; \
         for f in '{}' '{}' /etc/from-alpha.txt ~/from-alpha.txt; do \
           (echo x > \"$f\") 2>/dev/null && echo \"wrote $f\" || echo \"refused $f\"; done",
        theirs.display(),
        beside.display()
    );
    // A path under `/etc` asks in every mode: the user says yes, and the sandbox still holds.
    *s.host.answer.lock().unwrap() = ApprovalDecision::Once;
    let done = call(
        &s.host,
        &s.alpha,
        &run,
        ApprovalMode::Auto,
        json!({ "command": command }),
    )
    .await;
    let out: Value = serde_json::from_str(&done.text).unwrap_or_else(|_| panic!("{}", done.text));
    let stdout = out["stdout"].as_str().unwrap_or_default();
    assert_ne!(out["isolation"], "none", "{out}");
    assert!(!stdout.contains("wrote"), "{out}");
    assert_eq!(stdout.matches("refused").count(), 4, "{out}");
    assert!(!theirs.exists() && !beside.exists());
    assert_eq!(
        std::fs::read_to_string(s.alpha.tree.join("inside.txt")).unwrap(),
        "mine\n"
    );
}

/// A command permission given in task A is task A's: task B's command still asks, and neither the
/// account's settings nor what task B's chat may use changes.
#[tokio::test]
async fn a_command_permission_granted_in_one_task_stays_in_that_task() {
    let Some(s) = setup() else { return };
    let dir = s.host.dir.path();
    let settings_before = std::fs::read(&s.settings).unwrap();
    let beta_before = s.beta.scope.clone();
    let run = tool("bash", "run", false);
    *s.host.answer.lock().unwrap() = ApprovalDecision::Always;
    call(
        &s.host,
        &s.alpha,
        &run,
        ApprovalMode::Ask,
        json!({ "command": "ls" }),
    )
    .await;
    assert_eq!(asked(&s.host), 1);
    let grants = crate::chat::grants::list(dir);
    assert!(!grants.is_empty());
    assert!(
        grants.iter().all(|g| g.conversation == s.alpha.chat),
        "{grants:?}"
    );
    assert!(crate::chat::grants::allowed(dir, &s.alpha.chat, &run.name));
    // Task A's next command goes on without a card.
    call(
        &s.host,
        &s.alpha,
        &run,
        ApprovalMode::Ask,
        json!({ "command": "ls" }),
    )
    .await;
    assert_eq!(asked(&s.host), 1, "the grant answers task A's card");
    // Task B has none of it.
    assert!(!crate::chat::grants::allowed(dir, &s.beta.chat, &run.name));
    assert!(!crate::chat::grants::allowed(
        dir,
        &s.beta.chat,
        task_commands::GRANT
    ));
    *s.host.answer.lock().unwrap() = ApprovalDecision::Deny;
    let refused = call(
        &s.host,
        &s.beta,
        &run,
        ApprovalMode::Ask,
        json!({ "command": "ls" }),
    )
    .await;
    assert_eq!(asked(&s.host), 2, "task B asks for itself");
    assert!(refused.is_error);
    // Nothing global moved: the settings file is as the user left it, task B's chat gets the
    // same scope, and a call outside any chat still reaches no worktree.
    assert_eq!(std::fs::read(&s.settings).unwrap(), settings_before);
    let chat = crate::chat::store::load_conversation(dir, &s.beta.chat).unwrap();
    let approved: Vec<PathBuf> = serde_json::from_slice::<Value>(&settings_before).unwrap()
        ["code_folders"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| PathBuf::from(p.as_str().unwrap()))
        .collect();
    assert_eq!(
        scope_for(&chat, None, None, &approved, Runtime::Sandbox, Vec::new()),
        beta_before
    );
    let nobody = Task {
        chat: "settings-page".into(),
        tree: PathBuf::new(),
        scope: SessionScope::global(),
    };
    let outside = call(
        &s.host,
        &nobody,
        &tool("filesystem", "fs_read", true),
        ApprovalMode::Auto,
        json!({ "path": s.alpha.tree.join("notes.txt") }),
    )
    .await;
    assert!(outside.is_error, "{}", outside.text);
}
