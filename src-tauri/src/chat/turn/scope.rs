//! The [`SessionScope`] of a turn: the folders, network and runtime its tools may use, worked
//! out once from the chat, its scheduled task and its agent, and lent to every tool call.
//!
//! A chat's Code folder (or worktree) gives that chat reading, writing and the shell; folders
//! added from the composer and a task's watched folder give reading only, until the person lets the
//! chat change one of the former ([`allow_changes`]). The folders open to
//! every chat (Settings → Permissions) apply on top, with the account's own switches. Nothing
//! here writes to that shared list: what one chat is given stays in its scope.

use std::path::PathBuf;

use crate::chat::agents::Agent;
use crate::chat::grants::Grant;
use crate::chat::store::{Conversation, Workplace};
use crate::chat::tasks::{Frequency, Task};
use crate::tools::allowed_folder::AllowedFolder;
use crate::tools::session_scope::{Network, RootOrigin, Runtime, ScopedRoot, SessionScope};

/// The scope of a turn in `conversation`, run as `agent` for `task`. `code_folders` are the
/// folders approved for Code chats: the chat's folder is checked against them again here, so a
/// conversation that got its folder some other way (an import, a file edited by hand) gets no
/// access from it. `hidden` are files its tools are kept from: its code task's copied env files,
/// kept in the app's data for the processes the user starts.
pub(in crate::chat::turn) fn scope_for(
    conversation: &Conversation,
    agent: Option<&Agent>,
    task: Option<&Task>,
    code_folders: &[AllowedFolder],
    runtime: Runtime,
    hidden: Vec<PathBuf>,
) -> SessionScope {
    let place = Workplace::from(conversation);
    scope_of(&place, agent, task, code_folders, runtime, hidden)
}

/// [`scope_for`] a chat known by where it works.
fn scope_of(
    chat: &Workplace,
    agent: Option<&Agent>,
    task: Option<&Task>,
    code_folders: &[AllowedFolder],
    runtime: Runtime,
    hidden: Vec<PathBuf>,
) -> SessionScope {
    let mut roots = Vec::new();
    if let Some(dir) = chat.workdir.as_deref() {
        use crate::chat::code::Admission;
        let own = |folder, origin| ScopedRoot {
            folder,
            write: true,
            shell: true,
            origin,
        };
        match crate::chat::code::admission(code_folders, dir) {
            Admission::Admitted(folder, origin) => roots.push(own(folder, origin)),
            // Still the chat's folder: without one, its commands would run as an ordinary chat's.
            Admission::Refused(why) => {
                let folder = AllowedFolder::refused(dir.as_ref(), why);
                roots.push(own(folder, RootOrigin::ChatFolder));
            }
            Admission::Unknown => {
                log::info!("the chat's folder is not an approved Code folder; not granted");
            }
        }
    }
    roots.extend(chat.folders.iter().map(|dir| ScopedRoot {
        folder: AllowedFolder::stored(dir.as_ref()),
        write: false,
        shell: false,
        origin: RootOrigin::AddedToChat,
    }));
    if let Some(Frequency::NewFiles { folder }) = task.map(|t| &t.frequency) {
        roots.push(ScopedRoot {
            folder: AllowedFolder::stored(folder.as_ref()),
            write: false,
            shell: false,
            origin: RootOrigin::TaskFolder,
        });
    }
    SessionScope {
        roots,
        global_roots: true,
        // Code reaches the network only in the environment of an agent that allows it; any
        // other session's code runs offline, as it always has.
        network: if agent.is_some_and(|a| a.code_network) {
            Network::Open
        } else {
            Network::Off
        },
        runtime,
        hidden,
        saves: None,
    }
}

/// Lets the session change the folders added to its chat that the person allowed it to
/// (`grants`): with the file tool in each, and with commands, isolated, in the first one when the
/// chat has no Code folder. One that is not the folder they allowed any more stays read only.
pub(in crate::chat::turn) fn allow_changes(scope: &mut SessionScope, grants: &[Grant]) {
    let mut shell = !scope.roots.iter().any(|root| root.shell);
    for root in &mut scope.roots {
        let grant = grants.iter().find(|g| g.is_for(&root.folder.path));
        let Some(folder) = grant.and_then(|g| g.folder.as_ref()) else {
            continue;
        };
        if root.origin == RootOrigin::AddedToChat && folder.check().is_ok() {
            root.folder = folder.clone();
            root.write = true;
            root.shell = std::mem::take(&mut shell);
        }
    }
    // A relative path starts where the commands do.
    scope.roots.sort_by_key(|root| !root.shell);
}

/// With Privado on, isolated code has no network, whatever the agent or the settings allow.
pub(in crate::chat::turn) fn keep_here(scope: &mut SessionScope, dir: &std::path::Path) {
    if scope.network == Network::Open && crate::chat::egress::private_in(dir) {
        scope.network = Network::Off;
    }
}

/// Where a session's code runs: the workbench when it is on, else the sandbox.
pub(in crate::chat::turn) fn runtime(workbench: bool) -> Runtime {
    if workbench {
        Runtime::Workbench
    } else {
        Runtime::Sandbox
    }
}

/// The folder a session's commands start in: its Code folder or worktree, when it has one the
/// shell may use.
pub(in crate::chat::turn) fn shell_folder(scope: &SessionScope) -> Option<&std::path::Path> {
    scope
        .roots
        .iter()
        .find(|root| root.shell)
        .map(|root| root.folder.path.as_path())
}

pub(in crate::chat::turn) mod current;

#[cfg(test)]
mod tests {
    use super::*;

    fn task(folder: &str) -> Task {
        Task {
            id: "t".into(),
            title: "Watch".into(),
            prompt: "Summarise new files".into(),
            frequency: Frequency::NewFiles {
                folder: folder.into(),
            },
            agent_id: None,
            model: None,
            enabled: true,
            allow_changes: false,
            act_outside: None,
            act_outside_asked: None,
            saved_by_person: false,
            connections: Vec::new(),
            created_at: chrono::Utc::now(),
            last_run: None,
            last_conversation: None,
            last_status: None,
            next_run: None,
            seen: None,
            reply_in: None,
            webhook: None,
            comments: Vec::new(),
            policy: Default::default(),
            runs: Vec::new(),
        }
    }

    #[test]
    fn a_task_run_reads_its_watched_folder_and_nothing_more() {
        let watched = tempfile::tempdir().unwrap();
        let folder = watched.path().to_str().unwrap();
        let run = Conversation::new("run".into(), None, None);
        let scope = scope_for(
            &run,
            None,
            Some(&task(folder)),
            &[],
            Runtime::Sandbox,
            Vec::new(),
        );
        assert_eq!(scope.roots.len(), 1);
        let root = &scope.roots[0];
        assert_eq!(root.origin, RootOrigin::TaskFolder);
        assert!(!root.write && !root.shell);
        // An ordinary chat gets nothing from the task.
        let chat = scope_for(&run, None, None, &[], Runtime::Sandbox, Vec::new());
        assert!(chat.roots.is_empty());
        assert!(chat.global_roots);
    }

    #[test]
    fn a_chat_folder_counts_only_when_approved() {
        let code = tempfile::tempdir().unwrap();
        let dir = code.path().to_str().unwrap();
        let mut chat = Conversation::new("c".into(), None, None);
        chat.workdir = Some(dir.into());
        chat.folders = vec!["/added".into()];
        let unapproved = scope_for(&chat, None, None, &[], Runtime::Sandbox, Vec::new());
        assert!(shell_folder(&unapproved).is_none());
        assert_eq!(unapproved.roots.len(), 1, "only the added folder");
        assert!(!unapproved.roots[0].write);
        let approved = scope_for(
            &chat,
            None,
            None,
            &[code.path().into()],
            Runtime::Sandbox,
            Vec::new(),
        );
        let root = &approved.roots[0];
        assert_eq!(root.origin, RootOrigin::ChatFolder);
        assert!(root.write && root.shell);
        assert_eq!(shell_folder(&approved), Some(code.path()));
    }

    #[test]
    fn a_chat_whose_folder_is_refused_keeps_it() {
        let code = tempfile::tempdir().unwrap();
        let mut chat = Conversation::new("c".into(), None, None);
        chat.workdir = Some(code.path().to_str().unwrap().into());
        let off = AllowedFolder {
            waiting: true,
            ..code.path().into()
        };
        let scope = scope_for(&chat, None, None, &[off], Runtime::Sandbox, Vec::new());
        // Without a folder of its own its commands would be those of an ordinary chat.
        assert_eq!(shell_folder(&scope), Some(code.path()));
        assert!(scope.roots[0].folder.check().is_err());
    }

    #[test]
    fn only_an_agent_that_allows_it_gets_the_network() {
        let chat = Conversation::new("c".into(), None, None);
        let mut agent = crate::chat::agents::Agent {
            id: "a".into(),
            name: "A".into(),
            ..Default::default()
        };
        let scope = |agent: Option<&Agent>| {
            scope_for(&chat, agent, None, &[], Runtime::Sandbox, Vec::new())
        };
        assert_eq!(scope(None).network, Network::Off);
        assert_eq!(scope(Some(&agent)).network, Network::Off);
        agent.code_network = true;
        assert_eq!(scope(Some(&agent)).network, Network::Open);
        // Nor does that agent's, with Privado on.
        let mut allowed = scope(Some(&agent));
        let dir = crate::chat::egress::private_folder(false);
        keep_here(&mut allowed, dir.path());
        assert_eq!(allowed.network, Network::Off);
    }

    /// Creating a code task is all it takes for its chat to work in its worktree, and in no other
    /// task's: the scope follows from the worktree being one git lists for the approved
    /// repository.
    #[test]
    fn a_task_chat_works_in_its_own_worktree_only() {
        use std::process::Command;
        if Command::new("git").arg("--version").output().is_err() {
            return;
        }
        let base = tempfile::tempdir().unwrap();
        let repo = base.path().canonicalize().unwrap().join("app");
        std::fs::create_dir_all(&repo).unwrap();
        let git = |args: &[&str]| {
            assert!(cortex_machines::task_shell::host_git_at(&repo)
                .args(args)
                .env("GIT_AUTHOR_NAME", "t")
                .env("GIT_AUTHOR_EMAIL", "t@t")
                .env("GIT_COMMITTER_NAME", "t")
                .env("GIT_COMMITTER_EMAIL", "t@t")
                .status()
                .unwrap()
                .success());
        };
        git(&["init", "-q"]);
        std::fs::write(repo.join("a.txt"), "a").unwrap();
        git(&["add", "."]);
        git(&["commit", "-qm", "first"]);
        let config = base.path().join("config");
        let worktrees = base.path().join("worktrees");
        let approved = [repo.clone().into()];
        let chosen = crate::chat::code::PickedFolders::default();
        let added =
            crate::chat::code::add_repo(&config, &approved, &chosen, repo.to_str().unwrap())
                .unwrap();
        let create = |title: &str| {
            crate::chat::code::create_task(&config, &worktrees, &approved, &added.id, title)
                .unwrap()
        };
        let (first, second) = (create("First"), create("Second"));
        let chat = crate::chat::store::load_conversation(&config, &first.conversations[0]).unwrap();
        let scope = scope_for(&chat, None, None, &approved, Runtime::Sandbox, Vec::new());
        assert_eq!(scope.roots.len(), 1);
        let root = &scope.roots[0];
        assert_eq!(root.folder.path, PathBuf::from(&first.worktree));
        assert_eq!(root.origin, RootOrigin::Worktree);
        assert!(root.write && root.shell);
        assert_eq!(shell_folder(&scope), Some(root.folder.path.as_path()));
        // Nothing of the other task's folder, nor the repository's own.
        assert!(scope
            .roots
            .iter()
            .all(|r| !r.folder.path.starts_with(&second.worktree)
                && !r.folder.path.starts_with(&repo)));
        // A repository no longer approved gives its tasks nothing.
        assert!(
            scope_for(&chat, None, None, &[], Runtime::Sandbox, Vec::new())
                .roots
                .is_empty()
        );
    }
}
