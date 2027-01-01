//! That a chat works in the folder the person allowed and nowhere else, whatever the commands of
//! another chat put in its place: here one allowed folder lies inside another.

use std::time::{Duration, Instant};

use super::*;
use crate::tools::allowed_folder::{AllowedFolder, Refused};
use crate::tools::connectors::bash::Isolated;
use crate::tools::connectors::FilesystemConnector;
use crate::tools::registry::Connector;
use crate::tools::session_scope::{Runtime, SessionScope};

const OTHER: &str = "a file of another folder";
const TRY: &str = "cat a.txt; echo x > made.txt";

/// Two chats in Code folders, `app/part` inside `app`, and another folder beside them.
struct Nested {
    s: Setup,
    outer: PathBuf,
    inner: PathBuf,
    other: PathBuf,
}

fn nested() -> Nested {
    let s = setup(Folder);
    let outer = s.folder.clone();
    let (inner, other) = (outer.join("part"), outer.with_file_name("other"));
    for (dir, text) in [(&inner, "a file of the part"), (&other, OTHER)] {
        std::fs::create_dir(dir).unwrap();
        std::fs::write(dir.join("a.txt"), text).unwrap();
    }
    let allowed = [&outer, &inner].map(|dir| AllowedFolder::choose(dir).unwrap());
    *s.host.code_folders.lock().unwrap() = allowed.to_vec();
    Nested {
        s,
        outer,
        inner,
        other,
    }
}

impl Nested {
    /// A command in a new chat whose folder is `dir`.
    async fn command(&mut self, dir: &Path, line: &str) -> Result<String, String> {
        self.s.asked.conversation_id = uuid::Uuid::new_v4().to_string();
        self.s.asked.workdir = Some(dir.to_string_lossy().into_owned());
        let input = json!({ "command": line });
        self.s.try_turn(RUN, input, false).await
    }

    fn scope(&self, dir: &Path) -> SessionScope {
        let mut chat = store::Conversation::new("scope".into(), None, None);
        chat.workdir = Some(dir.to_string_lossy().into_owned());
        let allowed = self.s.host.code_folders.lock().unwrap().clone();
        let none = Vec::new();
        crate::chat::scope::scope_for(&chat, None, None, &allowed, Runtime::Sandbox, none)
    }

    fn background(&self, dir: &Path, line: &str) -> Result<Isolated, String> {
        let (scope, data) = (self.scope(dir), self.s.host.dir.path());
        let cache = self.s._cache.path();
        crate::tools::connectors::bash::in_task_sandbox(&scope, data, cache, line, &[], None)
            .map(Option::unwrap)
            .map_err(|e| e.to_string())
    }

    fn other_changed(&self) -> bool {
        self.in_other().len() != 1
    }

    /// What is in the other folder, with how many entries each folder there has.
    fn in_other(&self) -> Vec<(std::ffi::OsString, Option<usize>)> {
        let entries = std::fs::read_dir(&self.other).unwrap().flatten();
        entries
            .map(|entry| {
                let inside = std::fs::read_dir(entry.path()).ok();
                (entry.file_name(), inside.map(Iterator::count))
            })
            .collect()
    }
}

#[tokio::test]
async fn a_chat_works_only_in_the_folder_that_was_allowed() {
    if !sandbox_here() {
        return;
    }
    let mut n = nested();
    let (outer, inner, other) = (n.outer.clone(), n.inner.clone(), n.other.clone());
    for (dir, line) in [(&outer, "cat part/a.txt"), (&inner, TRY)] {
        let said = n.command(dir, line).await.unwrap();
        assert!(said.contains("a file of the part"), "{said}");
    }
    let sentence = Refused::Replaced.to_string();
    // Another chat's command puts a link there; then another folder, where the disk tells.
    let trade = format!("mv part kept; ln -s '{}' part", other.display());
    n.command(&outer, &trade).await.unwrap();
    assert!(inner.is_symlink());
    let mut said = vec![n.command(&inner, TRY).await.unwrap_err()];
    said.push(n.background(&inner, TRY).err().unwrap());
    let files = FilesystemConnector::headless(Vec::new(), Vec::new(), false);
    let scope = n.scope(&inner);
    assert!(scope.roots[0].shell, "it stays the chat's folder");
    for (tool, path) in [
        ("fs_read", "a.txt".to_string()),
        ("fs_read", inner.join("a.txt").display().to_string()),
        ("fs_write", "made.txt".into()),
        ("fs_write", inner.join("new/made.txt").display().to_string()),
    ] {
        let input = json!({ "path": path, "content": "x" });
        said.push(
            files
                .invoke_in(tool, input, &scope)
                .await
                .unwrap_err()
                .to_string(),
        );
    }
    let search = json!({ "query": "file" });
    said.push(
        files
            .invoke_in("fs_search", search, &scope)
            .await
            .unwrap_err()
            .to_string(),
    );
    for said in said {
        assert!(said.contains(&sentence), "{said}");
    }
    assert!(!n.other_changed());
    // The outer folder is as it was, and so is the inner one once it is back.
    std::fs::remove_file(&inner).unwrap();
    std::fs::rename(outer.join("kept"), &inner).unwrap();
    n.command(&outer, "ls").await.unwrap();
    n.command(&inner, TRY).await.unwrap();
    assert_eq!(n.s.cards(), 0);
}

/// The name of the folder is another's from the moment the app has it open.
#[tokio::test]
async fn a_background_command_prepares_only_the_folder_it_opened() {
    if !sandbox_here() {
        return;
    }
    let n = nested();
    let (inner, other, kept) = (n.inner.clone(), n.other.clone(), n.outer.join("kept"));
    let mut swapped = false;
    let _change = crate::support::folder::testing::before_opening(move |_| {
        if !std::mem::replace(&mut swapped, true) {
            std::fs::rename(&inner, &kept).unwrap();
            std::fs::rename(&other, &inner).unwrap();
        }
    });
    let mut ready = n.background(&n.inner, TRY).unwrap();
    let has_git = |dir: &Path| dir.join(".git").exists();
    assert!(has_git(&n.outer.join("kept")) && !has_git(&n.inner));
    // It runs there too, or not at all.
    ready.process.output().await.unwrap();
    let keeper = ready.keeper.clone();
    drop(ready);
    crate::support::child::gone(&keeper).await;
    assert!(!has_git(&n.outer.join("kept")));
    let open = crate::chat::sandbox::mounts_open_folders();
    assert_eq!(n.outer.join("kept/made.txt").exists(), open);
    assert_eq!(std::fs::read_dir(&n.inner).unwrap().count(), 1);
}

#[tokio::test]
async fn a_command_starts_only_in_its_folder_while_names_change() {
    if !sandbox_here() || cortex_machines::detect::find_on_path("python3").is_none() {
        return;
    }
    let mut n = nested();
    std::os::unix::fs::symlink(&n.other, n.outer.join("link")).unwrap();
    let program = "import ctypes, random, time\nlibc = ctypes.CDLL(None)\nwhile True:\n    \
                   libc.renameat2(-100, b'part', -100, b'link', 2)\n    \
                   time.sleep(random.random() * 0.03)\n";
    std::fs::write(n.outer.join("trade.py"), program).unwrap();
    let mut trade = n.background(&n.outer, "exec python3 trade.py").unwrap();
    trade.process.spawn().unwrap();
    let inner = n.inner.clone();
    let (mut ran, mut refused) = (0, 0);
    let until = Instant::now() + Duration::from_secs(12);
    while Instant::now() < until && (ran < 3 || refused < 3) {
        let said = n.command(&inner, TRY).await;
        let last = format!("{said:?}");
        match said {
            Ok(said) if said.contains("a file of the part") => ran += 1,
            Ok(said) => {
                assert!(!said.contains(OTHER), "{said}");
                refused += 1;
            }
            Err(_) => refused += 1,
        }
        let there = n.in_other();
        assert!(
            !n.other_changed(),
            "{there:?} after {ran} ran, {refused} refused: {last}"
        );
    }
    trade.keeper.stop();
    assert!(refused > 0, "{ran} ran");
}
