//! What a yes to a card about space lets go on.

use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::json;

use super::super::test_calls::execute_with;
use super::super::ChatTool;
use super::*;
use crate::chat::host::testing::TestHost;
use crate::chat::models::decisor::Decisor;
use crate::chat::store::{save_conversation, Conversation};
use crate::chat::turn::scope::scope_for;
use crate::tools::registry::ApprovalDecision;
use crate::tools::session_scope::{Runtime, Saves};

/// A disk with no space left for copies.
#[derive(Debug, Default)]
struct Full(AtomicBool);

impl Saving for Full {
    fn before_change(&self, _: &AllowedFolder, _: &Path) {}
    fn after_change(&self, _: &AllowedFolder, _: &Path) {}
    fn before_changes(&self, _: &AllowedFolder, _: &[PathBuf]) {}
    fn after_changes(&self, _: &AllowedFolder, _: &[PathBuf]) {}
    fn before_moves(&self, _: &AllowedFolder, _: &[(PathBuf, PathBuf)]) {}
    fn after_moves(&self, _: &AllowedFolder, _: &[(PathBuf, PathBuf)]) {}
    fn before_command(&self, _: &AllowedFolder) {}
    fn try_change(&self, _: &AllowedFolder, _: &Path) -> Result<(), Unsaved> {
        Err(Unsaved::NoRoom)
    }
    fn try_changes(&self, _: &AllowedFolder, _: &[PathBuf]) -> Result<(), Unsaved> {
        Err(Unsaved::NoRoom)
    }
    fn try_command(&self, _: &AllowedFolder) -> Result<(), Unsaved> {
        Err(Unsaved::NoRoom)
    }
    fn go_on(&self) {
        self.0.store(true, Ordering::Relaxed);
    }
    fn goes_on(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

/// The rest of the request goes on without copies only after a yes that counted.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_yes_about_space_that_came_too_late_is_not_kept() {
    for taken_back in [false, true] {
        let host = Arc::new(TestHost::new());
        let base = tempfile::tempdir().unwrap();
        let folder = base.path().canonicalize().unwrap();
        let approved = [AllowedFolder::from(folder.clone())];
        *host.code_folders.lock().unwrap() = approved.to_vec();
        let mut chat = Conversation::new("c1".into(), None, None);
        chat.workdir = Some(folder.to_string_lossy().into_owned());
        save_conversation(host.dir.path(), &chat).unwrap();
        let full = Arc::new(Full::default());
        let scope = SessionScope {
            saves: Some(Saves(full.clone())),
            ..scope_for(&chat, None, None, &approved, Runtime::Sandbox, Vec::new())
        };
        *host.answer.lock().unwrap() = ApprovalDecision::Once;

        // The folder is taken back while the card waits.
        let (shown, held) = (host.clone(), std::sync::mpsc::channel());
        let person = std::thread::spawn(move || {
            let answer = shown.answer.lock().unwrap();
            held.0.send(()).unwrap();
            while shown.approvals.lock().unwrap().is_empty() {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            if taken_back {
                shown.code_folders.lock().unwrap().clear();
            }
            drop(answer);
        });
        held.1.recv().unwrap();
        let write = ChatTool {
            name: "filesystem__fs_write".into(),
            description: String::new(),
            parameters: json!({}),
            connector_id: Some("filesystem".into()),
            tool_name: "fs_write".into(),
            read_only: false,
        };
        let said = execute_with(
            &*host,
            Arc::new(Decisor::new()),
            &write,
            json!({ "path": folder.join("a.txt"), "content": "x" }),
            ApprovalMode::Auto,
            "c1",
            &scope,
            &crate::chat::computer::Target::Host,
        )
        .await;
        person.join().unwrap();
        let refused = said.text.contains("This call was not made");
        assert_eq!(
            (refused, full.goes_on()),
            (taken_back, !taken_back),
            "{}",
            said.text
        );
    }
}
