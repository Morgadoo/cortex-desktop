//! Which folders a chat may work in, checked in the backend so that the page (or a script
//! injected into it) cannot name one of its own choosing.
//!
//! A Code chat's folder must be one the user approved for Code work on this computer (chosen in
//! the folder picker and confirmed), or a git worktree of one. A folder added to a chat from the
//! composer must have come from the folder picker in this run of the app. Neither ever reaches
//! the list of folders open to every chat: they are the chat's own, through its
//! [`SessionScope`](crate::tools::session_scope::SessionScope).

use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;

use crate::chat::error::ChatError;
use crate::tools::session_scope::RootOrigin;

pub(crate) const NOT_APPROVED: &str = "This folder was not approved for Code chats.";
pub(crate) const NOT_PICKED: &str = "Only folders chosen in the folder picker can be added.";

/// Folders the user chose in the native folder picker since the app started, canonical. Kept in
/// [`ChatState`](crate::chat::ChatState) only: a path the page sends is believed only if it is
/// here, and nothing survives a restart.
#[derive(Default)]
pub struct PickedFolders(Mutex<HashSet<PathBuf>>);

impl PickedFolders {
    pub fn remember(&self, dir: &str) {
        if let Ok(path) = Path::new(dir).canonicalize() {
            self.lock().insert(path);
        }
    }

    /// Whether the user chose `dir` in the picker. A `.git` folder chosen stands for its
    /// repository, which is what the Code view works in instead.
    pub(crate) fn chose(&self, dir: &Path) -> bool {
        let git = dir.join(".git");
        self.lock()
            .iter()
            .any(|picked| picked == dir || picked.starts_with(&git))
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashSet<PathBuf>> {
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// `dir` as a canonical local folder, or why it cannot be one.
pub(crate) fn local_folder(dir: &str) -> Result<PathBuf, ChatError> {
    let refused = || ChatError::Invalid(NOT_APPROVED.into());
    if dir.trim().is_empty() {
        return Err(refused());
    }
    // Same rule as the file tools: no `..`, no network share, before the OS sees the path.
    crate::tools::connectors::sanitize_user_path(dir).map_err(|_| refused())?;
    let path = Path::new(dir).canonicalize().map_err(|_| refused())?;
    if !path.is_dir() {
        return Err(refused());
    }
    // A `.git` folder holds Git's own files: hooks there run on the next commit.
    if path
        .components()
        .any(|c| matches!(c, Component::Normal(name) if name == ".git"))
    {
        return Err(ChatError::Invalid(
            "A .git folder holds Git's own files; choose the repository's folder.".into(),
        ));
    }
    Ok(path)
}

/// A startup request is only a candidate for native confirmation, never a picker grant.
pub(crate) fn requested_folder(args: &[String]) -> Option<String> {
    let [flag, dir] = args else { return None };
    if flag != "--approve-folder" || !Path::new(dir).is_absolute() {
        return None;
    }
    let path = local_folder(dir).ok()?;
    let text = path.to_str()?;
    (!text.contains(char::is_control)).then(|| text.to_owned())
}

#[test]
fn startup_request_requires_one_local_folder_and_does_not_grant_picker_access() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().to_str().unwrap().to_owned();
    let flag = String::from("--approve-folder");
    let path = requested_folder(&[flag.clone(), dir.clone()]).unwrap();
    assert!(picked(&PickedFolders::default(), &path).is_err());
    assert!(requested_folder(&[flag.clone(), dir, "extra".into()]).is_none());
    assert!(requested_folder(&[flag, "..".into()]).is_none());
}

/// The approved Code folders, canonical; ones that no longer exist are left out.
fn approved(code_folders: &[PathBuf]) -> Vec<PathBuf> {
    code_folders
        .iter()
        .filter_map(|folder| folder.canonicalize().ok())
        .collect()
}

/// Whether `path` and the repository at `folder` name each other as a worktree and its
/// repository, in the two files that git lists worktrees from. Every tool call checks its folder
/// again, and this answers for a task's worktree without starting git. `false` where the files
/// say anything else: git is asked then.
fn linked(folder: &Path, path: &Path) -> bool {
    let link = path.join(".git");
    let listed = || {
        let named = std::fs::read_to_string(&link).ok()?;
        let entry = path.join(named.strip_prefix("gitdir:")?.trim());
        let entry = entry.canonicalize().ok()?;
        let all = folder.join(".git").join("worktrees").canonicalize().ok()?;
        let back = std::fs::read_to_string(entry.join("gitdir")).ok()?;
        let back = entry.join(back.trim()).canonicalize().ok()?;
        Some(folder.join(".git").is_dir() && entry.parent()? == all && back == link)
    };
    link.is_file() && listed().unwrap_or(false)
}

/// The worktrees git lists for the repository at `folder`, canonical.
fn worktrees_of(folder: &Path) -> Vec<PathBuf> {
    super::git(folder, &["worktree", "list", "--porcelain"])
        .unwrap_or_default()
        .lines()
        .filter_map(|line| line.strip_prefix("worktree "))
        // Git lists the main checkout first. Selecting a linked source does not grant it.
        .skip(usize::from(folder.join(".git").is_file()))
        .filter_map(|path| Path::new(path).canonicalize().ok())
        .collect()
}

/// Whether a Code chat may work in `dir`, and as what: inside an approved folder, or a worktree
/// git lists for one. `None` when neither.
pub(crate) fn admitted(code_folders: &[PathBuf], dir: &str) -> Option<RootOrigin> {
    let path = local_folder(dir).ok()?;
    let approved = approved(code_folders);
    if approved.iter().any(|folder| path.starts_with(folder)) {
        return Some(RootOrigin::ChatFolder);
    }
    approved
        .iter()
        .any(|folder| linked(folder, &path) || worktrees_of(folder).contains(&path))
        .then_some(RootOrigin::Worktree)
}

/// Refuses a new chat's Code folder unless [`admitted`].
pub(crate) fn check_workdir(code_folders: &[PathBuf], dir: &str) -> Result<(), ChatError> {
    admitted(code_folders, dir)
        .map(drop)
        .ok_or_else(|| ChatError::Invalid(NOT_APPROVED.into()))
}

/// Refuses to make a worktree from a folder that is not inside an approved Code folder: the
/// worktree would become a chat's folder on the strength of its source.
pub(crate) fn check_worktree_source(code_folders: &[PathBuf], dir: &str) -> Result<(), ChatError> {
    match admitted(code_folders, dir) {
        Some(RootOrigin::ChatFolder) => Ok(()),
        _ => Err(ChatError::Invalid(NOT_APPROVED.into())),
    }
}

/// The checks a message that starts a chat passes: its Code folder must be [`admitted`] and the
/// folders added in the composer [`picked`]. Returns those folders, canonical. A message to a
/// chat that already exists carries neither (they are read only when a chat is created), so
/// nothing is checked or returned for one.
pub(crate) fn check_new_chat(
    config_dir: &Path,
    conversation_id: &str,
    code_folders: &[PathBuf],
    chosen: &PickedFolders,
    workdir: Option<&str>,
    folders: &[String],
) -> Result<Vec<String>, ChatError> {
    if crate::chat::store::load_conversation(config_dir, conversation_id).is_ok() {
        return Ok(Vec::new());
    }
    if let Some(dir) = workdir.filter(|d| !d.trim().is_empty()) {
        check_workdir(code_folders, dir)?;
    }
    folders.iter().map(|dir| picked(chosen, dir)).collect()
}

/// `dir`, canonical, when the user chose it in the picker in this run: what may be approved as a
/// Code folder or added to a chat.
pub(crate) fn picked(picked: &PickedFolders, dir: &str) -> Result<String, ChatError> {
    let path = local_folder(dir).map_err(|e| match e {
        ChatError::Invalid(m) if m == NOT_APPROVED => ChatError::Invalid(NOT_PICKED.into()),
        other => other,
    })?;
    if !picked.chose(&path) {
        return Err(ChatError::Invalid(NOT_PICKED.into()));
    }
    Ok(path.to_string_lossy().into_owned())
}

/// Adds a picked folder to a chat's own folders, readable in that chat only.
pub(crate) fn add_to_chat(
    config_dir: &Path,
    chosen: &PickedFolders,
    conversation_id: &str,
    dir: &str,
) -> Result<Vec<String>, ChatError> {
    let dir = picked(chosen, dir)?;
    let mut conversation = crate::chat::store::load_conversation(config_dir, conversation_id)?;
    if !conversation.folders.contains(&dir) {
        conversation.folders.push(dir);
        crate::chat::store::save_conversation(config_dir, &conversation)?;
    }
    Ok(conversation.folders)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unpicked_folder_is_refused() {
        let (chosen, other) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let picked_folders = PickedFolders::default();
        picked_folders.remember(chosen.path().to_str().unwrap());
        assert!(picked(&picked_folders, chosen.path().to_str().unwrap()).is_ok());
        assert!(
            matches!(picked(&picked_folders, other.path().to_str().unwrap()), Err(ChatError::Invalid(m)) if m == NOT_PICKED)
        );
        // A folder inside a picked one was not itself chosen.
        let inner = chosen.path().join("inner");
        std::fs::create_dir(&inner).unwrap();
        assert!(picked(&picked_folders, inner.to_str().unwrap()).is_err());
        // Nor is a path that climbs out of one.
        let climb = format!("{}/../", chosen.path().display());
        assert!(picked(&picked_folders, &climb).is_err());
    }

    #[test]
    fn a_picked_git_folder_stands_for_its_repository_but_is_never_one() {
        let repo = tempfile::tempdir().unwrap();
        let git = repo.path().join(".git");
        std::fs::create_dir(&git).unwrap();
        let picked_folders = PickedFolders::default();
        picked_folders.remember(git.to_str().unwrap());
        assert!(picked(&picked_folders, repo.path().to_str().unwrap()).is_ok());
        assert!(picked(&picked_folders, git.to_str().unwrap()).is_err());
        assert!(admitted(&[repo.path().to_path_buf()], git.to_str().unwrap()).is_none());
    }

    /// The two files that git keeps answer for a worktree; one that only claims to be it is asked
    /// of git, which does not list it.
    #[test]
    fn a_worktree_is_known_by_what_it_and_its_repository_say() {
        let base = tempfile::tempdir().unwrap();
        let base = base.path().canonicalize().unwrap();
        let (repo, tree) = (base.join("repo"), base.join("tree"));
        std::fs::create_dir(&repo).unwrap();
        let made = [
            &["init", "-q"][..],
            &["commit", "-q", "--allow-empty", "-m", "first"],
            &["worktree", "add", "-q", "--detach", tree.to_str().unwrap()],
        ]
        .into_iter()
        .all(|args| {
            let mut git = cortex_machines::task_shell::host_git_at(&repo);
            for who in ["AUTHOR", "COMMITTER"] {
                git.env(format!("GIT_{who}_NAME"), "t");
                git.env(format!("GIT_{who}_EMAIL"), "t@t");
            }
            git.args(args).status().is_ok_and(|s| s.success())
        });
        if !made {
            return;
        }
        let approved = [repo.clone()];
        let origin = |dir: &Path| admitted(&approved, dir.to_str().unwrap());
        assert!(linked(&repo, &tree));
        assert_eq!(origin(&tree), Some(RootOrigin::Worktree));
        // A folder with a copy of the worktree's file is not that worktree.
        let copy = base.join("copy");
        std::fs::create_dir(&copy).unwrap();
        std::fs::copy(tree.join(".git"), copy.join(".git")).unwrap();
        assert!(!linked(&repo, &copy));
        assert_eq!(origin(&copy), None);
        // Nor one that names a list of its own.
        let entry = copy.join("worktrees").join("own");
        std::fs::create_dir_all(&entry).unwrap();
        let link = copy.join(".git");
        std::fs::write(&link, format!("gitdir: {}", entry.display())).unwrap();
        std::fs::write(entry.join("gitdir"), link.to_str().unwrap()).unwrap();
        assert!(!linked(&repo, &copy));
        assert_eq!(origin(&copy), None);
        // The repository is no longer approved.
        assert_eq!(admitted(&[], tree.to_str().unwrap()), None);
    }

    #[test]
    fn a_folder_added_to_a_chat_stays_in_that_chat() {
        let config = tempfile::tempdir().unwrap();
        let folder = tempfile::tempdir().unwrap();
        let dir = folder.path().to_str().unwrap();
        for id in ["a", "b"] {
            crate::chat::store::save_conversation(
                config.path(),
                &crate::chat::store::Conversation::new(id.into(), None, None),
            )
            .unwrap();
        }
        let chosen = PickedFolders::default();
        assert!(add_to_chat(config.path(), &chosen, "a", dir).is_err());
        chosen.remember(dir);
        let folders = add_to_chat(config.path(), &chosen, "a", dir).unwrap();
        assert_eq!(folders.len(), 1);
        let load = |id| crate::chat::store::load_conversation(config.path(), id).unwrap();
        assert_eq!(load("a").folders, folders);
        assert!(load("b").folders.is_empty());
    }
}
