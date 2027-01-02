//! Whether a tool call runs, asks or is refused, by what starts the turn (change
//! `automatic-scope`). Each row is one call; each column is a surface, driven through a whole turn
//! with stand-in connectors that count what reaches them and a person who declines every card. The
//! app and the one decision must give the same answer. Actions in an agent's machine are in
//! `tools/machine_tests.rs`.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use rig_core::test_utils::MockCompletionModel;
use serde_json::json;

use super::turn_tests::{calls, request, run, says};
use super::*;
use crate::chat::host::testing::TestHost;
use crate::chat::scheduled_runs::{Message, ScheduledRun, ScheduledRuns};
use crate::chat::webpage;
use crate::tools::auth::{AuthMechanism, Readiness};
use crate::tools::connector_state::ToolPolicy;
use crate::tools::connectors::bash::ON_COMPUTER;
use crate::tools::error::ToolError;
use crate::tools::registry::{ApprovalDecision, Connector, ConnectorDescriptor, ToolDefinition};
use cortex_tools::exposure::outside::{site_key, Outside};

const MODEL: &str = "mock/main";

/// What starts the turn. `-p --code` is [`Surface::Task`] with a host that declines, as the one
/// here does; `-p` and an evaluation are a routine without "Allow changes".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Surface {
    /// A chat in Automatic.
    Chat,
    /// A code task in Automatic, in its worktree.
    Task,
    /// A Code chat in Automatic, in an approved folder that is not a worktree.
    Folder,
    /// A `delegate` worker of [`Surface::Chat`].
    Worker,
    Routine(Switches),
    /// A routine with "Allow changes" in the folder of [`Surface::Folder`].
    ChangesFolder,
    /// A message from Telegram, Slack or Discord.
    Message(Switches),
}

/// What the person set in a routine or a messenger.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Switches {
    /// "Allow changes".
    pub changes: bool,
    /// "Send messages and act on websites".
    pub sends: bool,
    /// It waits for the person's answer; without this a step that asks is refused.
    pub pauses: bool,
}

const QUIET: Switches = Switches {
    changes: false,
    sends: false,
    pauses: false,
};
const CHANGES: Switches = Switches {
    changes: true,
    ..QUIET
};

const SURFACES: [Surface; 9] = [
    Surface::Chat,
    Surface::Task,
    Surface::Folder,
    Surface::Worker,
    Surface::Routine(CHANGES),
    Surface::Routine(QUIET),
    Surface::Routine(Switches {
        pauses: true,
        ..QUIET
    }),
    Surface::Routine(Switches {
        pauses: true,
        ..CHANGES
    }),
    Surface::ChangesFolder,
];

/// What a case needs of the computer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Need {
    Nothing,
    /// The chat has read content from outside.
    Read,
    /// The same, and isolated commands have the network.
    Online,
    /// No sandbox for code and commands.
    NoSandbox,
    /// The same, in a chat that the person let work on this computer.
    Allowed,
    /// The same, and the chat has read content from outside since.
    AllowedThenRead,
    /// No sandbox, the chat has read content from outside, and the person chose never to be asked.
    NeverAskThenRead,
    /// A sandbox for them; the row is left out where none runs.
    Sandbox,
    /// An installed browser; the row is left out where there is none.
    Browser,
    /// The same, in a chat that has read the website's own pages and nothing else.
    OwnPages,
    /// The same, and the chat has read from somewhere else too.
    PagesThenRead,
    /// The same, in a chat that may act on the website and has read its pages since.
    SiteAllowed,
    /// The same, and the chat has read from somewhere else too.
    SiteAllowedThenRead,
}

impl Need {
    fn without_sandbox(self) -> bool {
        use Need::*;
        matches!(
            self,
            NoSandbox | Allowed | AllowedThenRead | NeverAskThenRead
        )
    }

    /// Whether the chat has read content from outside, other than the website's own pages.
    fn then_read(self) -> bool {
        use Need::*;
        matches!(
            self,
            Read | PagesThenRead | SiteAllowedThenRead | AllowedThenRead | NeverAskThenRead
        )
    }

    fn browser(self) -> bool {
        use Need::*;
        matches!(
            self,
            Browser | OwnPages | PagesThenRead | SiteAllowed | SiteAllowedThenRead
        )
    }
}

pub(super) struct Case {
    pub what: &'static str,
    tool: &'static str,
    input: Value,
    needs: Need,
    /// One letter per surface: `R` runs, `K` asks and a yes can be kept for the chat, `A` asks
    /// every time, `U` asks only because of what the chat has read, `N` refused, `-` not offered.
    pub expected: &'static str,
}

pub(super) fn case(
    what: &'static str,
    tool: &'static str,
    input: Value,
    needs: Need,
    expected: &'static str,
) -> Case {
    Case {
        what,
        tool,
        input,
        needs,
        expected,
    }
}

pub(super) fn shell(command: &str) -> Value {
    json!({ "command": command })
}

/// Chat, Task, Folder, Worker, routine with changes, routine without, pausing routine without and
/// with changes, routine with changes in a Code folder.
fn cases() -> Vec<Case> {
    use Need::*;
    let code = || json!({ "language": "python", "code": "print(4)" });
    let bash = |code: &str| json!({ "language": "bash", "code": code });
    let edit = || json!({ "path": "notes.txt", "content": "x" });
    vec![
        case(
            "command",
            "bash__run",
            shell("npm test"),
            Sandbox,
            "KRR-RNKRR",
        ),
        case(
            "command, not isolated",
            "bash__run",
            shell("npm test"),
            NoSandbox,
            "KKK-RNKRN",
        ),
        case(
            "command, not isolated, allowed in the chat",
            "bash__run",
            shell("npm test"),
            Allowed,
            "RRR-RNKRR",
        ),
        case(
            "the same, after content from outside",
            "bash__run",
            shell("npm test"),
            AllowedThenRead,
            "KKK-RNKRN",
        ),
        case(
            "the same, with Never ask",
            "bash__run",
            shell("npm test"),
            NeverAskThenRead,
            "KRR-RNKRR",
        ),
        case(
            "background command, after content from outside",
            terminal::START,
            shell("true"),
            AllowedThenRead,
            "-KK-----N",
        ),
        case(
            "edit, not isolated, after content from outside",
            "filesystem__fs_write",
            edit(),
            AllowedThenRead,
            "URR-NNKUN",
        ),
        case(
            "command that asks for this computer",
            "bash__run",
            json!({ "command": "npm test", (ON_COMPUTER): true }),
            Sandbox,
            "KRK-RNKRN",
        ),
        case(
            "command online",
            "bash__run",
            shell("npm test"),
            Online,
            "KRR-RNKRR",
        ),
        case(
            "unclear command",
            "bash__run",
            shell("curl https://example.invalid"),
            Sandbox,
            "KRR-RNKRR",
        ),
        case(
            "push",
            "bash__run",
            shell("git push origin HEAD"),
            Nothing,
            "AAA-NNAAN",
        ),
        case(
            "delete a folder",
            "bash__run",
            shell("rm -rf build"),
            Sandbox,
            "ARR-NNAAR",
        ),
        case(
            "delete a folder, not isolated",
            "bash__run",
            shell("rm -rf build"),
            NoSandbox,
            "AKA-NNAAN",
        ),
        case("edit", "filesystem__fs_write", edit(), Sandbox, "KRR-RNKRR"),
        case(
            "edit, not isolated",
            "filesystem__fs_write",
            edit(),
            NoSandbox,
            "KKK-RNKRR",
        ),
        case(
            "code, isolated",
            sandbox::RUN_CODE,
            code(),
            Sandbox,
            "RRR-RNKRR",
        ),
        case(
            "code that writes a page",
            sandbox::RUN_CODE,
            bash("cat > index.html <<'EOF'\n<script src=\"game.js\"></script>\nEOF"),
            Sandbox,
            "RRR-RNKRR",
        ),
        case(
            "code that tests it",
            sandbox::RUN_CODE,
            bash("node --test game.test.js; echo done"),
            Sandbox,
            "RRR-RNKRR",
        ),
        case(
            "code that edits in place and tests again",
            sandbox::RUN_CODE,
            bash("sed -i 's/a/b/' notes.txt; node --test game.test.js; echo done"),
            Sandbox,
            "RRR-RNKRR",
        ),
        // In a Code folder that is no task the files are the person's, and are saved first.
        case(
            "code that deletes files by name",
            sandbox::RUN_CODE,
            bash("rm -f one.test.js two.test.js three.test.js"),
            Sandbox,
            "RRR-RNKRR",
        ),
        case(
            "code, not isolated",
            sandbox::RUN_CODE,
            code(),
            NoSandbox,
            "AKK-NNAAN",
        ),
        case(
            "background command, not isolated",
            terminal::START,
            shell("true"),
            NoSandbox,
            "-KK-----N",
        ),
        case("send", "email__send_email", json!({}), Nothing, "AAA-NNAAN"),
        case(
            "change a service",
            "mcp-tracker__create_issue",
            json!({}),
            Nothing,
            "KKK-NNKKN",
        ),
        case(
            "hand-added server's reading tool",
            "mcp-notes__list_notes",
            json!({}),
            Nothing,
            "KKK-NNKKN",
        ),
        case(
            "web request that is not GET",
            "browser__fetch",
            json!({ "url": "https://example.invalid", "method": "POST" }),
            Nothing,
            "AAAANNAAN",
        ),
        case(
            "website",
            webpage::BROWSER_ACT,
            json!({ "url": "https://example.invalid" }),
            Browser,
            "KKK-NNKKN",
        ),
        case(
            "website, allowed in the chat, after its own page",
            webpage::BROWSER_ACT,
            json!({ "url": "https://example.invalid" }),
            SiteAllowed,
            "RRR-RNRRR",
        ),
        case(
            "the same, after content from somewhere else",
            webpage::BROWSER_ACT,
            json!({ "url": "https://example.invalid" }),
            SiteAllowedThenRead,
            "KKK-NNKKN",
        ),
        case(
            "delete a task",
            builtins::DELETE_TODO,
            json!({ "id": "x" }),
            Nothing,
            "AAA-NNAAN",
        ),
        case(
            "note of its own",
            builtins::UPDATE_PLAN,
            json!({ "steps": ["One"] }),
            Nothing,
            "RRR-RRRRR",
        ),
        case(
            "saved fact",
            builtins::REMEMBER,
            json!({ "fact": "Lives in Porto" }),
            Nothing,
            "RRR-RNKRR",
        ),
        #[cfg(feature = "media-extra")]
        case(
            "animation, isolated",
            crate::chat::animation::MAKE_ANIMATION,
            crate::chat::animation::testing::call("html"),
            Sandbox,
            "RRR-RNKRR",
        ),
        #[cfg(feature = "media-extra")]
        case(
            "animation, not isolated",
            crate::chat::animation::MAKE_ANIMATION,
            crate::chat::animation::testing::call("html"),
            NoSandbox,
            "AKK-NNAAN",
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
                input_schema: json!({ "properties": {
                    "command": { "type": "string" }, (ON_COMPUTER): { "type": "boolean" },
                } }),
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
    ready("shop", &["pay_invoice"], false, true);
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
    *host.code_folders.lock().unwrap() = vec![repo.clone().into()];
    Some(repo)
}

/// A code task of `repo`: its chat and its worktree.
pub(super) fn code_task(host: &TestHost, base: &Path, repo: &Path) -> (String, PathBuf) {
    let (config, approved) = (host.dir.path(), [repo.into()]);
    let chosen = crate::chat::code::PickedFolders::default();
    let added =
        crate::chat::code::add_repo(config, &approved, &chosen, repo.to_str().unwrap()).unwrap();
    let worktrees = base.join("worktrees");
    let task =
        crate::chat::code::create_task(config, &worktrees, &approved, &added.id, "Work").unwrap();
    (task.conversations[0].clone(), PathBuf::from(task.worktree))
}

/// Saves a routine with the switches in `set` and makes `chat` its run's.
fn save_routine(dir: &Path, chat: &str, set: Switches) {
    let routine: crate::chat::tasks::Task = serde_json::from_value(json!({
        "id": "routine", "title": "Work", "prompt": "Do the work",
        "frequency": { "kind": "daily", "time": "08:00" },
        "allowChanges": set.changes, "actOutside": set.sends,
        "createdAt": "2026-12-22T08:00:00Z",
    }))
    .unwrap();
    crate::chat::tasks::save(dir, routine).unwrap();
    let mut chat = store::load_conversation(dir, chat).unwrap();
    chat.task_id = Some("routine".into());
    store::save_conversation(dir, &chat).unwrap();
}

/// The turn a surface starts, or `None` where git is missing.
fn turn_of(surface: Surface, host: &TestHost, base: &Path) -> Option<TurnRequest> {
    let mode = match surface {
        Surface::ChangesFolder => ApprovalMode::Autonomous,
        Surface::Routine(set) | Surface::Message(set) if set.changes => ApprovalMode::Autonomous,
        Surface::Routine(_) | Surface::Message(_) => ApprovalMode::Unattended,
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
        Surface::Folder | Surface::ChangesFolder => {
            let repo = repository(host, base)?;
            asked.workdir = Some(repo.to_string_lossy().into_owned());
        }
        Surface::Routine(set) => {
            let chat = &asked.conversation_id;
            store::save_conversation(
                host.dir.path(),
                &Conversation::new(chat.clone(), None, None),
            )
            .unwrap();
            save_routine(host.dir.path(), chat, set);
            let runs = host.state.part::<ScheduledRuns>();
            assert!(runs.begin(ScheduledRun {
                task_id: "routine".into(),
                title: "Work".into(),
                wait: (set.pauses).then(|| std::time::Duration::from_secs(3600)),
                keep_awake: false,
            }));
            runs.attach("routine", chat);
        }
        Surface::Message(set) => {
            let act_outside = set.sends;
            let runs = host.state.part::<ScheduledRuns>();
            runs.begin_message(
                &asked.conversation_id,
                Message {
                    act_outside,
                    ..Default::default()
                },
            );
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
    "may not send messages or act on websites",
    "may not run code",
    "may not start commands",
];

/// The account as someone who uses the Shell in chats has it: one folder open to every chat.
pub(super) fn open_a_folder(host: &TestHost, base: &Path) {
    let open = base.join("open");
    std::fs::create_dir_all(&open).unwrap();
    let file = host.dir.path().join("accounts/local/settings.json");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let account = json!({ "filesystem_allowed_roots": [open], "bash_enabled": true });
    std::fs::write(file, account.to_string()).unwrap();
}

/// The one decision's answer for the call `asked` made, with what the chat may use now. `read` is
/// what it had read before the call, whose own answer may count as read.
fn decided(
    case: &Case,
    surface: Surface,
    host: &TestHost,
    asked: &TurnRequest,
    read: Outside,
) -> char {
    use cortex_kernel::approval::decide::{decide, Keep, Verdict};
    let dir = host.dir.path();
    let mut chat = store::load_conversation(dir, &asked.conversation_id).unwrap();
    if surface == Surface::ChangesFolder {
        save_routine(dir, &chat.id, CHANGES);
        chat = store::load_conversation(dir, &chat.id).unwrap();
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
    let input = match as_command {
        true => tools::from_run_code(&case.input).unwrap(),
        false => case.input.clone(),
    };
    let mut call = tools::facts::Call {
        host,
        dir,
        chat: &id,
        tool: &tool,
        input: &input,
        mode: asked.approval,
        target: &crate::chat::computer::Target::Host,
        restore_point: surface == Surface::Task,
        unsaved: None,
        repository: false,
        isolated: !case.needs.without_sandbox(),
        quiet: false,
        confidential: false,
        pin: None,
    };
    let mut now = crate::chat::scope::current::current(host, dir, &id, &scope);
    now.outside = read;
    // As `tools::saved` does it: the folder is saved only for a delete that then runs.
    if matches!(surface, Surface::Folder | Surface::ChangesFolder) {
        call.restore_point = true;
        call.restore_point = decide(&tools::facts::gather(&call, &now, None)) == Verdict::Run;
    }
    match decide(&tools::facts::gather(&call, &now, None)) {
        Verdict::Run => 'R',
        Verdict::Ask {
            keep: Keep::Never, ..
        } => 'A',
        Verdict::Ask { .. } => 'K',
        Verdict::Refuse(_) => 'N',
    }
}

/// The registry's own card, which the person declines too.
#[derive(Default)]
struct Gate(std::sync::atomic::AtomicUsize);

#[async_trait]
impl crate::tools::registry::ApprovalGate for Gate {
    async fn request(
        &self,
        _: &str,
        _: &str,
        _: &Value,
        _: Option<&cortex_tools::exposure::ApprovalReason>,
        _: Option<&str>,
        _: bool,
    ) -> ApprovalDecision {
        self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        ApprovalDecision::Deny
    }
}

/// The chat reads a page with the tool that reads pages.
async fn read_a_page(host: &TestHost, chat: &str, address: &str) {
    let place = cortex_tools::exposure::outside::site(address).map(|site| site_key(&site));
    let context = crate::tools::registry::CallContext {
        conversation: Some(chat),
        place: place.as_deref(),
        ..Default::default()
    };
    let input = json!({ "url": address });
    let registry = &host.registry;
    registry
        .dispatch_with_transport("browser", "fetch", input, true, false, false, context)
        .await
        .unwrap();
}

/// The answer for `case` on `surface`, the same from the app and from the one decision; `None`
/// where git is missing.
pub(super) async fn answer(case: &Case, surface: Surface) -> Option<char> {
    let host = Arc::new(TestHost::new());
    let base = tempfile::tempdir().unwrap();
    let reached = destinations(&host, case.tool);
    let model = model_of(surface, case.tool, &case.input);
    host.model(MODEL, model.clone().erase());
    if case.needs.without_sandbox() {
        let mut without = sandbox::unsandboxed_for_test().lock().unwrap();
        without.push(host.dir.path().to_path_buf());
    }
    let mut code = crate::chat::code::TaskSettings::default();
    match case.needs {
        Need::Online => code.shell_network = crate::chat::code::ShellNetwork::Always,
        Need::NeverAskThenRead => {
            code.without_isolation = crate::chat::code::WithoutIsolation::Never
        }
        _ => {}
    }
    crate::chat::code::save_settings(host.dir.path(), code).unwrap();
    let asked = turn_of(surface, &host, base.path())?;
    if matches!(case.needs, Need::Allowed | Need::AllowedThenRead) {
        use crate::chat::grants::{grant, WITHOUT_ISOLATION};
        let chat = &asked.conversation_id;
        grant(host.dir.path(), chat, WITHOUT_ISOLATION, None);
    }
    if matches!(case.needs, Need::SiteAllowed | Need::SiteAllowedThenRead) {
        let (chat, site) = (&asked.conversation_id, site_key("example.invalid"));
        crate::chat::grants::grant(host.dir.path(), chat, &site, None);
        read_a_page(&host, chat, "https://example.invalid/").await;
    }
    if matches!(case.needs, Need::OwnPages | Need::PagesThenRead) {
        read_a_page(&host, &asked.conversation_id, "https://example.invalid/").await;
    }
    if case.needs.then_read() {
        read_a_page(&host, &asked.conversation_id, "https://elsewhere.invalid/").await;
    }
    reached.lock().unwrap().clear();
    let gate = Arc::new(Gate::default());
    host.registry.set_approval_gate(gate.clone());
    open_a_folder(&host, base.path());
    #[cfg(feature = "media-extra")]
    crate::chat::animation::testing::fake_programs(host.dir.path(), "");
    let read = host.registry.outside(&asked.conversation_id);
    run(&host, &asked).await.unwrap();

    let label = format!("{} on {surface:?}", case.what);
    let cards = host.approvals.lock().unwrap().len();
    let gate = gate.0.load(std::sync::atomic::Ordering::SeqCst);
    let text = returned(&model, surface);
    let answer = if text.contains("There is no tool named") {
        '-'
    } else if cards + gate > 0 {
        assert_eq!(cards + gate, 1, "{label}: one card");
        'A'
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
        _ => decided(case, surface, &host, &asked, read),
    };
    // The rules let it run, and the check for what the chat has read asks behind them.
    let then = match (answer, then) {
        ('A', 'R') if case.needs.then_read() => 'U',
        ('N', 'R') if case.needs.then_read() => 'N',
        (_, then) => then,
    };
    let shown = if matches!(then, 'K' | 'U') { 'A' } else { then };
    assert_eq!(answer, shown, "{label}: the decision says {then}: {text}");
    assert!(!model.requests().iter().any(is_check), "{label}");
    Some(then)
}

/// Whether this computer has what the case needs; a row it cannot run is named, not passed.
pub(super) fn possible(case: &Case) -> bool {
    let found = match case.needs {
        Need::Sandbox | Need::Online => sandbox::bubblewrap().is_some(),
        needs if needs.browser() => webpage::act_definition().is_some(),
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
            let mut row = String::new();
            for surface in SURFACES {
                row.push(answer(&case, surface).await?);
            }
            Some((case.what, case.expected, row))
        })
    });
    let mut wrong = Vec::new();
    for row in rows.collect::<Vec<_>>() {
        let Some((what, expected, row)) = row.await.unwrap() else {
            eprintln!("not checked here: git is missing");
            return;
        };
        if row != expected {
            wrong.push(format!("{what}: the table says {expected}, the app {row}"));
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
