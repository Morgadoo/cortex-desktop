//! Where the commands the assistant runs really run, by what starts them and how (change
//! `folder-chat-isolation`): each row is a whole turn whose command reports what it sees and can
//! change. Cargo's own variables stand for the keys in the app's environment.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use rig_core::test_utils::MockCompletionModel;
use serde_json::json;

use super::turn_tests::{calls, request, run, says, with_reviewer};
use super::*;
use crate::chat::code::TaskBackground;
use crate::chat::grants::{self, WITHOUT_ISOLATION};
use crate::chat::host::testing::TestHost;
use crate::tools::connectors::bash::{BashConnector, ON_COMPUTER};
use crate::tools::registry::ApprovalDecision;
use cortex_kernel::approval::OUTSIDE_SANDBOX;

const MODEL: &str = "mock/main";
const RUN: &str = "bash__run";

/// What starts the turn.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Surface {
    /// An ordinary chat, with the Shell on in one open folder.
    Chat,
    /// A chat in an approved Code folder.
    Folder,
    Task,
    /// A routine with "Allow changes" in a Code folder.
    Routine,
    /// A `delegate` worker of a task.
    Worker,
}
use Surface::*;

/// One chat with its folder, whose commands reach a real connector.
struct Setup {
    host: Arc<TestHost>,
    asked: TurnRequest,
    /// The folder the commands start in.
    folder: PathBuf,
    base: tempfile::TempDir,
    _cache: tempfile::TempDir,
}

fn git(dir: &Path, args: &[&str]) -> String {
    let done = cortex_machines::task_shell::host_git_at(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .args(args)
        .output()
        .unwrap();
    assert!(done.status.success(), "git {args:?}: {done:?}");
    String::from_utf8(done.stdout).unwrap().trim().to_string()
}

fn setup(surface: Surface) -> Setup {
    let host = Arc::new(TestHost::new());
    let config = host.dir.path().to_path_buf();
    let base = tempfile::tempdir().unwrap();
    let root = base.path().canonicalize().unwrap();
    let (repo, open) = (root.join("app"), root.join("open"));
    for dir in [&repo, &open] {
        std::fs::create_dir_all(dir).unwrap();
    }
    std::fs::write(root.join("private"), "x").unwrap();
    std::fs::write(repo.join("a.txt"), "a\n").unwrap();
    git(&repo, &["init", "-q", "-b", "work"]);
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-qm", "first"]);
    let cache = tempfile::tempdir().unwrap();
    let shell = BashConnector::headless(true, vec![open.clone()], &config, cache.path());
    host.registry.register(shell);
    host.registry.set_connector_enabled("bash", true);
    super::policy_tests::open_a_folder(&host, &root);
    let mode = match surface {
        Routine => ApprovalMode::Autonomous,
        _ => ApprovalMode::Auto,
    };
    let mut asked = request("Do the work", mode);
    let folder = match surface {
        Chat => open,
        Folder | Routine => repo.clone(),
        Task | Worker => {
            let approved = [repo.clone().into()];
            let chosen = crate::chat::code::PickedFolders::default();
            let added =
                crate::chat::code::add_repo(&config, &approved, &chosen, repo.to_str().unwrap())
                    .unwrap();
            let trees = root.join("worktrees");
            let task =
                crate::chat::code::create_task(&config, &trees, &approved, &added.id, "Work")
                    .unwrap();
            asked.conversation_id = task.conversations[0].clone();
            PathBuf::from(task.worktree)
        }
    };
    if surface != Chat {
        *host.code_folders.lock().unwrap() = vec![repo.into()];
        asked.workdir = Some(folder.to_string_lossy().into_owned());
    }
    *host.answer.lock().unwrap() = ApprovalDecision::Deny;
    Setup {
        host,
        asked,
        folder,
        base,
        _cache: cache,
    }
}

impl Setup {
    /// Where no sandbox runs, as a test makes it here.
    fn without_sandbox(self) -> Self {
        crate::chat::sandbox::unsandboxed_for_test()
            .lock()
            .unwrap()
            .push(self.host.dir.path().to_path_buf());
        self
    }

    fn answer(&self, answer: ApprovalDecision) {
        *self.host.answer.lock().unwrap() = answer;
    }

    fn cards(&self) -> usize {
        self.host.approvals.lock().unwrap().len()
    }

    /// The last card says once, as the window shows it, that the command runs on this computer.
    fn card_says_computer(&self) -> bool {
        let shown = self.host.shown.lock().unwrap();
        let card = shown.last().unwrap();
        let also = card["also"].as_array().into_iter().flatten();
        let says = also.chain([&card["reason"]["detail"]]);
        // The question about the whole chat says it in words of its own.
        let chat = usize::from(card["chat"] == true);
        chat.max(says.filter(|why| **why == OUTSIDE_SANDBOX).count()) == 1
    }

    fn last_reason(&self) -> String {
        let reasons = self.host.reasons.lock().unwrap();
        reasons.last().cloned().unwrap_or_default()
    }

    /// Sends a message whose answer runs `line` with `tool`, and returns what came back.
    async fn command(&self, tool: &str, line: &str, on_computer: bool) -> String {
        let mut input = json!({ "command": line });
        if on_computer {
            input[ON_COMPUTER] = true.into();
        }
        self.turn(tool, input, false).await
    }

    /// A turn that makes one call, itself or through a worker; the call's result.
    async fn turn(&self, tool: &str, input: Value, worker: bool) -> String {
        self.try_turn(tool, input, worker).await.unwrap()
    }

    /// [`Self::turn`], or why the turn did not start.
    async fn try_turn(&self, tool: &str, input: Value, worker: bool) -> Result<String, String> {
        let mut turns = vec![calls(tool, input)];
        if worker {
            let brief = json!({ "tasks": [{ "title": "Work", "instructions": "Do the work" }] });
            turns.insert(0, calls(builtins::DELEGATE, brief));
            turns.push(says("I made the call and there is nothing else to report."));
        }
        // A turn may be asked for what is left to check, more than once where nobody watches.
        turns.extend((0..30).map(|_| says("Done.")));
        let model = MockCompletionModel::from_stream_turns(turns);
        with_reviewer(&self.host, "ALLOW");
        self.host.model(MODEL, model.clone().erase());
        let ran = run(&self.host, &self.asked).await;
        self.host.state.part::<terminal::Terminals>().stop_all();
        ran?;
        let steps: Vec<_> = model
            .requests()
            .into_iter()
            .map(|r| serde_json::to_value(&r.chat_history).unwrap())
            // The model check of one action is not a step of the turn.
            .filter(|r| !r.to_string().contains("You decide whether an AI assistant"))
            .collect();
        let history = steps[if worker { 2 } else { 1 }].as_array().unwrap();
        let text = &history.last().unwrap()["content"][0]["content"][0]["text"];
        Ok(text.as_str().unwrap().to_string())
    }

    /// Runs a program that says where it is, in the way `tool` runs one: [`ISOLATED`],
    /// [`computer`], or what the assistant was told instead.
    async fn probe(&self, worker: bool, tool: &str) -> String {
        let outside = self.base.path().canonicalize().unwrap();
        let program = format!(
            "T='{}'; k=no; [ -n \"$CARGO_PKG_NAME\" ] && k=yes; r=no; [ -r \"$T/private\" ] && r=yes; \
             touch \"$T/written\" here.txt 2> /dev/null; \
             n=no; [ $(wc -l < /proc/net/dev) -gt 3 ] && n=yes; echo \"keys=$k reads=$r network=$n.\"",
            outside.display()
        );
        std::fs::write(self.folder.join("probe.sh"), &program).unwrap();
        let written = outside.join("written");
        let _ = std::fs::remove_file(&written);
        let input = match (self.asked.workdir.is_some(), tool) {
            (true, sandbox::RUN_CODE) if self.asked.approval == ApprovalMode::Auto => {
                json!({ "language": "bash", "code": "sh probe.sh" })
            }
            // Elsewhere code may run in a folder of its own.
            (_, sandbox::RUN_CODE) => json!({ "language": "bash", "code": program }),
            _ => json!({ "command": "sh probe.sh" }),
        };
        let text = self.turn(tool, input, worker).await;
        let Some((_, said)) = text.split_once("keys=") else {
            return text;
        };
        let said = said.split('.').next().unwrap();
        format!(
            "keys={said} writes={}",
            if written.exists() { "yes" } else { "no" }
        )
    }
}

/// It sees and changes its own folder only.
const ISOLATED: &str = "keys=no reads=no network=no writes=no";
/// It runs with the person's own access, and still without the app's variables. Its network is
/// the one these tests have: none in a task of Cortex itself.
fn computer() -> String {
    let devices = std::fs::read_to_string("/proc/net/dev").unwrap_or_default();
    let network = if devices.lines().count() > 3 {
        "yes"
    } else {
        "no"
    };
    format!("keys=no reads=yes network={network} writes=yes")
}

fn sandbox_here() -> bool {
    crate::chat::sandbox::here_for_test()
}

/// Every way a command starts, where commands can be isolated: isolated and without a card, but
/// for the Shell of an ordinary chat, which has no Code folder.
#[tokio::test]
async fn a_command_runs_isolated_in_a_task_and_in_a_code_folder() {
    if !sandbox_here() {
        return;
    }
    for (surface, tool) in [
        (Chat, sandbox::RUN_CODE),
        (Folder, RUN),
        (Folder, terminal::START),
        (Folder, sandbox::RUN_CODE),
        (Task, RUN),
        (Task, terminal::START),
        (Task, sandbox::RUN_CODE),
        (Routine, RUN),
        (Routine, terminal::START),
        (Routine, sandbox::RUN_CODE),
        (Worker, terminal::START),
    ] {
        let s = setup(surface);
        let said = s.probe(surface == Worker, tool).await;
        assert_eq!(
            (said.as_str(), s.cards()),
            (ISOLATED, 0),
            "{surface:?} {tool}"
        );
    }
    let s = setup(Chat);
    s.answer(ApprovalDecision::Once);
    assert_eq!(s.probe(false, RUN).await, computer());
    assert!(s.card_says_computer());
}

/// With Privado on, the network the person turned on for code tasks is off, and the chat says so
/// once.
#[tokio::test]
async fn with_privado_on_a_task_has_no_network_and_the_chat_says_so_once() {
    use super::runner::{PRIVATE_IMAGE, PRIVATE_OFFLINE};
    let window = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../webview/pages/app/core/privado.ts"
    ));
    for text in [PRIVATE_OFFLINE, PRIVATE_IMAGE] {
        assert!(window.contains(&format!("'{text}'")), "{text}");
    }
    if !sandbox_here() {
        return;
    }
    const HERE: &str = "ollama/qwen3.5-4b";
    let mut s = setup(Task);
    let config = s.host.dir.path();
    let mut code = crate::chat::code::load_settings(config);
    code.shell_network = crate::chat::code::ShellNetwork::Always;
    crate::chat::code::save_settings(config, code).unwrap();
    crate::chat::egress::set_private(config, true);
    s.asked.model = HERE.into();
    for _ in 0..2 {
        let line = "n=no; [ $(wc -l < /proc/net/dev) -gt 3 ] && n=yes; echo network=$n";
        let mut turns = vec![calls(RUN, json!({ "command": line }))];
        turns.extend((0..30).map(|_| says("Done.")));
        let model = MockCompletionModel::from_stream_turns(turns);
        s.host.model(HERE, model.clone().erase());
        run(&s.host, &s.asked).await.unwrap();
        let sent = format!("{:?}", model.requests()[1].chat_history);
        assert!(sent.contains("network=no"), "{sent}");
    }
    let chat = store::load_conversation(s.host.dir.path(), &s.asked.conversation_id).unwrap();
    let said = |text: &str| chat.notices.iter().filter(|(_, n)| n == text).count();
    assert_eq!((said(PRIVATE_OFFLINE), said(PRIVATE_IMAGE)), (1, 0));
}

/// The code of an agent that has the network runs without it while Privado is on, over a whole
/// turn, and with it otherwise.
#[tokio::test]
async fn an_agents_code_has_its_network_only_with_privado_off() {
    use super::runner::PRIVATE_OFFLINE;
    if !sandbox_here() {
        return;
    }
    const HERE: &str = "ollama/qwen3.5-4b";
    let mut s = setup(Chat);
    let config = s.host.dir.path();
    let agent = json!({ "id": "surfer", "name": "Surfer", "codeNetwork": true, "createdAt": "2026-01-01T00:00:00Z" });
    crate::chat::agents::save(config, serde_json::from_value(agent).unwrap()).unwrap();
    s.asked.model = HERE.into();
    s.answer(ApprovalDecision::Once);
    for (privado, network) in [(true, "network=no"), (false, "network=yes")] {
        crate::chat::egress::set_private(config, privado);
        s.asked.conversation_id = format!("chat-{privado}");
        let mut chat = Conversation::new(s.asked.conversation_id.clone(), None, Some(HERE.into()));
        chat.agent_id = Some("surfer".into());
        store::save_conversation(config, &chat).unwrap();
        let line = "n=no; [ $(wc -l < /proc/net/dev) -gt 3 ] && n=yes; echo network=$n";
        let code = json!({ "language": "bash", "code": line });
        let mut turns = vec![calls(sandbox::RUN_CODE, code)];
        turns.extend((0..30).map(|_| says("Done.")));
        let model = MockCompletionModel::from_stream_turns(turns);
        s.host.model(HERE, model.clone().erase());
        run(&s.host, &s.asked).await.unwrap();
        let sent = format!("{:?}", model.requests()[1].chat_history);
        assert!(sent.contains(network), "Privado {privado}: {sent}");
        let chat = store::load_conversation(config, &s.asked.conversation_id).unwrap();
        let said = chat.notices.iter().any(|(_, n)| n == PRIVATE_OFFLINE);
        assert_eq!(said, privado);
    }
}

/// Where nothing isolates commands, Automatic asks and the card says why. A routine nobody watches
/// leaves the command for the person, however it starts it (owner's decision, 22/12).
#[tokio::test]
async fn without_isolation_a_command_asks_and_runs_on_this_computer() {
    for (surface, tool) in [
        (Chat, RUN),
        (Folder, RUN),
        (Folder, terminal::START),
        (Folder, sandbox::RUN_CODE),
        (Task, RUN),
        (Task, terminal::START),
        (Task, sandbox::RUN_CODE),
        (Worker, terminal::START),
    ] {
        let s = setup(surface).without_sandbox();
        s.answer(ApprovalDecision::Once);
        let said = s.probe(surface == Worker, tool).await;
        assert_eq!(
            (said.as_str(), s.cards()),
            (computer().as_str(), 1),
            "{surface:?} {tool}"
        );
        assert!(s.card_says_computer(), "{surface:?} {tool}");
    }
    for tool in [RUN, terminal::START] {
        let s = setup(Routine).without_sandbox();
        let said = s.probe(false, tool).await;
        assert!(said.contains("nobody is watching"), "{tool}: {said}");
        assert_eq!(s.cards(), 0, "{tool}");
    }
}

/// In a Code folder the assistant can ask for this computer. Declined, nothing runs; "Continue"
/// allows one command; "Always allow" lets this chat work there until it is taken back, and never
/// covers a push.
#[tokio::test]
async fn a_folder_chat_works_on_this_computer_once_the_person_allows_it() {
    if !sandbox_here() {
        return;
    }
    for tool in [RUN, terminal::START] {
        let s = setup(Folder);
        let made = |name: &str| s.folder.join(name).exists();
        let said = s.command(tool, "touch one", true).await;
        assert!(said.contains("declined") && !made("one"), "{tool}: {said}");
        assert!(s.card_says_computer(), "{tool}");
        s.answer(ApprovalDecision::Once);
        s.command(tool, "touch two", true).await;
        s.command(tool, "touch three", true).await;
        assert!(made("two") && made("three") && s.cards() == 3, "{tool}");
        s.answer(ApprovalDecision::Always);
        s.command(tool, "touch four", true).await;
        let config = s.host.dir.path();
        let kept = grants::list(config);
        assert_eq!(kept.len(), 1, "{kept:?}");
        assert_eq!(kept[0].tool, WITHOUT_ISOLATION);
        s.answer(ApprovalDecision::Deny);
        for other in [RUN, terminal::START] {
            s.command(other, "touch five", true).await;
            assert!(made("five") && s.cards() == 4, "{tool} then {other}");
            std::fs::remove_file(s.folder.join("five")).unwrap();
        }
        let said = s.command(RUN, "git push origin work", true).await;
        assert!(said.contains("declined") && s.cards() == 5, "{said}");
        grants::revoke(config, &kept[0].id).unwrap();
        let said = s.command(tool, "touch six", true).await;
        assert!(said.contains("declined") && !made("six"), "{tool}: {said}");
    }
}

/// A yes to a folder's isolated commands is not one to work on this computer.
#[tokio::test]
async fn always_allowing_isolated_commands_does_not_cover_this_computer() {
    if !sandbox_here() {
        return;
    }
    for tool in [RUN, terminal::START] {
        let mut s = setup(Folder);
        s.asked.approval = ApprovalMode::Ask;
        s.answer(ApprovalDecision::Always);
        s.command(tool, "touch one", false).await;
        s.answer(ApprovalDecision::Deny);
        s.command(tool, "touch two", false).await;
        assert!(s.folder.join("two").exists() && s.cards() == 1, "{tool}");
        let said = s.command(tool, "touch three", true).await;
        assert!(said.contains("declined"), "{tool}: {said}");
        assert!(s.last_reason().contains(OUTSIDE_SANDBOX), "{tool}");
    }
}

/// Both ways to have a dev server the browser can open ask first: the setting, and a background
/// command that asks for a network.
#[tokio::test]
async fn a_dev_server_for_the_browser_asks_and_runs_on_this_computer() {
    let start = json!({ "command": "sh probe.sh", "network": true });
    let s = setup(Folder);
    assert!(s
        .turn(terminal::START, start, false)
        .await
        .contains("declined"));
    let s = setup(Folder);
    let mut settings = crate::chat::code::load_settings(s.host.dir.path());
    settings.background = TaskBackground::Computer;
    crate::chat::code::save_settings(s.host.dir.path(), settings).unwrap();
    s.answer(ApprovalDecision::Once);
    assert_eq!(s.probe(false, terminal::START).await, computer());
    assert!(s.cards() == 1 && s.last_reason().contains(OUTSIDE_SANDBOX));
}

/// The repository of a Code folder can be read by an isolated command. A commit says how to make
/// it, and is made on this computer once allowed.
#[tokio::test]
async fn git_reads_in_isolation_and_commits_on_this_computer() {
    if !sandbox_here() {
        return;
    }
    let s = setup(Folder);
    std::fs::write(s.folder.join("a.txt"), "b\n").unwrap();
    let said = s.command(
        RUN,
        "git status --short && git log --oneline && git diff --stat",
        false,
    );
    let said = said.await;
    assert!(said.contains("M a.txt") && said.contains("first"), "{said}");
    // On this computer Git runs what its settings name, so even reading asks there.
    let said = s.command(RUN, "git status --short", true).await;
    assert!(said.contains("declined") && s.cards() == 1, "{said}");
    let commit = "git -c user.name=t -c user.email=t@t commit -qam second";
    let said = s.command(RUN, commit, false).await;
    assert!(said.contains(ON_COMPUTER) && s.cards() == 1, "{said}");
    assert_eq!(git(&s.folder, &["log", "-1", "--format=%s"]), "first");
    s.answer(ApprovalDecision::Once);
    s.command(RUN, commit, true).await;
    assert_eq!(git(&s.folder, &["log", "-1", "--format=%s"]), "second");
}

/// A disposable container is the isolation of all its commands, which work directly in it.
#[tokio::test]
async fn a_container_run_works_directly_in_its_container() {
    let mut s = setup(Folder);
    s.asked.unwatched = Some(Unwatched::Container);
    s.answer(ApprovalDecision::Once);
    for tool in [RUN, sandbox::RUN_CODE] {
        assert!(s.probe(false, tool).await.contains("reads=yes"), "{tool}");
    }
}

mod allowed_tests;
mod commands;
mod pushes_tests;
mod reading_tests;
