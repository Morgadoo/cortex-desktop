//! Deletes of a code task in Automatic (change `automatic-scope`): they run without a card only
//! where the restore point this turn saved can put them back.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use rig_core::test_utils::MockCompletionModel;
use serde_json::json;

use super::policy_tests::{code_task, repository};
use super::turn_tests::{calls, request, run, says, tool_ends};
use super::*;
use crate::chat::host::testing::TestHost;
use crate::tools::connectors::bash::{sandbox_available, BashConnector};
use crate::tools::registry::ApprovalDecision;

struct Task {
    host: Arc<TestHost>,
    repo: PathBuf,
    chat: String,
    tree: PathBuf,
}

/// A task whose person declines every card; `None` where no sandbox runs.
fn task(base: &Path) -> Option<Task> {
    if !sandbox_available() || sandbox::bubblewrap().is_none() {
        eprintln!("not checked here: a task's deletes need bubblewrap");
        return None;
    }
    let host = Arc::new(TestHost::new());
    let repo = repository(&host, base)?;
    let (chat, tree) = code_task(&host, base, &repo);
    host.registry
        .register(BashConnector::for_tests(host.dir.path(), base));
    *host.answer.lock().unwrap() = ApprovalDecision::Deny;
    Some(Task {
        host,
        repo,
        chat,
        tree,
    })
}

impl Task {
    /// One turn in Automatic that makes `call`; what came back.
    async fn turn(&self, name: &str, input: Value) -> (String, bool) {
        let turns = vec![calls(name, input), says("Done."), says("Nothing more.")];
        let model = MockCompletionModel::from_stream_turns(turns).erase();
        self.host.model("mock/main", model);
        let mut asked = request("Tidy up", ApprovalMode::Auto);
        asked.conversation_id = self.chat.clone();
        asked.workdir = Some(self.tree.to_string_lossy().into_owned());
        run(&self.host, &asked).await.unwrap();
        tool_ends(&self.host).pop().unwrap()
    }

    async fn sh(&self, command: &str) -> (String, bool) {
        self.turn("bash__run", json!({ "command": command })).await
    }

    fn cards(&self) -> usize {
        self.host.approvals.lock().unwrap().len()
    }
}

#[tokio::test]
async fn a_delete_the_restore_point_can_undo_runs_and_comes_back() {
    let base = tempfile::tempdir().unwrap();
    let Some(task) = task(base.path()) else {
        return;
    };
    let file = task.tree.join("a.txt");
    let before = std::fs::read(&file).unwrap();
    // The first call of the turn may be code: it runs in the task's folder like a command.
    let code = json!({ "language": "bash", "code": "rm a.txt" });
    for (name, input) in [
        ("bash__run", json!({ "command": "rm a.txt" })),
        (sandbox::RUN_CODE, code),
    ] {
        let (text, failed) = task.turn(name, input).await;
        assert!(!failed, "{name}: {text}");
        assert_eq!(task.cards(), 0, "{name}");
        assert!(!file.exists(), "{name}");
        let dir = task.host.dir.path();
        let point = crate::chat::code::list_points(dir, &task.chat).unwrap()[0].n;
        crate::chat::code::go_back(dir, &task.chat, point).unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), before, "{name}");
    }
}

#[tokio::test]
async fn a_delete_nothing_can_undo_asks() {
    let base = tempfile::tempdir().unwrap();
    let Some(task) = task(base.path()) else {
        return;
    };
    for (i, command) in ["rm *.txt", "rm -rf .", "rm -rf .git"]
        .into_iter()
        .enumerate()
    {
        let (text, failed) = task.sh(command).await;
        assert!(failed && text.contains("declined"), "{command}: {text}");
        assert_eq!(task.cards(), i + 1, "{command}");
    }
    assert!(task.tree.join("a.txt").exists() && task.tree.join(".git").exists());
}

#[tokio::test]
async fn a_delete_asks_when_the_restore_point_was_not_saved() {
    let base = tempfile::tempdir().unwrap();
    let Some(task) = task(base.path()) else {
        return;
    };
    // A file where Git keeps the folder of the points' references.
    std::fs::write(task.repo.join(".git/refs/cortex"), "in the way\n").unwrap();
    let (text, failed) = task.sh("rm a.txt").await;
    assert!(failed && text.contains("declined"), "{text}");
    assert_eq!(task.cards(), 1);
    assert!(task.tree.join("a.txt").exists());
    // The chat says that this turn cannot be undone, once.
    let saved = store::load_conversation(task.host.dir.path(), &task.chat).unwrap();
    let notices = saved.notices.iter().map(|(_, said)| said);
    let said = notices.filter(|said| said.starts_with("This turn has no restore point"));
    assert_eq!(said.count(), 1, "{:?}", saved.notices);
    // Work that deletes nothing goes on.
    let (text, failed) = task.sh("echo b > b.txt").await;
    assert!(!failed, "{text}");
    assert_eq!(task.cards(), 1);
}
