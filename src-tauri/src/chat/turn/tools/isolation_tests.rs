//! R1.4's check in the app, without a model: two code tasks on two repositories, each calling the
//! tools through the turn's own path with the scope its chat gets. Neither sees the other's
//! worktree, a task's command writes nowhere outside its worktree, and a command permission
//! granted in one task is neither the other task's nor a change to what every chat may use.

use std::path::{Path, PathBuf};
use std::process::Command;

use super::test_calls::execute_with;
use super::*;
use crate::chat::host::testing::TestHost;
use crate::chat::models::decisor::Decisor;
use crate::chat::turn::scope::scope_for;
use crate::tools::allowed_folder::{AllowedFolder, Refused};
use crate::tools::connectors::bash::BashConnector;
use crate::tools::connectors::filesystem::FilesystemConnector;
use crate::tools::registry::ApprovalDecision;
use crate::tools::session_scope::{RootOrigin, Runtime};

/// One code task as the turn sees it: its chat, its worktree and the scope its tools get.
pub(super) struct Task {
    pub chat: String,
    pub tree: PathBuf,
    pub scope: SessionScope,
}

/// Two repositories, a task in each, and the tools a chat has, laid out as the app does: the
/// worktrees in the app's data, nothing open to every chat.
pub(super) struct Setup {
    pub host: TestHost,
    /// The repositories and the app's data live here.
    _base: tempfile::TempDir,
    _cache: tempfile::TempDir,
    pub alpha: Task,
    pub beta: Task,
    /// The account's settings file, which only Settings → Permissions writes.
    pub settings: PathBuf,
}

fn git(dir: &Path, args: &[&str]) {
    let done = cortex_machines::task_shell::host_git_at(dir)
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
pub(super) fn setup() -> Option<Setup> {
    if Command::new("git").arg("--version").output().is_err() {
        return None;
    }
    let host = TestHost::new();
    let config = host.dir.path().to_path_buf();
    let base = tempfile::tempdir().unwrap();
    let root = base.path().canonicalize().unwrap();
    let approved = ["alpha", "beta"].map(|name| AllowedFolder::from(repository(&root, name)));
    let data = root.join("data");
    let worktrees = data.join("worktrees");
    std::fs::create_dir_all(&worktrees).unwrap();
    // What the user set in Settings: approved Code folders and nothing open to every chat.
    let settings = config.join("accounts").join("local").join("settings.json");
    std::fs::create_dir_all(settings.parent().unwrap()).unwrap();
    let folders: Vec<_> = approved.iter().map(|f| f.path.to_string_lossy()).collect();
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
        task(&approved[0].path, "Fix alpha"),
        task(&approved[1].path, "Fix beta"),
    );
    let cache = tempfile::tempdir().unwrap();
    *host.code_folders.lock().unwrap() = approved.to_vec();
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

pub(super) fn tool(connector: &str, name: &str, read_only: bool) -> ChatTool {
    ChatTool {
        name: format!("{connector}__{name}"),
        description: String::new(),
        parameters: json!({}),
        connector_id: Some(connector.into()),
        tool_name: name.into(),
        read_only,
    }
}

/// A new chat that works in `tree` itself, approved for Code, where nothing isolates it.
/// `allowed`: the person let it work without isolation.
fn folder_chat(host: &TestHost, tree: &Path, allowed: bool) -> Task {
    let dir = host.dir.path();
    let mut folders = host.code_folders.lock().unwrap();
    if !folders.iter().any(|f| f.path == tree) {
        folders.push(tree.into());
    }
    let mut chat =
        crate::chat::store::Conversation::new(uuid::Uuid::new_v4().to_string(), None, None);
    chat.workdir = Some(tree.to_string_lossy().into_owned());
    crate::chat::store::save_conversation(dir, &chat).unwrap();
    if allowed {
        let key = crate::chat::grants::WITHOUT_ISOLATION;
        crate::chat::grants::grant(dir, &chat.id, key, None);
    }
    Task {
        scope: scope_for(&chat, None, None, &folders, Runtime::Sandbox, Vec::new()),
        chat: chat.id,
        tree: tree.to_path_buf(),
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
        &task.chat,
        &task.scope,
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
        assert_eq!(root.folder.path, task.tree);
        assert_eq!(root.origin, RootOrigin::Worktree);
        assert!(root.write && root.shell);
        assert!(!task.scope.roots.iter().any(|r| r.folder.path == other.tree));
    }
}

/// A folder that goes off, or is replaced, while its chat works stays the chat's folder: no command
/// runs, there or as an ordinary chat's would, nobody is asked about one, and the reason is said.
#[tokio::test]
async fn a_folder_that_goes_off_during_a_turn_runs_no_command_and_asks_nothing() {
    let Some(s) = setup() else { return };
    let repo = s.host.code_folders.lock().unwrap()[0].path.clone();
    let chat = folder_chat(&s.host, &repo, true);
    let open = s._base.path().canonicalize().unwrap().join("open");
    std::fs::create_dir(&open).unwrap();
    let account = json!({ "filesystem_allowed_roots": [&open], "bash_enabled": true });
    std::fs::write(&s.settings, account.to_string()).unwrap();
    let run = tool("bash", "run", false);
    for (task, why) in [
        (&chat, Refused::Waiting),
        (&chat, Refused::Replaced),
        (&s.alpha, Refused::Waiting),
        (&s.alpha, Refused::Replaced),
    ] {
        s.host.code_folders.lock().unwrap()[0] = AllowedFolder::refused(&repo, why);
        for (mode, command) in [
            (ApprovalMode::Auto, json!({ "command": "touch made" })),
            (ApprovalMode::Ask, json!({ "command": "touch made" })),
            (
                ApprovalMode::Auto,
                json!({ "command": "touch made", "on_computer": true }),
            ),
        ] {
            let done = call(&s.host, task, &run, mode, command).await;
            assert!(done.is_error, "{mode:?} {}", done.text);
            assert!(done.text.contains(&why.to_string()), "{}", done.text);
        }
        for dir in [&open, &repo, &task.tree] {
            assert!(!dir.join("made").exists());
        }
    }
    assert_eq!(asked(&s.host), 0);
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
/// account's settings nor what task B's chat may use changes. (The command writes: one that only
/// reads, such as `ls`, never asks since change `dogfood-fixes-1`.)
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
        json!({ "command": "touch made.txt" }),
    )
    .await;
    assert_eq!(asked(&s.host), 1);
    let grants = crate::chat::grants::list(dir);
    assert!(!grants.is_empty());
    assert!(
        grants.iter().all(|g| g.conversation == s.alpha.chat),
        "{grants:?}"
    );
    // The permission is for what ran: isolated commands, or those on this computer.
    let isolated = crate::tools::connectors::bash::task_sandboxed(&s.alpha.scope, dir);
    let kept = |chat: &str, key: &str| crate::chat::grants::allowed(dir, chat, key);
    let without_isolation = crate::chat::grants::WITHOUT_ISOLATION;
    assert_eq!(kept(&s.alpha.chat, task_commands::GRANT), isolated);
    assert_eq!(kept(&s.alpha.chat, without_isolation), !isolated);
    assert!(!kept(&s.alpha.chat, &run.name));
    // Task A's next command goes on without a card.
    call(
        &s.host,
        &s.alpha,
        &run,
        ApprovalMode::Ask,
        json!({ "command": "touch made.txt" }),
    )
    .await;
    assert_eq!(asked(&s.host), 1, "the grant answers task A's card");
    // Task B has none of it.
    assert!(!kept(&s.beta.chat, &run.name) && !kept(&s.beta.chat, task_commands::GRANT));
    *s.host.answer.lock().unwrap() = ApprovalDecision::Deny;
    let refused = call(
        &s.host,
        &s.beta,
        &run,
        ApprovalMode::Ask,
        json!({ "command": "touch made.txt" }),
    )
    .await;
    assert_eq!(asked(&s.host), 2, "task B asks for itself");
    assert!(refused.is_error);
    // Nothing global moved: the settings file is as the user left it, task B's chat gets the
    // same scope, and a call outside any chat still reaches no worktree.
    assert_eq!(std::fs::read(&s.settings).unwrap(), settings_before);
    let chat = crate::chat::store::load_conversation(dir, &s.beta.chat).unwrap();
    let approved: Vec<crate::tools::allowed_folder::AllowedFolder> =
        serde_json::from_slice::<Value>(&settings_before).unwrap()["code_folders"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| Path::new(p.as_str().unwrap()).into())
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

/// R3.18: a task's background command runs in the task's sandbox (change `sandboxed-background`,
/// D1), so task A's dev server cannot write in task B's worktree, beside it or in the home folder,
/// and writes in its own. Skipped where bubblewrap cannot run.
#[tokio::test]
async fn a_task_background_command_cannot_write_outside_its_worktree() {
    let Some(s) = setup() else { return };
    let (theirs, beside) = (
        s.beta.tree.join("from-alpha-bg.txt"),
        s.beta.tree.parent().unwrap().join("from-alpha-bg.txt"),
    );
    let command = format!(
        "for f in '{}' '{}' ~/from-alpha-bg.txt; do (echo x > \"$f\") 2>/dev/null; done; \
         echo mine > inside-bg.txt",
        theirs.display(),
        beside.display()
    );
    let cache = tempfile::tempdir().unwrap();
    let Some(isolated) = crate::tools::connectors::bash::in_task_sandbox(
        &s.alpha.scope,
        s.host.dir.path(),
        cache.path(),
        &command,
        &[],
        None,
    )
    .unwrap() else {
        return;
    };
    let terminals = std::sync::Arc::new(crate::chat::terminal::Terminals::default());
    let id = terminals
        .start_isolated(&s.alpha.chat, &command, isolated)
        .unwrap();
    let inside = s.alpha.tree.join("inside-bg.txt");
    for _ in 0..50 {
        let done = terminals
            .get(&id)
            .is_some_and(|v| v.status != crate::chat::terminal::CommandStatus::Running);
        if done && inside.exists() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    assert_eq!(std::fs::read_to_string(&inside).unwrap(), "mine\n");
    assert!(!theirs.exists() && !beside.exists());
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap();
    assert!(!home.join("from-alpha-bg.txt").exists());
    // Not a code task: no sandbox, the caller runs it as before.
    let plain = crate::tools::connectors::bash::in_task_sandbox(
        &SessionScope::global(),
        s.host.dir.path(),
        cache.path(),
        "true",
        &[],
        None,
    )
    .unwrap();
    assert!(plain.is_none());
}

fn offers_run(host: &TestHost, scope: &SessionScope) -> bool {
    available(&host.registry, None, scope)
        .iter()
        .any(|t| t.connector_id.as_deref() == Some("bash") && t.tool_name == "run")
}

/// R3.18: with the Shell switched off (a new profile's default), a code task still has its
/// sandboxed `run` and runs the project's commands in the sandbox (D4); a chat that is not a task
/// does not get the Shell. Skipped where no sandbox runs.
#[tokio::test]
async fn a_task_has_its_sandboxed_run_with_the_shell_off() {
    let Some(s) = setup() else { return };
    s.host.registry.set_connector_enabled("bash", false);
    let folder = SessionScope {
        roots: vec![crate::tools::session_scope::ScopedRoot {
            folder: s.alpha.tree.clone().into(),
            write: true,
            shell: true,
            origin: RootOrigin::ChatFolder,
        }],
        global_roots: false,
        ..SessionScope::global()
    };
    assert!(
        !offers_run(&s.host, &folder),
        "a Code chat follows the switch"
    );
    assert!(!offers_run(&s.host, &SessionScope::global()));
    if !crate::tools::connectors::bash::task_sandboxed(&s.alpha.scope, s.host.dir.path()) {
        return;
    }
    assert!(
        offers_run(&s.host, &s.alpha.scope),
        "the task keeps its run"
    );
    *s.host.answer.lock().unwrap() = ApprovalDecision::Once;
    let done = call(
        &s.host,
        &s.alpha,
        &tool("bash", "run", false),
        ApprovalMode::Ask,
        json!({ "command": "echo ok > tested.txt" }),
    )
    .await;
    let out: Value = serde_json::from_str(&done.text).unwrap_or_else(|_| panic!("{}", done.text));
    assert_ne!(out["isolation"], "none", "{out}");
    assert!(s.alpha.tree.join("tested.txt").exists());
}

/// Where no sandbox runs (macOS, Windows, Linux without bubblewrap or Podman), the Shell switch
/// decides for a code task too: off, the task gets no `run`, as before R3.18.
#[test]
fn without_a_sandbox_a_task_follows_the_shell_switch() {
    let Some(s) = setup() else { return };
    s.host.registry.set_connector_enabled("bash", false);
    crate::chat::sandbox::unsandboxed_for_test()
        .lock()
        .unwrap()
        .push(s.host.dir.path().to_path_buf());
    assert!(!offers_run(&s.host, &s.alpha.scope));
    s.host.registry.set_connector_enabled("bash", true);
    assert!(offers_run(&s.host, &s.alpha.scope));
}

/// Automatic in a code task (change `dogfood-fixes-1`): edits and commands that stay in the
/// task's sandbox run without a card; a command that would run on this computer, one that
/// publishes the work, and, where no sandbox can run, an edit, each ask.
#[tokio::test]
async fn automatic_works_inside_the_sandbox_and_asks_at_its_edge() {
    let Some(s) = setup() else { return };
    // The previous sandbox boundary remains available in Advanced.
    crate::chat::code::save_settings(
        s.host.dir.path(),
        crate::chat::code::TaskSettings {
            ask_more_often: true,
            ..Default::default()
        },
    )
    .unwrap();
    *s.host.answer.lock().unwrap() = ApprovalDecision::Deny;
    let task = &s.alpha;
    let (write, run) = (
        tool("filesystem", "fs_write", false),
        tool("bash", "run", false),
    );
    let made = call(
        &s.host,
        task,
        &write,
        ApprovalMode::Auto,
        json!({ "path": task.tree.join("new.txt"), "content": "x" }),
    )
    .await;
    let sandboxed = crate::tools::connectors::bash::task_sandboxed(&task.scope, s.host.dir.path());
    // Where no sandbox can run (as on CI runners without user namespaces), the edit asks.
    let base = usize::from(!sandboxed);
    assert_eq!(made.is_error, !sandboxed, "{}", made.text);
    assert_eq!(
        asked(&s.host),
        base,
        "an edit in the worktree runs on its own in the sandbox"
    );
    if sandboxed {
        let ran = call(
            &s.host,
            task,
            &run,
            ApprovalMode::Auto,
            json!({ "command": "touch ran.txt" }),
        )
        .await;
        assert!(!ran.is_error, "{}", ran.text);
        assert_eq!(
            asked(&s.host),
            0,
            "a command in the sandbox runs on its own"
        );
        // The chat has read a command's output now; an edit in the worktree still runs on its
        // own (in the dogfood every edit after a command asked).
        let after = call(
            &s.host,
            task,
            &write,
            ApprovalMode::Auto,
            json!({ "path": task.tree.join("after.txt"), "content": "y" }),
        )
        .await;
        assert!(!after.is_error, "{}", after.text);
        assert_eq!(
            asked(&s.host),
            0,
            "an edit after reading a command's output"
        );
    }
    let pushed = call(
        &s.host,
        task,
        &run,
        ApprovalMode::Auto,
        json!({ "command": "git push origin HEAD" }),
    )
    .await;
    assert!(pushed.is_error);
    assert_eq!(asked(&s.host), base + 1, "a push asks");
    // With the network on, the task's commands can send things out: they ask.
    let settings = crate::chat::code::TaskSettings {
        ask_more_often: true,
        shell_network: crate::chat::code::ShellNetwork::Always,
        ..Default::default()
    };
    crate::chat::code::save_settings(s.host.dir.path(), settings).unwrap();
    call(
        &s.host,
        task,
        &run,
        ApprovalMode::Auto,
        json!({ "command": "touch host.txt" }),
    )
    .await;
    assert_eq!(
        asked(&s.host),
        base + 2,
        "a command outside the sandbox asks"
    );
    assert!(!task.tree.join("host.txt").exists());
    let reasons = s.host.reasons.lock().unwrap().clone();
    assert!(
        reasons
            .iter()
            .any(|r| r.contains(cortex_kernel::approval::PUBLISHES_WORK)),
        "{reasons:?}"
    );
    assert!(
        reasons
            .iter()
            .any(|r| r.contains("you chose to be asked more often")),
        "{reasons:?}"
    );
}

/// Where no sandbox can run (macOS, Windows, Linux without bubblewrap), Automatic asks before a
/// code task's edits and commands, and says why; reading still runs on its own.
#[tokio::test]
async fn automatic_without_a_sandbox_asks_once_for_edits_and_commands() {
    let Some(s) = setup() else { return };
    crate::chat::sandbox::unsandboxed_for_test()
        .lock()
        .unwrap()
        .push(s.host.dir.path().to_path_buf());
    let (write, read, run) = (
        tool("filesystem", "fs_write", false),
        tool("filesystem", "fs_read", true),
        tool("bash", "run", false),
    );
    let auto = |tool, input| call(&s.host, &s.alpha, tool, ApprovalMode::Auto, input);
    let edit = json!({ "path": s.alpha.tree.join("a.txt"), "content": "x" });
    let touch = json!({ "command": "touch ran.txt" });
    *s.host.answer.lock().unwrap() = ApprovalDecision::Deny;
    let notes = json!({ "path": s.alpha.tree.join("notes.txt") });
    assert!(!auto(&read, notes).await.is_error);
    assert!(!auto(&run, json!({ "command": "ls" })).await.is_error);
    assert_eq!(asked(&s.host), 0, "reading");
    assert!(auto(&write, edit.clone()).await.is_error);
    assert!(auto(&run, touch.clone()).await.is_error);
    assert_eq!(asked(&s.host), 2, "a no is for that call");
    let reasons = s.host.reasons.lock().unwrap().clone();
    assert!(reasons[0].contains("nothing isolates it"), "{reasons:?}");
    assert!(
        reasons[1].contains(cortex_kernel::approval::OUTSIDE_SANDBOX),
        "{reasons:?}"
    );
    // One yes covers the task's next edits and commands, and no push.
    *s.host.answer.lock().unwrap() = ApprovalDecision::Once;
    assert!(!auto(&write, edit.clone()).await.is_error);
    assert!(!auto(&write, edit).await.is_error);
    // Without a sandbox to pin it to, the command runs here, as the card said.
    let ran = auto(&run, touch).await;
    assert!(!ran.is_error, "{}", ran.text);
    assert_eq!(asked(&s.host), 3, "one card for all of them");
    *s.host.answer.lock().unwrap() = ApprovalDecision::Deny;
    let pushed = auto(&run, json!({ "command": "git push" })).await;
    assert!(pushed.is_error);
    assert_eq!(asked(&s.host), 4, "a push still asks");
}

#[tokio::test]
async fn code_auto_development_session_has_zero_cards_or_one_on_the_host() {
    let Some(s) = setup() else { return };
    *s.host.answer.lock().unwrap() = ApprovalDecision::Once;
    let sandboxed =
        crate::tools::connectors::bash::task_sandboxed(&s.alpha.scope, s.host.dir.path());
    let write = tool("filesystem", "fs_write", false);
    let run = tool("bash", "run", false);
    let folder = folder_chat(&s.host, &s.beta.tree, false);
    for (task, cards) in [
        (&s.alpha, usize::from(!sandboxed)),
        (&folder, usize::from(!sandboxed)),
    ] {
        s.host.approvals.lock().unwrap().clear();
        let edited = call(
            &s.host,
            task,
            &write,
            ApprovalMode::Auto,
            json!({"path":"notes.txt", "content":"git push and sudo are documented here"}),
        )
        .await;
        assert!(!edited.is_error, "{}", edited.text);
        assert_eq!(
            std::fs::read_to_string(task.tree.join("notes.txt")).unwrap(),
            "git push and sudo are documented here"
        );
        for command in [
            "cargo test",
            "npm test",
            "git commit -m 'fix tests'",
            "cat <<'EOF' > sample\nhello\nEOF",
        ] {
            // No build or commit in the fixture; exercise the complete approval and dispatch path.
            let result = call(
                &s.host,
                task,
                &run,
                ApprovalMode::Auto,
                json!({"command":format!("true || {command}")}),
            )
            .await;
            assert!(!result.is_error, "{}", result.text);
        }
        assert_eq!(asked(&s.host), cards);
    }
}

#[tokio::test]
async fn code_auto_grants_never_cover_boundaries() {
    let Some(s) = setup() else { return };
    *s.host.answer.lock().unwrap() = ApprovalDecision::Deny;
    let task = &s.alpha;
    let run = tool("bash", "run", false);
    crate::chat::grants::grant(s.host.dir.path(), &task.chat, &run.name, None);
    for (tool, input) in [
        (run.clone(), json!({"command":"git push"})),
        (run.clone(), json!({"command":"cat .env"})),
        (run.clone(), json!({"command":"sudo true"})),
        (tool("filesystem", "fs_read", true), json!({"path":".env"})),
        (
            tool("filesystem", "fs_write", false),
            json!({"path":s.beta.tree.join("new")}),
        ),
        (tool("email", "send_email", false), json!({})),
        (tool("shop", "pay", false), json!({})),
        (tool("browser", "fetch", false), json!({"method":"POST"})),
    ] {
        let before = asked(&s.host);
        assert!(
            call(&s.host, task, &tool, ApprovalMode::Auto, input)
                .await
                .is_error
        );
        assert_eq!(asked(&s.host), before + 1, "{}", tool.name);
    }
}

#[tokio::test]
async fn code_auto_borderline_is_visible_without_a_card() {
    let Some(s) = setup() else { return };
    let notes = Default::default();
    let result = code_auto::review(
        &notes,
        &s.host,
        std::sync::Arc::new(Decisor::new()),
        &s.alpha.chat,
        &tool("bash", "run", false),
        &json!({"command":"eval local"}),
    )
    .await;
    assert_eq!(result, None);
    assert!(notes.lock().unwrap()[0].starts_with("Allowed automatically: "));
    assert_eq!(asked(&s.host), 0);
}

#[tokio::test]
async fn code_auto_command_mode_and_workdir_matrix() {
    use ApprovalMode::*;
    let Some(s) = setup() else { return };
    *s.host.answer.lock().unwrap() = ApprovalDecision::Deny;
    let run = tool("bash", "run", false);
    for (command, local_asks) in [
        ("npm ci", false),
        ("npm test", false),
        ("cargo build", false),
        ("cargo test", false),
        ("git commit -m test", false),
        ("git push", true),
        ("rm -rf build", true),
        ("rm -rf ../build", true),
        ("sudo true", true),
        ("cat <<'EOF' > local\nhello\nEOF", false),
    ] {
        for (dir, inside) in [(&s.alpha.tree, true), (&s.beta.tree, false)] {
            for mode in [Auto, Ask, AcceptEdits, Plan, Unattended, Autonomous] {
                // Each cell starts a fresh conversation. Earlier shell output would otherwise
                // trigger the registry's independent untrusted-content check in later cells.
                // Where Automatic decides, the person allowed it to work without isolation, so
                // only what leaves the folder can ask.
                let allowed = matches!(mode, Auto | Autonomous);
                let task = folder_chat(&s.host, &s.alpha.tree, allowed);
                let before = asked(&s.host);
                let result = call(
                    &s.host,
                    &task,
                    &run,
                    mode,
                    json!({"command":format!("true || {command}"), "workdir":dir, "on_computer":true}),
                )
                .await;
                let asks =
                    matches!(mode, Ask | AcceptEdits) || mode == Auto && (!inside || local_asks);
                // A routine pushes nothing by itself (`automatic-scope`), and refuses what would
                // ask every time.
                let refused = matches!(mode, Plan | Unattended)
                    || mode == Autonomous && (!inside || local_asks);
                assert_eq!(
                    asked(&s.host) - before,
                    usize::from(asks),
                    "{mode:?} {command} inside={inside}"
                );
                assert_eq!(
                    result.is_error,
                    asks || refused,
                    "{mode:?} {command} inside={inside}: {}",
                    result.text
                );
            }
        }
    }
}

#[cfg(unix)]
#[test]
fn code_auto_resolves_symlinks_and_missing_outputs() {
    use cortex_kernel::approval::code_auto::Decision;
    let Some(s) = setup() else { return };
    std::os::unix::fs::symlink(&s.beta.tree, s.alpha.tree.join("link")).unwrap();
    let check = |command: &str| {
        code_auto::decision(
            &s.alpha.scope,
            s.host.dir.path(),
            &s.alpha.chat,
            &tool("bash", "run", false),
            &json!({"command":command}),
            false,
        )
    };
    assert!(matches!(
        check("touch link/new/file"),
        Some(Decision::Ask(_))
    ));
    assert_eq!(check("touch new/file"), Some(Decision::Run));
    assert_eq!(check("touch sub/../new"), Some(Decision::Run));
}

#[cfg(unix)]
#[tokio::test]
async fn code_auto_only_exempts_this_chats_scratch_files() {
    let Some(s) = setup() else { return };
    *s.host.answer.lock().unwrap() = ApprovalDecision::Deny;
    let dir = s.host.dir.path();
    let task = folder_chat(&s.host, &s.alpha.tree, true);
    let scratch = crate::chat::sandbox::workspace(dir, &task.chat).unwrap();
    std::fs::create_dir_all(&scratch).unwrap();
    let run = tool("bash", "run", false);
    for (path, asks) in [
        (scratch.join("temp"), false),
        (scratch.join("../other"), true),
        (dir.join("settings.json"), true),
    ] {
        let before = asked(&s.host);
        let command = format!("echo ok > '{}'", path.display());
        let result = call(
            &s.host,
            &task,
            &run,
            ApprovalMode::Auto,
            json!({"command":command, "on_computer":true}),
        )
        .await;
        assert_eq!(
            asked(&s.host) - before,
            usize::from(asks),
            "{}",
            result.text
        );
        assert_eq!(result.is_error, asks, "{}", result.text);
    }
    assert!(scratch.join("temp").exists());
}
