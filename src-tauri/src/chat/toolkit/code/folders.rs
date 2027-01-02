//! Which folders a chat may work in, checked in the backend so that the page (or a script
//! injected into it) cannot name one of its own choosing.
//!
//! A Code chat's folder must be one the user approved for Code work on this computer (chosen in
//! the folder picker and confirmed), or a git worktree of one. A folder added to a chat from the
//! composer must have come from the folder picker in this run of the app. Neither ever reaches
//! the list of folders open to every chat: they are the chat's own, through its
//! [`SessionScope`](crate::tools::session_scope::SessionScope).

use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;

use crate::chat::error::ChatError;
use crate::tools::allowed_folder::{AllowedFolder, Refused};
use crate::tools::session_scope::RootOrigin;

pub(crate) const NOT_APPROVED: &str = "This folder was not approved for Code chats.";
pub(crate) const NOT_PICKED: &str = "Only folders chosen in the folder picker can be added.";

/// Folders the user chose in the native folder picker since the app started, by their real place.
/// Kept in [`ChatState`](crate::chat::ChatState) only: a path the page sends is believed only if it
/// is here, and nothing survives a restart.
#[derive(Default)]
pub struct PickedFolders(Mutex<HashMap<PathBuf, AllowedFolder>>);

impl PickedFolders {
    /// Remembers the folder that `dir` leads to now, and answers where that is.
    pub fn remember(&self, dir: &str) -> Option<AllowedFolder> {
        let place = AllowedFolder::choose(Path::new(dir)).ok()?;
        self.lock().insert(place.path.clone(), place.clone());
        Some(place)
    }

    /// Whether the user chose `dir` in the picker. A `.git` folder chosen stands for its
    /// repository, which is what the Code view works in instead.
    pub(crate) fn chose(&self, dir: &Path) -> bool {
        let git = dir.join(".git");
        self.lock()
            .keys()
            .any(|picked| picked == dir || picked.starts_with(&git))
    }

    /// The real place `dir`, with the path the user chose it by.
    pub(crate) fn place(&self, dir: &Path) -> Result<AllowedFolder, ChatError> {
        match self.lock().get(dir) {
            Some(place) => Ok(place.clone()),
            None => AllowedFolder::choose(dir).map_err(ChatError::internal),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<PathBuf, AllowedFolder>> {
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// `dir` as a local folder at its real place, or why it cannot be one. For a folder the person
/// names now: the links on the way are followed.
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
    outside_git(&path)?;
    Ok(path)
}

/// Refuses a `.git` folder, which holds Git's own files: hooks there run on the next commit.
fn outside_git(path: &Path) -> Result<(), ChatError> {
    if path
        .components()
        .any(|c| matches!(c, Component::Normal(name) if name == ".git"))
    {
        return Err(ChatError::Invalid(
            "A .git folder holds Git's own files; choose the repository's folder.".into(),
        ));
    }
    Ok(())
}

/// A startup request is only a candidate for native confirmation, never a picker grant.
pub(crate) fn requested_folder(args: &[String]) -> Option<AllowedFolder> {
    let [flag, dir] = args else { return None };
    if flag != "--approve-folder" || !Path::new(dir).is_absolute() {
        return None;
    }
    local_folder(dir).ok()?;
    let folder = AllowedFolder::choose(Path::new(dir)).ok()?;
    let text = folder.path.to_str()?;
    (!text.contains(char::is_control) && !dir.contains(char::is_control)).then_some(folder)
}

#[test]
fn startup_request_requires_one_local_folder_and_does_not_grant_picker_access() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().to_str().unwrap().to_owned();
    let flag = String::from("--approve-folder");
    let folder = requested_folder(&[flag.clone(), dir.clone()]).unwrap();
    assert!(picked(&PickedFolders::default(), folder.path.to_str().unwrap()).is_err());
    assert!(requested_folder(&[flag.clone(), dir, "extra".into()]).is_none());
    assert!(requested_folder(&[flag, "..".into()]).is_none());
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

/// What the approved Code folders say of a chat's folder.
pub(crate) enum Admission {
    /// A Code chat may work there: inside an approved folder, or in a worktree git lists for one.
    Admitted(AllowedFolder, RootOrigin),
    /// It was allowed, and is not to be used now.
    Refused(Refused),
    Unknown,
}

/// The approved Code folder that `dir`, a chat's folder as it was kept, is or is in: `dir` as it
/// is there, or why that folder is not to be used now. Links are not followed: only the person's
/// choice makes a link lead somewhere ([`AllowedFolder::within`]).
fn inside(code_folders: &[AllowedFolder], dir: &Path) -> Result<Option<AllowedFolder>, Refused> {
    let stored = AllowedFolder::stored(dir);
    // An exact choice, also by its chosen name, answers for itself before any enclosing folder.
    let exact = |path: &Path| path == dir || path == stored.path;
    if let Some(folder) = code_folders
        .iter()
        .find(|folder| exact(&folder.path) || folder.chosen.as_deref().is_some_and(exact))
    {
        return match folder.check() {
            Ok(()) => Ok(Some(folder.clone())),
            Err(Refused::Missing) => Ok(None),
            Err(why) => Err(why),
        };
    }
    // For ordinary descendants, any enclosing approval may still grant access.
    let mut refused = None;
    let mut folders: Vec<&AllowedFolder> = code_folders.iter().collect();
    folders.sort_by_key(|folder| std::cmp::Reverse(folder.path.components().count()));
    for folder in folders {
        let within = folder.within(&stored.path).or_else(|| folder.within(dir));
        let Some(path) = within else {
            continue;
        };
        let found = AllowedFolder::from(path);
        match folder.check().and_then(|()| found.check()) {
            Ok(()) => return Ok(Some(found)),
            Err(Refused::Missing) => {}
            Err(why) => refused = refused.or(Some(why)),
        }
    }
    refused.map_or(Ok(None), Err)
}

/// The repository that the linked worktree at `dir` says it is of, by its `.git` file alone.
fn source_of(dir: &Path) -> Option<PathBuf> {
    let git = dir.join(".git");
    if !git.symlink_metadata().ok()?.is_file() {
        return None;
    }
    // `gitdir: <repository>/.git/worktrees/<name>`
    let text = std::fs::read_to_string(git).ok()?;
    let own = Path::new(text.strip_prefix("gitdir: ")?.trim());
    Some(own.ancestors().nth(3)?.to_path_buf())
}

/// The main checkout of the repository that `dir`, a real path, is a linked worktree of, when each
/// names the other: what `dir` alone says could have been written by anyone.
pub(crate) fn main_checkout(dir: &Path) -> Option<PathBuf> {
    let source = dir.join(source_of(dir)?).canonicalize().ok()?;
    linked(&source, dir).then_some(source)
}

/// Keep the folder's decision. A worktree outside the approved folders also inherits a
/// refusal of its repository, but still needs its own worktree checks for admission.
fn lookup(code_folders: &[AllowedFolder], dir: &Path) -> Result<Option<AllowedFolder>, Refused> {
    let folder = inside(code_folders, dir)?;
    if folder.is_none() {
        if let Some(source) = source_of(dir) {
            inside(code_folders, &source)?;
        }
    }
    Ok(folder)
}

/// Whether a Code chat may work in `dir`, a chat's folder as it was kept.
pub(crate) fn admission(code_folders: &[AllowedFolder], dir: &str) -> Admission {
    let named = Path::new(dir);
    if dir.trim().is_empty() || crate::tools::connectors::sanitize_user_path(dir).is_err() {
        return Admission::Unknown;
    }
    match lookup(code_folders, named) {
        Ok(Some(folder)) if folder.path.is_dir() && outside_git(&folder.path).is_ok() => {
            return Admission::Admitted(folder, RootOrigin::ChatFolder)
        }
        Err(why) => return Admission::Refused(why),
        Ok(_) => {}
    }
    // A worktree is in the app's own data, which can itself be behind a link of the person's: git
    // says that it is this repository's, wherever it really is.
    let Ok(real) = local_folder(dir) else {
        return Admission::Unknown;
    };
    let listed = code_folders
        .iter()
        .filter(|folder| folder.check().is_ok())
        .any(|folder| linked(&folder.path, &real) || worktrees_of(&folder.path).contains(&real));
    match listed {
        true => Admission::Admitted(real.into(), RootOrigin::Worktree),
        false => Admission::Unknown,
    }
}

/// Whether a Code chat may work in `dir`, and as what. `None` when it may not.
pub(crate) fn admitted(code_folders: &[AllowedFolder], dir: &str) -> Option<RootOrigin> {
    match admission(code_folders, dir) {
        Admission::Admitted(_, origin) => Some(origin),
        Admission::Refused(_) | Admission::Unknown => None,
    }
}

/// `dir`, a chat's folder as it was kept, for the app itself to work in: its real place. A folder
/// that was never approved is taken as it is, as ever.
pub(crate) fn usable(code_folders: &[AllowedFolder], dir: &str) -> Result<String, ChatError> {
    match lookup(code_folders, Path::new(dir)) {
        Ok(Some(folder)) => Ok(folder.path.to_string_lossy().into_owned()),
        Ok(None) => Ok(dir.to_string()),
        Err(why) => Err(ChatError::Invalid(why.to_string())),
    }
}

/// Refuses a new chat's Code folder unless [`admitted`].
pub(crate) fn check_workdir(code_folders: &[AllowedFolder], dir: &str) -> Result<(), ChatError> {
    match admission(code_folders, dir) {
        Admission::Admitted(..) => Ok(()),
        Admission::Refused(why) => Err(ChatError::Invalid(why.to_string())),
        Admission::Unknown => Err(ChatError::Invalid(NOT_APPROVED.into())),
    }
}

/// Refuses to make a worktree from a folder that is not inside an approved Code folder: the
/// worktree would become a chat's folder on the strength of its source.
pub(crate) fn check_worktree_source(
    code_folders: &[AllowedFolder],
    dir: &str,
) -> Result<(), ChatError> {
    match admission(code_folders, dir) {
        Admission::Admitted(_, RootOrigin::ChatFolder) => Ok(()),
        Admission::Refused(why) => Err(ChatError::Invalid(why.to_string())),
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
    code_folders: &[AllowedFolder],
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

/// [`picked`], as the place that is then allowed.
pub(crate) fn picked_place(chosen: &PickedFolders, dir: &str) -> Result<AllowedFolder, ChatError> {
    chosen.place(Path::new(&picked(chosen, dir)?))
}

/// Adds a picked folder to a chat's own folders, readable in that chat only.
pub(crate) fn add_to_chat(
    config_dir: &Path,
    chosen: &PickedFolders,
    conversation_id: &str,
    dir: &str,
) -> Result<Vec<String>, ChatError> {
    let dir = picked(chosen, dir)?;
    crate::chat::store::edit_conversation(config_dir, conversation_id, |conversation| {
        if !conversation.folders.contains(&dir) {
            conversation.folders.push(dir);
        }
        Ok(conversation.folders.clone())
    })
}

/// Takes a folder off a chat's own folders: it can no longer be read there.
pub(crate) fn remove_from_chat(
    config_dir: &Path,
    conversation_id: &str,
    dir: &str,
) -> Result<Vec<String>, ChatError> {
    crate::chat::store::edit_conversation(config_dir, conversation_id, |conversation| {
        conversation.folders.retain(|kept| kept != dir);
        Ok(conversation.folders.clone())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_exact_approval_takes_precedence_without_blocking_ordinary_descendants() {
        let base = tempfile::tempdir().unwrap();
        let outer = AllowedFolder::choose(base.path()).unwrap();
        let inner = outer.path.join("project");
        let child = inner.join("src");
        std::fs::create_dir_all(&child).unwrap();
        let mut approvals = [outer, AllowedFolder::choose(&inner).unwrap()];
        let alias = approvals[0].path.join("chosen");
        approvals[1].chosen = Some(alias.clone());
        let dir = inner.to_str().unwrap();
        assert_eq!(inside(&approvals, &alias), Ok(Some(approvals[1].clone())));
        approvals[1].waiting = true;
        assert!(matches!(
            admission(&approvals, dir),
            Admission::Refused(Refused::Waiting)
        ));
        assert!(usable(&approvals, dir).is_err());
        assert_eq!(
            admitted(&approvals, child.to_str().unwrap()),
            Some(RootOrigin::ChatFolder)
        );
    }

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
        assert!(admitted(&[repo.path().into()], git.to_str().unwrap()).is_none());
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
        let approved = [AllowedFolder::from(repo.clone())];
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
        // Taken off again, it is no longer readable there.
        let other = remove_from_chat(config.path(), "a", "not one of them").unwrap();
        assert_eq!(other, folders);
        assert!(remove_from_chat(config.path(), "a", &folders[0])
            .unwrap()
            .is_empty());
        assert!(load("a").folders.is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_that_changed_is_refused_until_it_is_chosen_again() {
        use std::os::unix::fs::symlink;
        let base = tempfile::tempdir().unwrap();
        let root = base.path().canonicalize().unwrap();
        let (outer, inner, other) = (root.join("a"), root.join("a/b"), root.join("c"));
        for dir in [&inner.join("sub"), &other.join("sub")] {
            std::fs::create_dir_all(dir).unwrap();
        }
        let text = |path: &Path| path.to_str().unwrap().to_owned();
        let choose = |path: &Path| AllowedFolder::choose(path).unwrap();
        let both = [choose(&outer), choose(&inner)];
        let only = [choose(&inner)];
        for dir in [&inner, &inner.join("sub")] {
            assert!(check_workdir(&both, &text(dir)).is_ok());
            assert_eq!(usable(&only, &text(dir)).unwrap(), text(dir));
        }
        std::fs::rename(&inner, root.join("kept")).unwrap();
        symlink(&other, &inner).unwrap();
        let sentence = Refused::Replaced.to_string();
        for folders in [&both[..], &only[..]] {
            for dir in [&inner, &inner.join("sub")] {
                for said in [
                    check_workdir(folders, &text(dir)).unwrap_err(),
                    check_worktree_source(folders, &text(dir)).unwrap_err(),
                    usable(folders, &text(dir)).unwrap_err(),
                ] {
                    assert_eq!(String::from(said), sentence);
                }
            }
        }
        // Chosen again, the folder is where the link leads, for the chat that names the link too.
        let again = [choose(&inner)];
        assert_eq!(again[0].path, other);
        assert_eq!(
            usable(&again, &text(&inner.join("sub"))).unwrap(),
            text(&other.join("sub"))
        );
        // One that was never allowed is as it was: not a Code folder, and named as it is.
        assert_eq!(usable(&[], &text(&inner)).unwrap(), text(&inner));
        assert!(matches!(admission(&[], &text(&inner)), Admission::Unknown));
    }

    #[cfg(unix)]
    #[test]
    fn a_worktree_follows_the_folder_of_its_repository() {
        let base = tempfile::tempdir().unwrap();
        let root = base.path().canonicalize().unwrap();
        let (repo, tree) = (root.join("app"), root.join("trees/one"));
        let git = |dir: &Path, args: &[&str]| {
            cortex_machines::task_shell::host_git_at(dir)
                .args(["-c", "user.name=t", "-c", "user.email=t@t"])
                .args(args)
                .status()
                .is_ok_and(|status| status.success())
        };
        std::fs::create_dir(&repo).unwrap();
        if !git(&repo, &["init", "-q"]) {
            return;
        }
        assert!(git(
            &repo,
            &["commit", "-q", "--allow-empty", "-m", "first"]
        ));
        let dir = tree.to_str().unwrap();
        assert!(git(&repo, &["worktree", "add", "-q", "-b", "one", dir]));
        let allowed = [AllowedFolder::choose(&repo).unwrap()];
        assert_eq!(admitted(&allowed, dir), Some(RootOrigin::Worktree));
        assert!(check_worktree_source(&allowed, dir).is_err());
        let off = [AllowedFolder {
            waiting: true,
            ..allowed[0].clone()
        }];
        assert!(matches!(
            admission(&off, dir),
            Admission::Refused(Refused::Waiting)
        ));
        assert!(usable(&off, dir).is_err());
        assert!(matches!(admission(&[], dir), Admission::Unknown));
    }
}
