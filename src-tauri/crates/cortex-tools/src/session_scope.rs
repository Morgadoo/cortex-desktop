//! What one session (a chat, a scheduled run, an agent's run) may use: its own folders, whether
//! the folders open to every chat apply too, whether its code may reach the network, and where
//! that code runs.
//!
//! The scope is computed once per turn by the chat engine and lent to every tool call through
//! [`CallContext`](crate::registry::CallContext), so a folder given to one chat is never visible
//! to another: the connectors resolve paths against the scope of the call in front of them, not
//! against a list shared by every chat. A call with no scope (a settings page testing a
//! connector, the local API) gets [`SessionScope::global`], which is what every call got before
//! sessions had folders of their own.
//!
//! Not to be confused with [`exposure::Scope`](crate::exposure::Scope), which keys what a
//! conversation has been exposed to.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::allowed_folder::AllowedFolder;

/// The folders, network and runtime one session works with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionScope {
    /// Folders this session may use, beyond the ones open to every chat. The first is where a
    /// relative path starts.
    pub roots: Vec<ScopedRoot>,
    /// Whether the folders open to every chat (Settings → Permissions) apply too, with the
    /// account's write and shell switches.
    pub global_roots: bool,
    pub network: Network,
    pub runtime: Runtime,
    /// Files inside the session's folders that its tools may not read, write or list: a code
    /// task's copied `.env` and the like, there for the task's own processes. Only ever takes
    /// away from what the folders give.
    pub hidden: Vec<PathBuf>,
    /// Who saves what the session's tools are about to change; nobody outside a chat's request.
    pub saves: Option<Saves>,
}

/// Saves what a request finds in a folder before its tools change it, so that the person can go
/// back. A change goes on when it could not be saved: whoever saves notes that.
pub trait Saving: Send + Sync + std::fmt::Debug {
    /// `file`, from `folder`, is about to be written.
    fn before_change(&self, folder: &AllowedFolder, file: &Path);
    /// It was written.
    fn after_change(&self, folder: &AllowedFolder, file: &Path);
    /// [`Self::before_change`] of several files.
    fn before_changes(&self, folder: &AllowedFolder, files: &[PathBuf]);
    fn after_changes(&self, folder: &AllowedFolder, files: &[PathBuf]);
    /// Each file is about to get another name in `folder`: from, to. No contents are copied.
    fn before_moves(&self, folder: &AllowedFolder, moves: &[(PathBuf, PathBuf)]);
    fn after_moves(&self, folder: &AllowedFolder, moves: &[(PathBuf, PathBuf)]);
    /// A command that may change anything in `folder` is about to start. Takes as long as saving
    /// the folder does.
    fn before_command(&self, folder: &AllowedFolder);
    /// [`Self::before_change`] while it is not decided yet whether the change is made. Nothing
    /// notes that it could not be saved.
    fn try_change(&self, folder: &AllowedFolder, file: &Path) -> Result<(), Unsaved>;
    /// The same for several files, all or none.
    fn try_changes(&self, folder: &AllowedFolder, files: &[PathBuf]) -> Result<(), Unsaved>;
    /// The same for a command. `Ok`: all that is in `folder` is saved.
    fn try_command(&self, folder: &AllowedFolder) -> Result<(), Unsaved>;
    /// The person lets the rest of the request go on where there is no space for copies.
    fn go_on(&self);
    fn goes_on(&self) -> bool;
}

/// Why something was not saved, for the card that asks about it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unsaved {
    FolderTooBig,
    FileTooBig,
    NoRoom,
    Unreadable,
    /// The folder was saved without what Git ignores.
    LeftOut,
    /// The person did not want to wait for it.
    Skipped,
    /// The reply was stopped, so nobody is asked.
    Stopped,
    Failed,
}

/// [`Saving`], shared by the turn's calls and its workers'.
#[derive(Debug, Clone)]
pub struct Saves(pub Arc<dyn Saving>);

impl PartialEq for Saves {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for Saves {}

/// A folder one session may use, and what it may do there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScopedRoot {
    /// Checked again at each use: one that is refused stays here, so that the use says why.
    pub folder: AllowedFolder,
    /// Files may be written and edited, not only read.
    pub write: bool,
    /// Shell commands may run with their working directory here.
    pub shell: bool,
    pub origin: RootOrigin,
}

/// How a folder came to belong to a session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RootOrigin {
    /// The Code folder the chat was started in.
    ChatFolder,
    /// A git worktree the app made for the chat from an approved Code folder.
    Worktree,
    /// A folder the user added to this chat from the composer.
    AddedToChat,
    /// The folder a scheduled task watches for new files.
    TaskFolder,
}

/// Whether code the session runs may open network connections.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Network {
    Open,
    Off,
}

/// Where the session's code runs. R3 and R6 add containers and agent machines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Runtime {
    /// The WebAssembly sandbox.
    Sandbox,
    /// The workbench on this computer.
    Workbench,
}

impl SessionScope {
    /// No folders of its own: only those open to every chat, as every call had before sessions
    /// had folders. Callers outside a session get this.
    pub fn global() -> Self {
        Self {
            roots: Vec::new(),
            global_roots: true,
            network: Network::Open,
            runtime: Runtime::Sandbox,
            hidden: Vec::new(),
            saves: None,
        }
    }

    /// Who saves what changes in `folder`: a folder of the session's own, but not a worktree that
    /// the app made, which has restore points of its own.
    pub fn saves_in(&self, folder: &Path) -> Option<&Arc<dyn Saving>> {
        let own = self.roots.iter().find(|root| root.folder.path == folder);
        own.filter(|root| root.write && root.origin != RootOrigin::Worktree)?;
        self.saves.as_ref().map(|saves| &saves.0)
    }

    /// Whether the session has folders of its own.
    pub fn has_own_roots(&self) -> bool {
        !self.roots.is_empty()
    }
}

impl Default for SessionScope {
    fn default() -> Self {
        Self::global()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A call without a session must see exactly what every call saw before: the global folders
    /// and nothing else, with network access as before.
    #[test]
    fn global_scope_matches_todays_behaviour() {
        let scope = SessionScope::global();
        assert!(scope.roots.is_empty());
        assert!(!scope.has_own_roots());
        assert!(scope.global_roots);
        assert_eq!(scope.network, Network::Open);
        assert_eq!(scope.runtime, Runtime::Sandbox);
        assert!(scope.hidden.is_empty());
        assert_eq!(SessionScope::default(), scope);
    }
}
