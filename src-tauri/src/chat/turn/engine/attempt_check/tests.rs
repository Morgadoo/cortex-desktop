//! Whole turns of a code task whose project names a check: when it runs, through which gates,
//! what is recorded, and what the person sees and can stop meanwhile. The Shell connector is a
//! stand-in that counts the runs; `real_tests.rs` uses the real one.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use rig_core::test_utils::{MockCompletionModel, MockStreamEvent};
use serde_json::json;

use super::super::turn_tests::{calls, request, says};
use super::super::verification::checked;
use super::*;
use crate::chat::host::testing::TestHost;
use crate::tools::auth::{AuthMechanism, Readiness};
use crate::tools::connector_state::ToolPolicy;
use crate::tools::error::ToolError;
use crate::tools::registry::{ApprovalDecision, Connector, ConnectorDescriptor, ToolDefinition};
use crate::tools::session_scope::SessionScope;

const MODEL: &str = "mock/main";
const COMMAND: &str = "npm test";

const FILES: &[(&str, &str)] = &[
    ("a.js", "1\n"),
    ("a.test.js", "strict\n"),
    ("cortex.json", r#"{"test":"npm test"}"#),
];

/// What the stand-in answers to one run of the check.
enum Answer {
    Exit(i64),

    /// Writes this file while it runs, and passes.
    Writes(&'static str),
    /// Runs until it is stopped.
    Hangs,
}

/// `write <path> <text>` writes in the worktree, as the model's own commands do here; the
/// check takes the next answer.
#[derive(Clone)]
struct Shell {
    tree: PathBuf,
    answers: Arc<Mutex<VecDeque<Answer>>>,
    checks: Arc<Mutex<Vec<Value>>>,
}

#[async_trait::async_trait]
impl Connector for Shell {
    fn id(&self) -> &str {
        "bash"
    }
    fn descriptor(&self) -> ConnectorDescriptor {
        ConnectorDescriptor {
            id: "bash".into(),
            display_name: "Shell".into(),
            description: None,
            version: "1".into(),
            icon: None,
            auth: AuthMechanism::None,
        }
    }
    fn tools(&self) -> Vec<ToolDefinition> {
        vec![ToolDefinition {
            read_only: Some(false),
            open_world: None,
            policy: ToolPolicy::Ask,
            name: "run".into(),
            title: None,
            description: "Run a command".into(),
            input_schema: json!({ "type": "object", "properties": { "command": { "type": "string" } } }),
            ui: None,
        }]
    }
    fn readiness(&self) -> Readiness {
        Readiness::Ready
    }
    fn on_in(&self, _: &SessionScope) -> bool {
        true
    }
    async fn invoke(&self, _: &str, input: Value) -> Result<Value, ToolError> {
        let exit = |code: i64| json!({ "exit_code": code, "stdout": "12 tests\n", "stderr": "" });
        let command = input["command"].as_str().unwrap_or_default();
        if let Some(rest) = command.strip_prefix("write ") {
            let (path, text) = rest.split_once(' ').unwrap();
            std::fs::write(self.tree.join(path), text).unwrap();
            return Ok(exit(0));
        }
        self.checks.lock().unwrap().push(input);
        let answer = self.answers.lock().unwrap().pop_front();
        match answer.expect("an answer for this run") {
            Answer::Exit(code) => Ok(exit(code)),

            Answer::Writes(path) => {
                std::fs::write(self.tree.join(path), "x").unwrap();
                Ok(exit(0))
            }
            Answer::Hangs => std::future::pending().await,
        }
    }
}

/// A code task whose `cortex.json` names [`COMMAND`], with a scripted model and [`Shell`].
struct Fixture {
    host: Arc<TestHost>,
    task: CodeTask,
    shell: Shell,
    _base: tempfile::TempDir,
}

impl Fixture {
    /// `None` where git, or a sandbox to isolate the check in, is missing.
    fn new(answers: Vec<Answer>) -> Option<Self> {
        Self::with_files(FILES, answers)
    }

    fn with_files(files: &[(&str, &str)], answers: Vec<Answer>) -> Option<Self> {
        if !bash::sandbox_available() {
            eprintln!("skipped: nothing here isolates commands");
            return None;
        }
        Self::anywhere(files, answers)
    }

    fn anywhere(files: &[(&str, &str)], answers: Vec<Answer>) -> Option<Self> {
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
        for (path, text) in files {
            let path = repo.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        assert!(git(&repo, &["add", "."]) && git(&repo, &["commit", "-qm", "first"]));
        let mut host = TestHost::new();
        *host.answer.get_mut().unwrap() = ApprovalDecision::Always;
        let config = host.dir.path().to_path_buf();
        let approved = vec![repo.clone().into()];
        host.code_folders.get_mut().unwrap().clone_from(&approved);
        let picked = code::PickedFolders::default();
        let added = code::add_repo(&config, &approved, &picked, repo.to_str().unwrap()).unwrap();
        let trees = base.path().join("worktrees");
        let task = code::create_task(&config, &trees, &approved, &added.id, "Fix it").unwrap();
        let shell = Shell {
            tree: PathBuf::from(&task.worktree),
            answers: Arc::new(Mutex::new(answers.into())),
            checks: Arc::default(),
        };
        host.registry.register(shell.clone());
        Some(Self {
            host: Arc::new(host),
            task,
            shell,
            _base: base,
        })
    }

    fn model(&self, turns: Vec<Vec<MockStreamEvent>>) -> MockCompletionModel {
        let model = MockCompletionModel::from_stream_turns(turns);
        self.host.model(MODEL, model.clone().erase());
        model
    }

    fn request(&self, mode: ApprovalMode) -> TurnRequest {
        let mut asked = request("Fix it", mode);
        asked.conversation_id = self.task.conversations[0].clone();
        asked.workdir = Some(self.task.worktree.clone());
        asked
    }

    async fn run_with(&self, asked: &TurnRequest) -> Finish {
        let cancel = self.host.state.begin(&asked.conversation_id).unwrap();
        let host: Arc<dyn Host> = self.host.clone();
        let end = verification::assessed_turn(&host, asked, cancel).await;
        self.host.state.finish(&asked.conversation_id);
        end.unwrap()
    }

    /// Continues the chat, from a limit's stop when there is one.
    async fn resume(&self, mode: ApprovalMode) -> Finish {
        let dir = self.host.dir.path();
        let mut chat = store::load_conversation(dir, &self.task.conversations[0]).unwrap();
        if chat.messages.is_empty() {
            chat.messages.push(Message::user("Fix it"));
            store::save_conversation(dir, &chat).unwrap();
        }
        let mut asked = self.request(mode);
        asked.text = String::new();
        asked.resume = true;
        asked.stop_key = limits::stop_key(&chat);
        self.run_with(&asked).await
    }

    async fn run(&self) -> Finish {
        self.run_with(&self.request(ApprovalMode::Auto)).await
    }

    /// The task's result, as saved.
    fn check(&self) -> Option<AttemptCheck> {
        code::load_task(self.host.dir.path(), &self.task.id)
            .unwrap()
            .check
    }

    fn outcome(&self) -> Option<CheckOutcome> {
        self.check().map(|check| check.outcome)
    }

    /// How many times the check's command reached the connector.
    fn checks(&self) -> usize {
        self.shell.checks.lock().unwrap().len()
    }

    /// How many cards asked for the check's command.
    fn cards(&self) -> usize {
        let cards = self.host.cards.lock().unwrap();
        cards.iter().filter(|c| c["command"] == COMMAND).count()
    }

    fn output(&self, check: &AttemptCheck) -> Option<PathBuf> {
        let id = check.output.as_deref()?;
        tool_output::tool_output_path(self.host.dir.path(), &check.conversation_id, id)
            .filter(|path| path.is_file())
    }
}

fn edits(path: &str, text: &str) -> Vec<MockStreamEvent> {
    calls(
        "bash__run",
        json!({ "command": format!("write {path} {text}") }),
    )
}

const DONE: &str = "I changed the parser and it now reads both forms.";

/// One edit, then the answer.
fn work() -> Vec<Vec<MockStreamEvent>> {
    vec![edits("a.js", "2"), says(DONE)]
}

#[tokio::test]
async fn work_that_changed_source_is_checked_once_and_the_result_is_complete() {
    let Some(f) = Fixture::new(vec![Answer::Exit(0)]) else {
        return;
    };
    f.model(work());
    f.run().await;
    let check = f.check().expect("a result");
    assert_eq!(
        (check.outcome, check.exit_code),
        (CheckOutcome::Passed, Some(0))
    );
    assert_eq!(check.command, COMMAND);
    assert!(!check.corrected && check.judging.is_empty());
    assert_eq!(check.conversation_id, f.task.conversations[0]);
    assert_eq!(
        check.tree,
        code::capture(Path::new(&f.task.worktree)).unwrap()
    );
    let kept = crate::chat::at_rest::read_to_string(f.output(&check).unwrap()).unwrap();
    assert!(kept.contains("12 tests"), "{kept}");
    // The same call as the model's own: isolated or refused, and in the activity log.
    let asked = f.shell.checks.lock().unwrap().clone();
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0][bash::ISOLATED_ONLY], true);
    assert_eq!(asked[0]["timeout"], 600_000);
    let logged = crate::chat::audit::entries(f.host.dir.path(), None);
    let entry = logged
        .iter()
        .find(|e| e.arguments.contains(COMMAND))
        .unwrap();
    assert_eq!(entry.run.as_deref(), Some(check.run.as_str()));
}

#[tokio::test]
async fn an_answer_that_changed_nothing_is_not_checked() {
    let Some(f) = Fixture::new(vec![]) else {
        return;
    };
    f.model(vec![says("No change is needed: the entry point is main.")]);
    f.run().await;
    f.model(vec![edits("NOTES.md", "x"), says("I wrote the notes.")]);
    f.run().await;
    assert_eq!((f.checks(), f.check()), (0, None));
}

#[tokio::test]
async fn running_the_tests_is_checked_and_a_pass_is_not_repeated() {
    let ask = || calls("bash__run", json!({ "command": COMMAND }));
    let Some(f) = Fixture::new(vec![Answer::Exit(0), Answer::Exit(0), Answer::Exit(0)]) else {
        return;
    };
    // "Run checks": the model runs them, and so does the app.
    f.model(vec![ask(), says("The tests pass, no change is needed.")]);
    f.run().await;
    assert_eq!(f.checks(), 2);
    let first = f.check().unwrap();
    f.model(vec![
        ask(),
        says("The tests still pass, no change is needed."),
    ]);
    f.run().await;
    assert_eq!(f.checks(), 3, "the model's run only");
    assert_eq!(f.check(), Some(first));
}

#[tokio::test]
async fn work_a_limit_stopped_is_checked_when_it_is_continued() {
    let Some(f) = Fixture::new(vec![Answer::Exit(0)]) else {
        return;
    };
    // The last step ends the turn: nothing is checked.
    f.model(work());
    let mut asked = f.request(ApprovalMode::Auto);
    asked.max_steps = Some(2);
    f.run_with(&asked).await;
    assert_eq!(f.checks(), 0);
    f.model(vec![says("The work was already complete.")]);
    f.resume(ApprovalMode::Auto).await;
    assert_eq!((f.checks(), f.outcome()), (1, Some(CheckOutcome::Passed)));
}

#[tokio::test]
async fn the_tasks_one_yes_covers_the_check_and_a_no_is_a_result() {
    let Some(f) = Fixture::new(vec![Answer::Exit(0)]) else {
        return;
    };
    f.model(work());
    *f.host.answer.lock().unwrap() = ApprovalDecision::Once;
    f.run_with(&f.request(ApprovalMode::Ask)).await;
    let asked = f.host.approvals.lock().unwrap().len();
    assert_eq!((asked, f.cards()), (1, 0), "asked for the edit only");
    assert_eq!(f.outcome(), Some(CheckOutcome::Passed));

    // Not given: the app does not ask for its own check, nothing runs, and that is the result.
    let Some(f) = Fixture::new(vec![]) else {
        return;
    };
    f.model(vec![says(DONE)]);
    std::fs::write(f.shell.tree.join("a.js"), "2").unwrap();
    *f.host.answer.lock().unwrap() = ApprovalDecision::Deny;
    f.resume(ApprovalMode::Ask).await;
    assert_eq!((f.cards(), f.checks()), (0, 0));
    assert_eq!(f.outcome(), Some(CheckOutcome::NotAllowed));
}

#[tokio::test]
async fn without_a_sandbox_nothing_runs_and_nobody_is_asked() {
    let Some(f) = Fixture::anywhere(FILES, vec![]) else {
        return;
    };
    crate::chat::sandbox::unsandboxed_for_test()
        .lock()
        .unwrap()
        .push(f.host.dir.path().to_path_buf());
    f.model(work());
    f.run().await;
    assert_eq!((f.cards(), f.checks()), (0, 0));
    let check = f.check().unwrap();
    assert_eq!(check.outcome, CheckOutcome::NoSandbox);
    assert_eq!((check.output, check.exit_code), (None, None));
}

#[tokio::test]
async fn a_run_that_may_not_make_changes_does_not_check() {
    let Some(f) = Fixture::new(vec![]) else {
        return;
    };
    // The files changed before; the routine only continues, and may run nothing.
    std::fs::write(f.shell.tree.join("a.js"), "2").unwrap();
    f.model(vec![says(DONE)]);
    f.resume(ApprovalMode::Unattended).await;
    assert_eq!((f.checks(), f.cards()), (0, 0));
    assert_eq!(f.outcome(), Some(CheckOutcome::NotAllowed));
}

#[cfg(unix)]
#[tokio::test]
async fn a_hook_can_refuse_the_check() {
    let Some(f) = Fixture::new(vec![]) else {
        return;
    };
    let hook = json!([{
        "id": "h", "event": "before_tool", "matcher": "bash__run", "enabled": true,
        "command": "if grep -q 'npm test'; then echo no >&2; exit 2; fi",
    }]);
    let hooks: Vec<crate::chat::hooks::Hook> = serde_json::from_value(hook).unwrap();
    crate::chat::hooks::save(f.host.dir.path(), &hooks).unwrap();
    f.model(work());
    f.run().await;
    assert_eq!((f.checks(), f.cards()), (0, 0));
    assert_eq!(f.outcome(), Some(CheckOutcome::NotAllowed));
}

#[test]
fn every_way_a_run_ends_is_told_apart() {
    use CheckOutcome::*;
    let report = |code: i64, isolation: &str| {
        let text = json!({ "exit_code": code, "stdout": "", "stderr": "", "isolation": isolation });
        read(&tools::Outcome::ok(text.to_string()))
    };
    assert_eq!(report(0, "bubblewrap"), (Passed, Some(0)));
    assert_eq!(report(1, "bubblewrap"), (Failed, Some(1)));
    assert_eq!(report(101, "bubblewrap"), (Failed, Some(101)));
    assert_eq!(report(126, "bubblewrap"), (NotFound, Some(126)));
    assert_eq!(report(127, "container"), (NotFound, Some(127)));
    assert_eq!(report(125, "container"), (Error, Some(125)));
    assert_eq!(report(125, "bubblewrap"), (Failed, Some(125)));
    let killed = tools::Outcome::ok(r#"{"exit_code":null}"#.to_string());
    assert_eq!(read(&killed), (Error, None));
    let noted = "{\"exit_code\":0}\n\n[From the user's hooks]\nformatted".to_string();
    assert_eq!(read(&tools::Outcome::ok(noted)), (Passed, Some(0)));
    let failed = |error: ToolError| read(&tools::Outcome::err(error.to_ipc_string())).0;
    let ran = |text: &str| failed(ToolError::ExecutionFailed(text.into()));
    assert_eq!(
        ran("command timed out after 600000ms and was stopped."),
        TimedOut
    );
    assert_eq!(ran("no such file"), Error);
    assert_eq!(
        failed(ToolError::AccessDenied("elsewhere".into())),
        NotAllowed
    );
    assert_eq!(
        read(&tools::Outcome::err("A hook blocked this call: no")).0,
        NotAllowed
    );
}

#[tokio::test]
async fn a_result_over_moving_files_does_not_count_but_a_report_is_fine() {
    for (path, expected) in [
        ("a.js", CheckOutcome::FilesMoved),
        ("b.js", CheckOutcome::FilesMoved),
        ("report.xml", CheckOutcome::Passed),
    ] {
        let Some(f) = Fixture::new(vec![Answer::Writes(path)]) else {
            return;
        };
        f.model(work());
        f.run().await;
        assert_eq!(f.outcome(), Some(expected), "{path}");
    }
}

#[tokio::test]
async fn a_new_result_deletes_the_output_it_replaces() {
    let Some(f) = Fixture::new(vec![Answer::Exit(0), Answer::Exit(0)]) else {
        return;
    };
    f.model(work());
    f.run().await;
    let first = f.check().unwrap();
    assert!(f.output(&first).is_some());
    f.model(vec![edits("a.js", "3"), says(DONE)]);
    f.run().await;
    assert!(f.output(&first).is_none());
    assert!(f.output(&f.check().unwrap()).is_some());
}

/// Runs a turn whose first check hangs, and does `then` once it runs.
async fn while_checking(f: &Fixture, then: impl FnOnce()) -> Finish {
    let meanwhile = async {
        while f.checks() == 0 {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        then();
    };
    tokio::join!(f.run(), meanwhile).0
}

/// The events of the check as the page gets them, after the answer.
fn seen(f: &Fixture) -> Vec<String> {
    let events = f.host.events();
    let answered = events
        .iter()
        .rposition(|e| matches!(e, ChatEvent::Text { .. }))
        .unwrap();
    let kinds = events[answered..].iter().filter_map(|e| match e {
        ChatEvent::Notice { text, .. } => Some(format!("notice: {text}")),
        ChatEvent::ToolStart { arguments, .. } => Some(format!("start: {}", arguments["command"])),
        ChatEvent::ToolEnd { is_error, .. } => Some(format!("end: {is_error}")),
        _ => None,
    });
    kinds.collect()
}

const WAIT: &str = "notice: Running the project's tests to check this work. Stop ends them.";

#[tokio::test]
async fn the_person_sees_the_wait_and_the_chat_does_not_keep_it() {
    let Some(f) = Fixture::new(vec![Answer::Exit(0)]) else {
        return;
    };
    f.model(work());
    f.run().await;
    assert_eq!(seen(&f), [WAIT, "start: \"npm test\"", "end: false"]);
    let chat = store::load_conversation(f.host.dir.path(), &f.task.conversations[0]).unwrap();
    assert!(chat
        .notices
        .iter()
        .all(|(_, text)| !text.contains("Running")));
    assert_eq!(context::message_text(chat.messages.last().unwrap()), DONE);
}

#[tokio::test]
async fn stop_ends_a_running_check_and_keeps_the_answer() {
    let Some(f) = Fixture::new(vec![Answer::Hangs]) else {
        return;
    };
    f.model(work());
    let id = &f.task.conversations[0];
    let last = || {
        let chat = store::load_conversation(f.host.dir.path(), id).unwrap();
        context::message_text(chat.messages.last().unwrap())
    };
    let end = while_checking(&f, || {
        assert_eq!(last(), DONE, "the answer is saved before the tests start");
        assert!(f.host.state.cancel(id));
    });
    assert_eq!(end.await, Finish::Cancelled);
    assert_eq!((f.checks(), f.check(), last()), (1, None, DONE.to_string()));
    assert_eq!(seen(&f).last().unwrap(), "end: true");
}

#[tokio::test]
async fn a_message_stops_the_check_which_runs_again_after_the_next_answer() {
    let Some(f) = Fixture::new(vec![Answer::Hangs, Answer::Exit(0)]) else {
        return;
    };
    let mut turns = work();
    turns.push(says("The title is updated too."));
    let model = f.model(turns);
    while_checking(&f, || {
        assert!(f
            .host
            .state
            .steer(&f.task.conversations[0], "Also the title".into(), true));
    })
    .await;
    assert_eq!((f.checks(), f.outcome()), (2, Some(CheckOutcome::Passed)));
    let last = serde_json::to_string(&model.requests().last().unwrap().chat_history).unwrap();
    assert!(last.contains("Also the title"), "{last}");
}

mod real_tests;
mod verdict_tests;
