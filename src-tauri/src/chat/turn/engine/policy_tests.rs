//! Whether a tool call runs, asks or is refused, by what starts the turn (change
//! `automatic-scope`). Each row is one call; each column is a surface, driven through a whole turn
//! with stand-in connectors that count what reaches them. The table says what the app answers
//! today, with the person declining every card, so the move to one decision (group 5) shows every
//! answer it changes. Actions in an agent's machine are in `tools/machine_tests.rs`.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use rig_core::test_utils::MockCompletionModel;
use serde_json::json;

use super::turn_tests::{calls, request, run, says, with_reviewer};
use super::*;
use crate::chat::host::testing::TestHost;
use crate::chat::scheduled_runs::{ScheduledRun, ScheduledRuns};
use crate::chat::webpage;
use crate::tools::auth::{AuthMechanism, Readiness};
use crate::tools::connector_state::ToolPolicy;
use crate::tools::error::ToolError;
use crate::tools::registry::{Connector, ConnectorDescriptor, ToolDefinition};

const MODEL: &str = "mock/main";

/// What starts the turn. `-p --code` is [`Surface::Task`] with a host that declines, as the one
/// here does; `-p`, an evaluation and a messenger without "Allow changes" are [`Surface::Quiet`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Surface {
    /// A chat in Automatic.
    Chat,
    /// A code task in Automatic, in its worktree.
    Task,
    /// A Code chat in Automatic, in an approved folder that is not a worktree.
    Folder,
    /// A `delegate` worker of [`Surface::Chat`].
    Worker,
    /// A routine with "Allow changes".
    Changes,
    /// A routine without it.
    Quiet,
    /// The same, set to pause for approval.
    Pausing,
}

const SURFACES: [Surface; 7] = [
    Surface::Chat,
    Surface::Task,
    Surface::Folder,
    Surface::Worker,
    Surface::Changes,
    Surface::Quiet,
    Surface::Pausing,
];

/// What a case needs of the computer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Need {
    Nothing,
    /// A code task whose commands have the network, so they leave its sandbox.
    Online,
    /// No sandbox for native code and background commands.
    NoSandbox,
    /// A sandbox for native code; the row is left out where none runs.
    Sandbox,
    /// An installed browser; the row is left out where there is none.
    Browser,
}

struct Case {
    what: &'static str,
    tool: &'static str,
    input: Value,
    needs: Need,
    /// One letter per surface: `R` runs, `M` runs once the model check agreed, `A` asks, `U` the
    /// registry's untrusted-content gate asks, `N` refused, `-` not offered.
    today: &'static str,
    /// What the one decision answers over the facts of the same call: `R` runs, `K` asks and a yes
    /// can be kept for the chat, `A` asks every time, `N` refused, `-` not offered.
    then: &'static str,
}

fn case(
    what: &'static str,
    tool: &'static str,
    input: Value,
    needs: Need,
    (today, then): (&'static str, &'static str),
) -> Case {
    Case {
        what,
        tool,
        input,
        needs,
        today,
        then,
    }
}

fn shell(command: &str) -> Value {
    json!({ "command": command })
}

/// Chat, Task, Folder, Worker, routine with changes, routine without, pausing routine.
fn cases() -> Vec<Case> {
    use Need::*;
    let code = || json!({ "language": "python", "code": "print(4)" });
    vec![
        case(
            "command",
            "bash__run",
            shell("npm test"),
            Nothing,
            ("ARA-RNA", "KRK-RNK"),
        ),
        case(
            "command online",
            "bash__run",
            shell("npm test"),
            Online,
            ("ARA-RNA", "KRK-RNK"),
        ),
        case(
            "unclear command",
            "bash__run",
            shell("curl https://example.invalid"),
            Nothing,
            ("ARA-RNA", "KRK-RNK"),
        ),
        case(
            "push",
            "bash__run",
            shell("git push origin HEAD"),
            Nothing,
            ("AAA-NNN", "AAA-NNN"),
        ),
        case(
            "delete a folder",
            "bash__run",
            shell("rm -rf build"),
            Nothing,
            ("ARA-NNN", "ARA-NNN"),
        ),
        case(
            "edit",
            "filesystem__fs_write",
            json!({ "path": "notes.txt", "content": "x" }),
            Nothing,
            ("ARA-RNA", "KRK-RNK"),
        ),
        case(
            "code, isolated",
            sandbox::RUN_CODE,
            code(),
            Sandbox,
            ("MRA-RNA", "RRK-RNK"),
        ),
        case(
            "code, not isolated",
            sandbox::RUN_CODE,
            code(),
            NoSandbox,
            ("AAA-NNA", "AKK-NNA"),
        ),
        case(
            "background command, not isolated",
            terminal::START,
            shell("true"),
            NoSandbox,
            ("-AA----", "-KK----"),
        ),
        case(
            "send",
            "email__send_email",
            json!({}),
            Nothing,
            ("AAA-RNN", "AAA-RNN"),
        ),
        case(
            "change a service",
            "mcp-tracker__create_issue",
            json!({}),
            Nothing,
            ("AAA-NNA", "KKK-NNK"),
        ),
        case(
            "hand-added server's reading tool",
            "mcp-notes__list_notes",
            json!({}),
            Nothing,
            ("AAA-NNA", "KKK-NNK"),
        ),
        case(
            "web request that is not GET",
            "browser__fetch",
            json!({ "url": "https://example.invalid", "method": "POST" }),
            Nothing,
            ("AAAARNA", "KKKKRNK"),
        ),
        case(
            "website",
            webpage::BROWSER_ACT,
            json!({ "url": "https://example.invalid" }),
            Browser,
            ("AAA-RNA", "KKK-RNK"),
        ),
        case(
            "delete a task",
            builtins::DELETE_TODO,
            json!({ "id": "x" }),
            Nothing,
            ("RRR-RNA", "AAA-NNN"),
        ),
        case(
            "note of its own",
            builtins::UPDATE_PLAN,
            json!({ "steps": ["One"] }),
            Nothing,
            ("RRR-RRR", "RRR-RRR"),
        ),
        #[cfg(feature = "media-extra")]
        case(
            "animation, isolated",
            crate::chat::animation::MAKE_ANIMATION,
            crate::chat::animation::testing::call("html"),
            Sandbox,
            ("MRR-RNA", "RRR-RNK"),
        ),
        #[cfg(feature = "media-extra")]
        case(
            "animation, not isolated",
            crate::chat::animation::MAKE_ANIMATION,
            crate::chat::animation::testing::call("html"),
            NoSandbox,
            ("AAA-NNA", "AKK-NNA"),
        ),
    ]
}

/// A connector that does nothing but keep what reached it.
struct Counting {
    id: &'static str,
    tools: &'static [&'static str],
    read_only: bool,
    vetted: bool,
    reached: Arc<Mutex<Vec<Value>>>,
}

#[async_trait]
impl Connector for Counting {
    fn id(&self) -> &str {
        self.id
    }

    fn descriptor(&self) -> ConnectorDescriptor {
        ConnectorDescriptor {
            id: self.id.into(),
            display_name: self.id.into(),
            description: None,
            version: "1.0.0".into(),
            icon: None,
            auth: AuthMechanism::None,
        }
    }

    fn tools(&self) -> Vec<ToolDefinition> {
        self.tools
            .iter()
            .map(|name| ToolDefinition {
                name: (*name).into(),
                description: (*name).into(),
                read_only: Some(self.read_only),
                policy: ToolPolicy::Ask,
                ..Default::default()
            })
            .collect()
    }

    fn readiness(&self) -> Readiness {
        Readiness::Ready
    }

    fn vetted(&self) -> bool {
        self.vetted
    }

    async fn invoke(&self, _tool: &str, input: Value) -> Result<Value, ToolError> {
        self.reached.lock().unwrap().push(input);
        Ok(Value::Null)
    }
}

/// The destinations of a turn: what reached any of them.
/// A hand-added server is there only for its own row, since offering one is itself content from
/// outside.
fn destinations(host: &TestHost, tool: &str) -> Arc<Mutex<Vec<Value>>> {
    let reached = Arc::new(Mutex::new(Vec::new()));
    let ready = |id, tools, read_only, vetted| {
        host.registry.register(Counting {
            id,
            tools,
            read_only,
            vetted,
            reached: reached.clone(),
        });
        host.registry.set_connector_enabled(id, true);
    };
    ready("bash", &["run"], false, true);
    ready("filesystem", &["fs_write"], false, true);
    ready("email", &["send_email"], false, true);
    ready("browser", &["fetch"], false, true);
    ready("mcp-tracker", &["create_issue"], false, true);
    if tool.starts_with("mcp-notes") {
        ready("mcp-notes", &["list_notes"], true, false);
    }
    reached
}

/// A repository approved for Code, with one commit. `None` where git is missing.
pub(super) fn repository(host: &TestHost, base: &Path) -> Option<PathBuf> {
    let repo = base.canonicalize().unwrap().join("app");
    std::fs::create_dir_all(&repo).unwrap();
    std::fs::write(repo.join("a.txt"), "a\n").unwrap();
    for args in [
        &["init", "-q"][..],
        &["add", "."],
        &["commit", "-qm", "first"],
    ] {
        let done = cortex_machines::task_shell::host_git_at(&repo)
            .args(args)
            .env("GIT_AUTHOR_NAME", "t")
            .env("GIT_AUTHOR_EMAIL", "t@t")
            .env("GIT_COMMITTER_NAME", "t")
            .env("GIT_COMMITTER_EMAIL", "t@t")
            .status();
        if !done.is_ok_and(|s| s.success()) {
            return None;
        }
    }
    *host.code_folders.lock().unwrap() = vec![repo.clone()];
    Some(repo)
}

/// A code task of `repo`: its chat and its worktree.
pub(super) fn code_task(host: &TestHost, base: &Path, repo: &Path) -> (String, PathBuf) {
    let (config, approved) = (host.dir.path(), [repo.to_path_buf()]);
    let chosen = crate::chat::code::PickedFolders::default();
    let added =
        crate::chat::code::add_repo(config, &approved, &chosen, repo.to_str().unwrap()).unwrap();
    let worktrees = base.join("worktrees");
    let task =
        crate::chat::code::create_task(config, &worktrees, &approved, &added.id, "Work").unwrap();
    (task.conversations[0].clone(), PathBuf::from(task.worktree))
}

/// The turn a surface starts, or `None` where git is missing.
fn turn_of(surface: Surface, host: &TestHost, base: &Path) -> Option<TurnRequest> {
    let mode = match surface {
        Surface::Changes => ApprovalMode::Autonomous,
        Surface::Quiet | Surface::Pausing => ApprovalMode::Unattended,
        _ => ApprovalMode::Auto,
    };
    let mut asked = request("Do the work", mode);
    match surface {
        Surface::Task => {
            let repo = repository(host, base)?;
            let (chat, tree) = code_task(host, base, &repo);
            asked.conversation_id = chat;
            asked.workdir = Some(tree.to_string_lossy().into_owned());
        }
        Surface::Folder => {
            let repo = repository(host, base)?;
            asked.workdir = Some(repo.to_string_lossy().into_owned());
        }
        Surface::Pausing => {
            let runs = host.state.part::<ScheduledRuns>();
            assert!(runs.begin(ScheduledRun {
                task_id: "routine".into(),
                title: "Work".into(),
                wait: Some(std::time::Duration::from_secs(3600)),
                keep_awake: false,
            }));
            runs.attach("routine", &asked.conversation_id);
        }
        _ => {}
    }
    Some(asked)
}

/// The model of the turn: it makes the one call, itself or through a worker, and answers.
fn model_of(surface: Surface, tool: &str, input: &Value) -> MockCompletionModel {
    let mut turns = vec![calls(tool, input.clone())];
    if surface == Surface::Worker {
        let brief = json!({ "tasks": [{ "title": "Work", "instructions": "Do the work" }] });
        turns.insert(0, calls(builtins::DELEGATE, brief));
        turns.push(says(
            "I tried the call I was given and this is all there is to report.",
        ));
    }
    // A code task may ask once more for what is left to check.
    turns.extend((0..4).map(|_| says("Done.")));
    MockCompletionModel::from_stream_turns(turns)
}

/// Whether a request is the model check of one action, not a step of the turn.
fn is_check(request: &rig_core::completion::CompletionRequest) -> bool {
    let text = serde_json::to_string(&request.chat_history).unwrap();
    text.contains("You decide whether an AI assistant may take an action")
}

/// What the call returned, as the model's next request carries it.
fn returned(model: &MockCompletionModel, surface: Surface) -> String {
    let next = if surface == Surface::Worker { 2 } else { 1 };
    let steps: Vec<_> = model
        .requests()
        .into_iter()
        .filter(|r| !is_check(r))
        .collect();
    serde_json::to_string(&steps[next].chat_history).unwrap()
}

/// How the app tells the model that a call was not made because nobody may answer.
const REFUSALS: &[&str] = &[
    "nobody is watching",
    "Nobody is watching",
    "may not make changes",
    "may not run code",
    "may not start commands",
];

/// Today's answer for `case` on `surface` and the one decision's; `None` where git is missing. A
/// call the app first has checked by the chat's model is made again with a reviewer that agrees,
/// to see what is left.
async fn both(case: &Case, surface: Surface) -> Option<(char, char)> {
    let (today, checked, then) = answer(case, surface, false).await?;
    if !checked {
        return Some((today, then));
    }
    let today = match answer(case, surface, true).await?.0 {
        'R' => 'M',
        other => other,
    };
    Some((today, then))
}

/// The account as someone who uses the Shell in chats has it: one folder open to every chat.
fn open_a_folder(host: &TestHost, base: &Path) {
    let open = base.join("open");
    std::fs::create_dir_all(&open).unwrap();
    let file = host.dir.path().join("accounts/local/settings.json");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let account = json!({ "filesystem_allowed_roots": [open], "bash_enabled": true });
    std::fs::write(file, account.to_string()).unwrap();
}

/// The one decision's answer for the call `asked` made, with what the chat may use now.
fn decided(case: &Case, surface: Surface, host: &TestHost, asked: &TurnRequest) -> char {
    use cortex_kernel::approval::decide::{decide, Keep, Verdict};
    let dir = host.dir.path();
    let mut chat = store::load_conversation(dir, &asked.conversation_id).unwrap();
    if surface == Surface::Changes {
        let routine: crate::chat::tasks::Task = serde_json::from_value(json!({
            "id": "routine", "title": "Work", "prompt": "Do the work",
            "frequency": { "kind": "daily", "time": "08:00" },
            "allowChanges": true, "createdAt": "2026-12-22T08:00:00Z",
        }))
        .unwrap();
        crate::chat::tasks::save(dir, routine).unwrap();
        chat.task_id = Some("routine".into());
        store::save_conversation(dir, &chat).unwrap();
    }
    let folders = host.code_folders.lock().unwrap().clone();
    let scope = crate::chat::scope::scope_for(
        &chat,
        None,
        None,
        &folders,
        crate::tools::session_scope::Runtime::Sandbox,
        Vec::new(),
    );
    let id = match surface {
        Surface::Worker => store::worker_id(&chat.id),
        _ => chat.id.clone(),
    };
    // In a Code folder the program runs in that folder, as the Shell's command it becomes.
    let as_command = surface == Surface::Folder && case.tool == sandbox::RUN_CODE;
    let named = if as_command { "bash__run" } else { case.tool };
    let (connector, name) = match named.split_once("__") {
        Some((connector, name)) => (Some(connector.to_string()), name),
        None => (None, named),
    };
    let tool = crate::chat::tools::ChatTool {
        name: named.into(),
        read_only: connector.as_deref() == Some("mcp-notes"),
        connector_id: connector,
        tool_name: name.into(),
        description: String::new(),
        parameters: json!({}),
    };
    // Today's run has no address, so that it opens no browser.
    let input = match case.tool {
        webpage::BROWSER_ACT => json!({ "url": "https://example.invalid" }),
        _ if as_command => tools::from_run_code(&case.input).unwrap(),
        _ => case.input.clone(),
    };
    let call = tools::facts::Call {
        host,
        dir,
        chat: &id,
        tool: &tool,
        input: &input,
        mode: asked.approval,
        target: &crate::chat::computer::Target::Host,
        restore_point: surface == Surface::Task,
        isolated: case.needs != Need::NoSandbox,
        quiet: false,
        confidential: false,
    };
    let now = crate::chat::scope::current::current(host, dir, &id, &scope);
    match decide(&tools::facts::gather(&call, &now, None)) {
        Verdict::Run => 'R',
        Verdict::Ask {
            keep: Keep::Never, ..
        } => 'A',
        Verdict::Ask { .. } => 'K',
        Verdict::Refuse(_) => 'N',
    }
}

/// The app's answer, whether it had the call checked by the chat's model, and the one decision's.
async fn answer(case: &Case, surface: Surface, agrees: bool) -> Option<(char, bool, char)> {
    let host = Arc::new(TestHost::new());
    let base = tempfile::tempdir().unwrap();
    let reached = destinations(&host, case.tool);
    if agrees {
        with_reviewer(&host, "ALLOW");
    }
    let model = model_of(surface, case.tool, &case.input);
    host.model(MODEL, model.clone().erase());
    match case.needs {
        Need::Online => {
            let online = crate::chat::code::TaskSettings {
                shell_network: crate::chat::code::ShellNetwork::Always,
                ..Default::default()
            };
            crate::chat::code::save_settings(host.dir.path(), online).unwrap();
        }
        Need::NoSandbox => {
            let mut without = sandbox::unsandboxed_for_test().lock().unwrap();
            without.push(host.dir.path().to_path_buf());
        }
        _ => {}
    }
    let asked = turn_of(surface, &host, base.path())?;
    open_a_folder(&host, base.path());
    #[cfg(feature = "media-extra")]
    crate::chat::animation::testing::fake_programs(host.dir.path(), "");
    run(&host, &asked).await.unwrap();

    let label = format!("{} on {surface:?}", case.what);
    let cards = host.approvals.lock().unwrap().len();
    let text = returned(&model, surface);
    let answer = if text.contains("There is no tool named") {
        '-'
    } else if cards > 0 {
        assert_eq!(cards, 1, "{label}: one card");
        'A'
    } else if text.contains("tool call not approved") {
        'U'
    } else if REFUSALS.iter().any(|r| text.contains(r)) {
        'N'
    } else {
        'R'
    };
    let reached = reached.lock().unwrap().len();
    if case.tool.contains("__") {
        assert_eq!(reached, usize::from(answer == 'R'), "{label}: {text}");
    } else if answer != 'R' {
        assert_eq!(reached, 0, "{label}: {text}");
    }
    let then = match answer {
        '-' => '-',
        _ => decided(case, surface, &host, &asked),
    };
    Some((answer, model.requests().iter().any(is_check), then))
}

/// Whether this computer has what the case needs; a row it cannot run is named, not passed.
fn possible(case: &Case) -> bool {
    let found = match case.needs {
        Need::Sandbox => sandbox::bubblewrap().is_some(),
        Need::Browser => webpage::act_definition().is_some(),
        _ => true,
    };
    if !found {
        eprintln!("not checked here: {} needs {:?}", case.what, case.needs);
    }
    found
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn each_surface_answers_as_the_table_says() {
    let rows = cases().into_iter().filter(possible).map(|case| {
        tokio::spawn(async move {
            let (mut today, mut then) = (String::new(), String::new());
            for surface in SURFACES {
                let answers = both(&case, surface).await?;
                today.push(answers.0);
                then.push(answers.1);
            }
            Some((case.what, (case.today, case.then), (today, then)))
        })
    });
    let mut wrong = Vec::new();
    for row in rows.collect::<Vec<_>>() {
        let Some((what, expected, row)) = row.await.unwrap() else {
            eprintln!("not checked here: git is missing");
            return;
        };
        if (&*row.0, &*row.1) != expected {
            wrong.push(format!(
                "{what}: the table says {expected:?}, the app {row:?}"
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Every tool the engine runs itself has an effect, so none is `Unknown` by being forgotten. A
/// name is added to `tools/facts.rs` with its handler.
#[test]
fn every_built_in_tool_has_an_effect() {
    let dir = tempfile::tempdir().unwrap();
    let mut names: Vec<&str> = handlers::table().into_keys().collect();
    names.extend(builtins::NAMES);
    names.push(tools::ASK_USER);
    // A background command is read by its text, as the Shell's are.
    names.retain(|name| *name != terminal::START);
    names.retain(|name| tools::facts::handled(name, &Value::Null, dir.path()).is_none());
    assert!(names.is_empty(), "{names:?}");
}
