//! What a chat's requests change in its own folder can be put back (change
//! `code-folder-restore-point`): through real turns, with the app's own file tool and Shell.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use rig_core::test_utils::MockCompletionModel;
use serde_json::json;

use super::policy_tests::{code_task, repository};
use super::turn_tests::{calls, request, run, says, tool_ends};
use super::*;
use crate::chat::folder_points::{self, FolderPick};
use crate::chat::host::testing::TestHost;
use crate::tools::allowed_folder::AllowedFolder;
use crate::tools::connectors::bash::BashConnector;
use crate::tools::connectors::FilesystemConnector;

/// A chat whose person allows every card, in a folder of its own.
struct Chat {
    host: Arc<TestHost>,
    folder: PathBuf,
}

fn chat(base: &Path) -> Option<Chat> {
    let host = Arc::new(TestHost::new());
    *host.answer.lock().unwrap() = crate::tools::registry::ApprovalDecision::Once;
    let folder = repository(&host, base)?;
    host.registry
        .register(BashConnector::for_tests(host.dir.path(), base));
    host.registry
        .register(FilesystemConnector::new(Vec::new(), true));
    Some(Chat { host, folder })
}

impl Chat {
    async fn turn(&self, name: &str, input: Value) {
        self.turn_in("chat-1", &self.folder, name, input).await;
    }

    async fn turn_in(&self, chat: &str, folder: &Path, name: &str, input: Value) {
        let turns = vec![calls(name, input), says("Done."), says("Nothing more.")];
        let model = MockCompletionModel::from_stream_turns(turns).erase();
        self.host.model("mock/main", model);
        let mut asked = request("Work here", ApprovalMode::Auto);
        asked.conversation_id = chat.into();
        asked.workdir = Some(folder.to_string_lossy().into_owned());
        run(&self.host, &asked).await.unwrap();
        let (text, failed) = tool_ends(&self.host).pop().unwrap();
        assert!(!failed, "{name}: {text}");
    }

    async fn sh(&self, command: &str) {
        self.turn("bash__run", json!({ "command": command })).await;
    }

    /// Whether anything was ever saved.
    fn has_points(&self) -> bool {
        self.host.dir.path().join("chat/restore-points").exists()
    }

    /// Goes back to before record `before`, at every path that is sure.
    fn back(&self, before: u32) -> usize {
        let dir = self.host.dir.path();
        let folder = AllowedFolder::from(self.folder.clone());
        let plan = folder_points::plan_for(dir, &folder, "chat-1", before).unwrap();
        let sure = plan.lines.into_iter().filter(|line| line.doubt.is_none());
        let picked: Vec<_> = sure
            .map(|line| FolderPick {
                path: line.path,
                seen: line.seen,
            })
            .collect();
        let settings = Default::default();
        folder_points::go_back(dir, &folder, "chat-1", before, &picked, &settings)
            .unwrap()
            .paths
    }

    fn text(&self, name: &str) -> Option<String> {
        std::fs::read_to_string(self.folder.join(name)).ok()
    }
}

#[tokio::test]
async fn what_the_file_tool_changed_goes_back() {
    let base = tempfile::tempdir().unwrap();
    let Some(chat) = chat(base.path()) else {
        return;
    };
    let write = |name: &str| json!({ "path": chat.folder.join(name), "content": "new" });
    chat.turn("filesystem__fs_write", write("a.txt")).await;
    chat.turn("filesystem__fs_write", write("made/b.txt")).await;
    let edit = json!({
        "path": chat.folder.join("a.txt"), "old_string": "new", "new_string": "newer",
    });
    chat.turn("filesystem__fs_edit", edit).await;
    assert_eq!(chat.text("a.txt").unwrap(), "newer");
    assert!(chat.back(1) > 0);
    assert_eq!(chat.text("a.txt").unwrap(), "a\n");
    assert!(!chat.folder.join("made").exists());
}

#[tokio::test]
async fn what_a_command_changed_goes_back() {
    let base = tempfile::tempdir().unwrap();
    let Some(chat) = chat(base.path()) else {
        return;
    };
    chat.sh("echo changed > a.txt && echo made > b.txt").await;
    assert_eq!(chat.text("a.txt").unwrap(), "changed\n");
    assert!(chat.back(1) > 0);
    assert_eq!(chat.text("a.txt").unwrap(), "a\n");
    assert!(chat.text("b.txt").is_none());
}

/// Left running, it is saved before as well.
#[tokio::test]
async fn a_command_left_running_is_saved_before() {
    let base = tempfile::tempdir().unwrap();
    let Some(chat) = chat(base.path()) else {
        return;
    };
    let command = json!({ "command": "echo changed > a.txt" });
    chat.turn(terminal::START, command).await;
    assert_eq!(chat.text("a.txt").unwrap(), "changed\n");
    assert!(chat.back(1) > 0);
    assert_eq!(chat.text("a.txt").unwrap(), "a\n");
}

/// Neither a request that only reads nor a code task, which has points of its own, saves here.
#[tokio::test]
async fn reading_saves_nothing_and_nor_does_a_code_task() {
    let base = tempfile::tempdir().unwrap();
    let Some(chat) = chat(base.path()) else {
        return;
    };
    chat.sh("cat a.txt").await;
    let read = json!({ "path": chat.folder.join("a.txt") });
    chat.turn("filesystem__fs_read", read).await;
    assert!(!chat.has_points());
    let (id, tree) = code_task(&chat.host, base.path(), &chat.folder);
    let write = json!({ "path": tree.join("a.txt"), "content": "new" });
    chat.turn_in(&id, &tree, "filesystem__fs_write", write)
        .await;
    assert_eq!(std::fs::read_to_string(tree.join("a.txt")).unwrap(), "new");
    assert!(!chat.has_points());
}

/// The points go with their chat, and the other chats keep theirs.
#[tokio::test]
async fn a_deleted_chats_points_go_with_it() {
    let base = tempfile::tempdir().unwrap();
    let Some(chat) = chat(base.path()) else {
        return;
    };
    let dir = chat.host.dir.path();
    chat.sh("echo 1 > a.txt").await;
    let command = json!({ "command": "echo 2 > a.txt" });
    chat.turn_in("chat-2", &chat.folder, "bash__run", command)
        .await;
    folder_points::remove_chat(dir, "chat-2");
    store::delete_conversation(dir, "chat-2").unwrap();
    folder_points::sweep(dir, &|id| store::is_gone(dir, id));
    assert!(chat.has_points());
    let folder = AllowedFolder::from(chat.folder.clone());
    let lines = |id| {
        let plan = folder_points::plan_for(dir, &folder, id, 1);
        plan.unwrap().lines.len()
    };
    assert_eq!(lines("chat-2"), 0);
    assert!(lines("chat-1") > 0);
    // One deleted while nobody told: the next start removes them.
    store::delete_conversation(dir, "chat-1").unwrap();
    folder_points::sweep(dir, &|id| store::is_gone(dir, id));
    assert_eq!(lines("chat-1"), 0);
}

/// Whether isolated commands run here; without them the chat's one question still comes.
fn isolates(chat: &Chat) -> bool {
    let found = crate::tools::connectors::bash::Backends::detect_for(chat.host.dir.path()).any();
    if !found {
        eprintln!("not checked here: no sandbox runs on this computer");
    }
    found
}

/// A delete by name runs without a card once the folder is saved, and it goes back.
#[tokio::test]
async fn a_saved_folder_lets_a_delete_run_without_a_card() {
    let base = tempfile::tempdir().unwrap();
    let Some(chat) = chat(base.path()).filter(isolates) else {
        return;
    };
    chat.sh("rm a.txt").await;
    assert_eq!(chat.host.cards.lock().unwrap().len(), 0);
    assert!(chat.text("a.txt").is_none());
    assert!(chat.back(1) > 0);
    assert_eq!(chat.text("a.txt").unwrap(), "a\n");
    // A pattern names no file, so what it deletes is not known before.
    chat.sh("rm a.*").await;
    assert_eq!(chat.host.cards.lock().unwrap().len(), 1);
}

/// One file over the limit: there is no picture, so a delete asks and says why. Other commands
/// follow the Code folder's rules, and so does the file tool with what it can save.
#[tokio::test]
async fn without_a_picture_a_delete_asks_and_says_why() {
    let base = tempfile::tempdir().unwrap();
    let Some(chat) = chat(base.path()).filter(isolates) else {
        return;
    };
    let big = std::fs::File::create(chat.folder.join("big.bin")).unwrap();
    big.set_len(257 * 1024 * 1024).unwrap();
    let cards = || chat.host.cards.lock().unwrap().len();
    chat.sh("echo b > b.txt").await;
    let write = |name: &str| json!({ "path": chat.folder.join(name), "content": "new" });
    chat.turn("filesystem__fs_write", write("a.txt")).await;
    assert_eq!(cards(), 0);
    chat.sh("rm a.txt").await;
    assert_eq!(cards(), 1);
    // The file tool asks only about the file that it cannot save.
    chat.turn("filesystem__fs_write", write("big.bin")).await;
    assert_eq!(cards(), 2);
    let shown = serde_json::to_string(&*chat.host.shown.lock().unwrap()).unwrap();
    for why in [
        "the folder is too big for a restore point",
        "the file is too big for a restore point",
    ] {
        assert!(shown.contains(why), "{why}: {shown}");
    }
}
