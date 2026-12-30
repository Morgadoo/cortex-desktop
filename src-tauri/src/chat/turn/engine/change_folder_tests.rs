//! A chat changes files in a folder added to it only after the person's yes, for that chat and that
//! folder, until they take it back (change `code-folder-restore-point`, D9): through real turns.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use rig_core::test_utils::{MockCompletionModel, MockStreamEvent};
use serde_json::json;

use super::turn_tests::{calls, request, run, says, tool_ends};
use super::*;
use crate::chat::grants;
use crate::chat::host::testing::TestHost;
use crate::chat::script_tools::REQUEST_CAPABILITY;
use crate::tools::connectors::bash::BashConnector;
use crate::tools::connectors::FilesystemConnector;
use crate::tools::registry::ApprovalDecision;

struct Chat {
    host: Arc<TestHost>,
    folder: PathBuf,
}

/// The chat `chat-1`, to which the person added a folder with one file, and who answers `answer`.
fn chat(base: &Path, answer: ApprovalDecision) -> Chat {
    let folder = base.canonicalize().unwrap().join("notes");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("a.txt"), "a\n").unwrap();
    let host = Arc::new(TestHost::new());
    host.registry
        .register(BashConnector::for_tests(host.dir.path(), base));
    host.registry
        .register(FilesystemConnector::new(Vec::new(), false));
    *host.answer.lock().unwrap() = answer;
    let chat = Chat { host, folder };
    chat.add_to("chat-1");
    chat
}

impl Chat {
    fn add_to(&self, id: &str) {
        let mut chat = Conversation::new(id.into(), None, None);
        chat.folders = vec![self.folder.to_str().unwrap().into()];
        store::save_conversation(self.host.dir.path(), &chat).unwrap();
    }

    fn asks(&self) -> Vec<MockStreamEvent> {
        self.asks_for(&self.folder)
    }

    fn asks_for(&self, folder: &Path) -> Vec<MockStreamEvent> {
        let input = json!({ "folder": folder, "reason": "To tidy the notes." });
        calls(REQUEST_CAPABILITY, input)
    }

    fn writes(&self, name: &str) -> Vec<MockStreamEvent> {
        let input = json!({ "path": self.folder.join(name), "content": "new" });
        calls("filesystem__fs_write", input)
    }

    /// One request of `id` whose model makes `steps`; what the calls gave.
    async fn turn(&self, id: &str, steps: Vec<Vec<MockStreamEvent>>) -> Vec<(String, bool)> {
        let before = tool_ends(&self.host).len();
        let ends = [says("Done."), says("Nothing more.")];
        let model = MockCompletionModel::from_stream_turns(steps.into_iter().chain(ends));
        self.host.model("mock/main", model.erase());
        let mut asked = request("Tidy my notes", ApprovalMode::Auto);
        asked.conversation_id = id.into();
        run(&self.host, &asked).await.unwrap();
        tool_ends(&self.host).split_off(before)
    }

    fn cards(&self) -> Vec<Value> {
        self.host.cards.lock().unwrap().clone()
    }

    fn has(&self, name: &str) -> bool {
        self.folder.join(name).exists()
    }
}

#[tokio::test]
async fn a_yes_counts_in_the_same_reply_and_in_the_next_ones() {
    let base = tempfile::tempdir().unwrap();
    let chat = chat(base.path(), ApprovalDecision::Once);
    let steps = vec![chat.writes("early.txt"), chat.asks(), chat.writes("b.txt")];
    let ends = chat.turn("chat-1", steps).await;
    assert!(ends[0].1, "read only until the yes: {ends:?}");
    assert!(!ends[1].1 && !ends[2].1, "{ends:?}");
    assert!(!chat.has("early.txt") && chat.has("b.txt"));
    let ends = chat.turn("chat-1", vec![chat.writes("c.txt")]).await;
    assert!(!ends[0].1 && chat.has("c.txt"), "{ends:?}");
    let cards = chat.cards();
    assert_eq!(cards.len(), 1, "{cards:?}");
    assert_eq!(cards[0]["changeFolder"], json!(chat.folder));
    assert_eq!(cards[0]["undoesCommands"], json!(true));
    // What it changed can be put back.
    let folder = chat.folder.clone().into();
    let points = crate::chat::folder_points::list(chat.host.dir.path(), &folder, "chat-1").unwrap();
    assert_eq!(points.len(), 2);
}

#[tokio::test]
async fn declined_or_with_nobody_there_it_stays_read_only() {
    for nobody in [false, true] {
        let base = tempfile::tempdir().unwrap();
        let answer = match nobody {
            true => ApprovalDecision::Once,
            false => ApprovalDecision::Deny,
        };
        let chat = chat(base.path(), answer);
        let order = std::sync::atomic::Ordering::SeqCst;
        chat.host.nobody.store(nobody, order);
        let steps = vec![chat.asks(), chat.writes("b.txt")];
        let ends = chat.turn("chat-1", steps).await;
        assert!(ends[0].1 && ends[1].1, "{nobody}: {ends:?}");
        assert!(!chat.has("b.txt"));
        assert!(grants::list(chat.host.dir.path()).is_empty());
    }
}

#[tokio::test]
async fn taken_back_during_a_reply_the_next_call_cannot_change_it() {
    let base = tempfile::tempdir().unwrap();
    let mut chat = chat(base.path(), ApprovalDecision::Once);
    Arc::get_mut(&mut chat.host).unwrap().on_emit = Some(|host, event| {
        let ChatEvent::ToolEnd { output, .. } = event else {
            return;
        };
        // Once the first file is written, which is after the yes.
        let dir = host.dir.path();
        if !output.starts_with("This chat may now") {
            for grant in grants::list(dir) {
                grants::revoke(dir, &grant.id).unwrap();
            }
        }
    });
    let steps = vec![chat.asks(), chat.writes("b.txt"), chat.writes("c.txt")];
    let ends = chat.turn("chat-1", steps).await;
    assert!(!ends[1].1 && ends[2].1, "{ends:?}");
    assert!(chat.has("b.txt") && !chat.has("c.txt"));
    // Nor in the next reply.
    let ends = chat.turn("chat-1", vec![chat.writes("d.txt")]).await;
    assert!(ends[0].1 && !chat.has("d.txt"), "{ends:?}");
}

#[tokio::test]
async fn the_yes_is_for_one_chat_and_one_folder() {
    let base = tempfile::tempdir().unwrap();
    let chat = chat(base.path(), ApprovalDecision::Once);
    chat.add_to("chat-2");
    chat.turn("chat-1", vec![chat.asks()]).await;
    let ends = chat.turn("chat-2", vec![chat.writes("b.txt")]).await;
    assert!(ends[0].1 && !chat.has("b.txt"), "{ends:?}");
    // Another folder that gets its name is not the one they allowed.
    std::fs::rename(&chat.folder, base.path().join("moved")).unwrap();
    std::fs::create_dir(&chat.folder).unwrap();
    if crate::tools::allowed_folder::Mark::of(&chat.folder).is_some() {
        let ends = chat.turn("chat-1", vec![chat.writes("b.txt")]).await;
        assert!(ends[0].1 && !chat.has("b.txt"), "{ends:?}");
    }
}

#[tokio::test]
async fn nobody_is_asked_about_a_folder_that_is_not_the_chats_or_is_too_wide() {
    let base = tempfile::tempdir().unwrap();
    let mut chat = chat(base.path(), ApprovalDecision::Once);
    let other = base.path().join("other");
    std::fs::create_dir(&other).unwrap();
    let ends = chat.turn("chat-1", vec![chat.asks_for(&other)]).await;
    assert!(ends[0].1, "{ends:?}");
    // Cortex's own data is in it.
    chat.folder = chat.host.dir.path().canonicalize().unwrap();
    chat.add_to("chat-1");
    let ends = chat.turn("chat-1", vec![chat.asks()]).await;
    assert!(ends[0].1, "{ends:?}");
    assert!(chat.cards().is_empty());
    assert!(grants::list(chat.host.dir.path()).is_empty());
}

#[tokio::test]
async fn its_commands_are_isolated_there_and_can_be_put_back() {
    if !sandbox::here_for_test() || !crate::tools::connectors::bash::sandbox_available() {
        return;
    }
    let base = tempfile::tempdir().unwrap();
    let chat = chat(base.path(), ApprovalDecision::Once);
    let command = |text: &str| calls("bash__run", json!({ "command": text }));
    let steps = vec![
        chat.asks(),
        command("echo changed > a.txt"),
        command("rm a.txt"),
    ];
    let ends = chat.turn("chat-1", steps).await;
    assert!(!ends[2].1 && !chat.has("a.txt"), "{ends:?}");
    assert_eq!(chat.cards().len(), 1, "{:?}", chat.cards());
    // One that names a place outside asks, and a yes does not let it out.
    let out = command("echo x > ../outside.txt");
    chat.turn("chat-1", vec![out]).await;
    assert_eq!(chat.cards().len(), 2);
    assert!(!base.path().join("outside.txt").exists());
}

/// "Never ask in approved folders" is about the folders approved for Code.
#[tokio::test]
async fn where_nothing_isolates_a_command_there_still_asks() {
    let base = tempfile::tempdir().unwrap();
    let chat = chat(base.path(), ApprovalDecision::Once);
    let dir = chat.host.dir.path();
    let without = || sandbox::unsandboxed_for_test().lock().unwrap();
    without().push(dir.to_path_buf());
    let mut code = crate::chat::code::load_settings(dir);
    code.without_isolation = crate::chat::code::WithoutIsolation::Never;
    crate::chat::code::save_settings(dir, code).unwrap();
    chat.turn("chat-1", vec![chat.asks()]).await;
    *chat.host.answer.lock().unwrap() = ApprovalDecision::Deny;
    let touch = calls("bash__run", json!({ "command": "touch ran.txt" }));
    let ends = chat.turn("chat-1", vec![touch]).await;
    assert!(ends[0].1 && !chat.has("ran.txt"), "{ends:?}");
    assert_eq!(chat.cards().len(), 2);
    // Its files need no other yes.
    let ends = chat.turn("chat-1", vec![chat.writes("b.txt")]).await;
    assert!(!ends[0].1 && chat.has("b.txt"), "{ends:?}");
}

#[tokio::test]
async fn the_card_says_when_commands_cannot_be_undone() {
    let base = tempfile::tempdir().unwrap();
    let chat = chat(base.path(), ApprovalDecision::Once);
    let big = std::fs::File::create(chat.folder.join("big.bin")).unwrap();
    big.set_len(257_000_000).unwrap();
    chat.turn("chat-1", vec![chat.asks()]).await;
    assert_eq!(chat.cards()[0]["undoesCommands"], json!(false));
}

/// Files are moved and deleted by the file tool in a folder too big to save, with the one card.
#[tokio::test]
async fn many_files_are_moved_and_deleted_after_one_card_and_come_back() {
    let base = tempfile::tempdir().unwrap();
    let chat = chat(base.path(), ApprovalDecision::Once);
    let big = std::fs::File::create(chat.folder.join("big.bin")).unwrap();
    big.set_len(257_000_000).unwrap();
    for i in 0..500 {
        std::fs::write(chat.folder.join(format!("{i}.txt")), format!("{i}")).unwrap();
    }
    let at = |name: String| chat.folder.join(name);
    let moves: Vec<_> = (0..500)
        .map(|i| json!({ "from": at(format!("{i}.txt")), "to": at(format!("done/{i}.md")) }))
        .chain([json!({ "from": at("big.bin".into()), "to": at("done/big.bin".into()) })])
        .collect();
    let steps = vec![
        chat.asks(),
        calls("filesystem__fs_move", json!({ "moves": moves })),
        calls(
            "filesystem__fs_delete",
            json!({ "paths": [at("a.txt".into()), at("done/7.md".into())] }),
        ),
    ];
    let ends = chat.turn("chat-1", steps).await;
    assert!(ends.iter().all(|(_, failed)| !failed), "{ends:?}");
    assert!(chat.has("done/8.md") && chat.has("done/big.bin") && !chat.has("8.txt"));
    assert!(!chat.has("a.txt") && !chat.has("done/7.md"));
    assert_eq!(chat.cards().len(), 1, "{:?}", chat.cards());
    let (dir, folder) = (chat.host.dir.path(), chat.folder.clone().into());
    let plan = crate::chat::folder_points::plan_for(dir, &folder, "chat-1", 1).unwrap();
    assert!(!plan.damaged && !plan.unseen);
    let picked: Vec<_> = plan
        .lines
        .into_iter()
        .map(|line| crate::chat::folder_points::FolderPick {
            path: line.path,
            seen: line.seen,
        })
        .collect();
    let settings = Default::default();
    crate::chat::folder_points::go_back(dir, &folder, "chat-1", 1, &picked, &settings).unwrap();
    assert!(chat.has("7.txt") && chat.has("8.txt") && chat.has("big.bin") && chat.has("a.txt"));
    assert!(!chat.has("done"));
}

#[tokio::test]
async fn deleting_a_file_that_cannot_be_saved_asks_and_says_why() {
    let base = tempfile::tempdir().unwrap();
    let chat = chat(base.path(), ApprovalDecision::Once);
    let big = std::fs::File::create(chat.folder.join("big.bin")).unwrap();
    big.set_len(257_000_000).unwrap();
    chat.turn("chat-1", vec![chat.asks()]).await;
    *chat.host.answer.lock().unwrap() = ApprovalDecision::Deny;
    let paths = json!({ "paths": [chat.folder.join("a.txt"), chat.folder.join("big.bin")] });
    let ends = chat
        .turn("chat-1", vec![calls("filesystem__fs_delete", paths)])
        .await;
    assert!(
        ends[0].1 && chat.has("a.txt") && chat.has("big.bin"),
        "{ends:?}"
    );
    assert_eq!(chat.cards().len(), 2);
    let reasons = chat.host.reasons.lock().unwrap().clone();
    assert!(
        reasons
            .last()
            .unwrap()
            .contains("too big for a restore point"),
        "{reasons:?}"
    );
}
