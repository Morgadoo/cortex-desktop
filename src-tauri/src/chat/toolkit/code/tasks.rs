//! The Código pillar's repositories and code tasks (report 08 §5.2). A task is a chat, a git
//! worktree and its branch, made by one backend call so the page never names a folder, a branch
//! or a permission; archived and restored without losing work.
//!
//! Stored in `chat/repos.json` (the repositories) and `chat/repos/<repo_id>/tasks/<task_id>.json`
//! (one file per task, so two tasks never write the same file). Worktrees live in the app's own
//! folder ([`crate::settings::worktrees_dir`]), never inside or beside the repository. A task's
//! chat gets its worktree as Code folder, and with it the session scope of R1.4: the worktree is
//! one git lists for an approved repository.

use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::environment::{self, TaskEnvironment, PORT_RANGE};
use super::{
    check_worktree_source, create_worktree, discard_new_worktree, git, picked, prune,
    remove_worktree, restore_worktree, PickedFolders, Removal, Worktree, NOT_APPROVED,
};
use crate::chat::error::ChatError;
use crate::chat::store::{self, Conversation};

/// A git repository the user added to the Código pillar.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct Repo {
    pub id: String,
    /// The main checkout's folder, canonical.
    pub path: String,
    /// The folder's name, as the list shows it.
    pub name: String,
    /// The branch new tasks start from: `origin`'s default, else the one checked out when the
    /// repository was added.
    pub default_branch: Option<String>,
    /// `origin`'s address (else the first remote's), without any user name or password in it.
    pub remote: Option<String>,
    pub added_at: DateTime<Utc>,
    /// The hash of the `cortex.json` whose commands the user approved for this repository
    /// (R3.5); a changed file has another hash and asks again.
    #[serde(default)]
    pub approved_config: Option<String>,
    #[serde(default)]
    pub skip_dependencies: bool,
    /// The command the person chose to check its tasks with, where `cortex.json` names none.
    #[serde(default)]
    pub check: Option<String>,
}

/// Where a task is in its life. What it is doing (running, waiting, to review, its pull request)
/// is its status ([`super::TaskActivity`]).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum TaskState {
    /// Its worktree is there to work in.
    Active,
    /// Its worktree was removed; the branch stays, and restoring brings the folder back.
    Archived,
    /// Its worktree vanished outside the app (deleted by hand, pruned): restoring makes it again
    /// from the branch, forgetting drops the task (see [`super::reconcile`]).
    Orphan,
}

/// A unit of parallel work in a repository: a branch, its worktree and the chats working in it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct CodeTask {
    /// The `code_task_id` conversations carry.
    pub id: String,
    pub repo_id: String,
    pub title: String,
    pub branch: String,
    /// The branch `base_commit` was taken from, when known.
    pub base_branch: Option<String>,
    /// The commit the branch started from: the left side of the branch diff.
    pub base_commit: String,
    /// The worktree's folder (gone while archived).
    pub worktree: String,
    pub state: TaskState,
    /// The chats working in the task; the first is the task's own.
    pub conversations: Vec<String>,
    /// The ref holding the uncommitted changes kept when the task was last archived, until
    /// restoring puts them back.
    pub snapshot: Option<String>,
    /// How its last run ended, for its status between runs ([`super::resting`]).
    #[serde(default)]
    pub last_run: Option<super::LastRun>,
    /// The app's last run of the project's tests over its files; [`super::record_check`] is its
    /// only writer.
    #[serde(default)]
    pub check: Option<super::AttemptCheck>,
    /// Its configuration, ports and the files copied for its processes (R3.5).
    #[serde(default)]
    pub environment: TaskEnvironment,
    /// The pull (or merge) request opened for it from the app.
    #[serde(default)]
    pub pr: Option<super::TaskPr>,
    /// Set once its branch is merged: through its PR, locally, or outside the app.
    #[serde(default)]
    pub merged: Option<super::Merged>,
    /// Retain the last observed commit even if the user later deletes the branch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub last_tip: Option<String>,
    /// Closure leaves the worktree lifecycle (including archive and restore) independent.
    #[serde(default)]
    pub closed: bool,
    /// The external agent that runs the task's turns in place of the composer's model, as a model
    /// reference (`acp/claude-code`); `None` for Cortex's own engine (R3.10).
    #[serde(default)]
    pub agent: Option<String>,
    /// The sessions its chats have with external agents, to resume them (R3.10).
    #[serde(default)]
    pub agent_sessions: Vec<super::AgentSession>,
    /// What those agents reported they spent.
    #[serde(default)]
    pub agent_usage: super::AgentUsage,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

fn repos_path(config_dir: &Path) -> PathBuf {
    store::chat_dir(config_dir).join("repos.json")
}

fn repo_dir(config_dir: &Path, repo_id: &str) -> Result<PathBuf, ChatError> {
    if !store::valid_id(repo_id) {
        return Err(ChatError::Invalid("No such repository.".into()));
    }
    Ok(store::chat_dir(config_dir).join("repos").join(repo_id))
}

fn task_path(config_dir: &Path, repo_id: &str, task_id: &str) -> Result<PathBuf, ChatError> {
    if !store::valid_id(task_id) {
        return Err(ChatError::Invalid("No such task.".into()));
    }
    Ok(repo_dir(config_dir, repo_id)?
        .join("tasks")
        .join(format!("{task_id}.json")))
}

/// The repositories added, in the order they were added.
pub(in crate::chat) fn list_repos(config_dir: &Path) -> Vec<Repo> {
    store::read_json(&repos_path(config_dir)).unwrap_or_default()
}

pub(crate) fn task_repository(config_dir: &Path, tree: &Path) -> Option<(PathBuf, String, String)> {
    let task = list_tasks(config_dir, None)
        .into_iter()
        .find(|t| t.state == TaskState::Active && Path::new(&t.worktree) == tree)?;
    let repo = find_repo(config_dir, &task.repo_id).ok()?;
    let root = super::workspace::git_view_root(PathBuf::from(repo.path))?;
    Some((root, task.branch, task.base_commit))
}

pub(super) fn find_repo(config_dir: &Path, repo_id: &str) -> Result<Repo, ChatError> {
    list_repos(config_dir)
        .into_iter()
        .find(|r| r.id == repo_id)
        .ok_or_else(|| ChatError::Invalid("No such repository.".into()))
}

/// The tasks of one repository, or of all, newest first.
pub(in crate::chat) fn list_tasks(config_dir: &Path, repo_id: Option<&str>) -> Vec<CodeTask> {
    let mut tasks: Vec<CodeTask> = list_repos(config_dir)
        .iter()
        .filter(|r| repo_id.is_none_or(|id| id == r.id))
        .filter_map(|r| repo_dir(config_dir, &r.id).ok())
        .filter_map(|dir| std::fs::read_dir(dir.join("tasks")).ok())
        .flat_map(|entries| entries.filter_map(Result::ok))
        .filter_map(|entry| store::read_json::<CodeTask>(&entry.path()))
        .collect();
    tasks.sort_by_key(|t| std::cmp::Reverse(t.created_at));
    tasks
}

/// The task with this id, whichever repository it is in.
pub(in crate::chat) fn load_task(config_dir: &Path, task_id: &str) -> Result<CodeTask, ChatError> {
    list_repos(config_dir)
        .iter()
        .filter_map(|r| task_path(config_dir, &r.id, task_id).ok())
        .find_map(|path| store::read_json::<CodeTask>(&path))
        .ok_or_else(|| ChatError::Invalid("No such task.".into()))
}

pub(super) fn save_task(config_dir: &Path, task: &mut CodeTask) -> Result<(), ChatError> {
    task.updated_at = Utc::now();
    let path = task_path(config_dir, &task.repo_id, &task.id)?;
    let _one_writer = cortex_store::file_lock::hold(&path);
    let before = store::read_json::<CodeTask>(&path);
    // Read before another chat of the task recorded a check, `task` would put the old one back.
    if let Some(saved) = &before {
        task.check.clone_from(&saved.check);
    }
    store::write_json(&path, task)?;
    record_activity(config_dir, before.as_ref(), task);
    Ok(())
}

/// Puts `check` in the saved task when `accept` says so of the task as it is; returns the result
/// that is not kept, if any.
pub(super) fn replace_check(
    config_dir: &Path,
    task_id: &str,
    accept: impl FnOnce(&CodeTask) -> bool,
    check: super::AttemptCheck,
) -> Result<Option<super::AttemptCheck>, ChatError> {
    let path = task_path(
        config_dir,
        &load_task(config_dir, task_id)?.repo_id,
        task_id,
    )?;
    let _one_writer = cortex_store::file_lock::hold(&path);
    let mut task = load_task(config_dir, task_id)?;
    if !accept(&task) {
        return Ok(Some(check));
    }
    let replaced = task.check.replace(check);
    store::write_json(&path, &task)?;
    Ok(replaced)
}

mod activity;
use activity::record_activity;
pub(crate) use activity::repo_project;

/// Deletes a task's record; nothing in its repository changes.
pub(super) fn delete_task(config_dir: &Path, task: &CodeTask) -> Result<(), ChatError> {
    let path = task_path(config_dir, &task.repo_id, &task.id)?;
    std::fs::remove_file(path).map_err(ChatError::internal)?;
    use cortex_store::activity_days::{forget, Source};
    forget(config_dir, |e| {
        e.target == task.id && matches!(e.source, Source::Merge { .. } | Source::Code { .. })
    });
    Ok(())
}

/// The code task a conversation belongs to, if it still exists.
pub(in crate::chat) fn task_of(config_dir: &Path, conversation: &Conversation) -> Option<CodeTask> {
    load_task(config_dir, conversation.code_task_id.as_deref()?).ok()
}

/// `url` without a user name or password, which a remote's address can carry.
pub(super) fn without_credentials(url: &str) -> String {
    let Some((scheme, rest)) = url.split_once("://") else {
        return url.to_string();
    };
    let host_end = rest.find('/').unwrap_or(rest.len());
    match rest[..host_end].rfind('@') {
        Some(at) => format!("{scheme}://{}", &rest[at + 1..]),
        None => url.to_string(),
    }
}

/// A new record for the selected checkout at `top` (canonical), read from git.
fn describe(top: &Path) -> Repo {
    let trimmed = |out: Option<String>| out.map(|o| o.trim().to_string()).filter(|o| !o.is_empty());
    let default_branch = trimmed(git(
        top,
        &["symbolic-ref", "--short", "-q", "refs/remotes/origin/HEAD"],
    ))
    .map(|b| b.trim_start_matches("origin/").to_string())
    .or_else(|| trimmed(git(top, &["symbolic-ref", "--short", "-q", "HEAD"])));
    let remote = trimmed(git(top, &["remote", "get-url", "origin"]))
        .or_else(|| {
            let first = trimmed(git(top, &["remote"]))?;
            let first = first.lines().next()?.to_string();
            trimmed(git(top, &["remote", "get-url", &first]))
        })
        .map(|url| without_credentials(&url));
    Repo {
        id: uuid::Uuid::new_v4().to_string(),
        path: top.to_string_lossy().into_owned(),
        name: top
            .file_name()
            .map_or_else(|| "repo".to_string(), |n| n.to_string_lossy().into_owned()),
        default_branch,
        remote,
        added_at: Utc::now(),
        approved_config: None,
        skip_dependencies: false,
        check: None,
    }
}

/// Records that the user approved the commands of the configuration with this hash for the
/// repository.
pub(super) fn set_approved_config(
    config_dir: &Path,
    repo_id: &str,
    hash: &str,
) -> Result<(), ChatError> {
    update_repo(config_dir, repo_id, |repo| {
        repo.approved_config = Some(hash.to_string())
    })
}

/// Keeps the test command the person chose for a repository that names none.
pub(super) fn set_check(config_dir: &Path, repo_id: &str, command: &str) -> Result<(), ChatError> {
    update_repo(config_dir, repo_id, |repo| {
        repo.check = Some(command.to_string())
    })
}

pub(in crate::chat) fn set_dependencies(
    config_dir: &Path,
    repo_id: &str,
    enabled: bool,
) -> Result<(), ChatError> {
    update_repo(config_dir, repo_id, |repo| {
        repo.skip_dependencies = !enabled
    })
}

fn update_repo(
    config_dir: &Path,
    repo_id: &str,
    update: impl FnOnce(&mut Repo),
) -> Result<(), ChatError> {
    let path = repos_path(config_dir);
    let _one_writer = cortex_store::file_lock::hold(&path);
    let mut repos = list_repos(config_dir);
    let repo = repos
        .iter_mut()
        .find(|r| r.id == repo_id)
        .ok_or_else(|| ChatError::Invalid("No such repository.".into()))?;
    update(repo);
    store::write_json(&path, &repos)?;
    Ok(())
}

/// The repository whose selected checkout is `top` (canonical), added if it is not yet. The caller
/// has checked that the user may work there.
fn register(config_dir: &Path, top: &Path) -> Result<Repo, ChatError> {
    let path = repos_path(config_dir);
    let _one_writer = cortex_store::file_lock::hold(&path);
    let mut repos = list_repos(config_dir);
    let same = |r: &Repo| Path::new(&r.path).canonicalize().ok().as_deref() == Some(top);
    if let Some(known) = repos.iter().find(|r| same(r)) {
        return Ok(known.clone());
    }
    let repo = describe(top);
    repos.push(repo.clone());
    store::write_json(&path, &repos)?;
    Ok(repo)
}

/// Adds the repository at `path` (or the one `path` is in). The folder must be inside a Code
/// folder the user approved, or one just chosen in the folder picker, and so must the
/// repository's own folder. A linked checkout requires explicit selection. Adding the same
/// repository again returns its record.
pub(in crate::chat) fn add_repo(
    config_dir: &Path,
    code_folders: &[PathBuf],
    chosen: &PickedFolders,
    path: &str,
) -> Result<Repo, ChatError> {
    let allowed =
        |dir: &str| check_worktree_source(code_folders, dir).is_ok() || picked(chosen, dir).is_ok();
    if !allowed(path) {
        return Err(ChatError::Invalid(NOT_APPROVED.into()));
    }
    let top = super::repository_top(Path::new(path), code_folders)
        .and_then(|top| Path::new(top.trim()).canonicalize().ok())
        .ok_or_else(|| ChatError::Invalid("This folder is not a git repository.".into()))?;
    let top_text = top.to_string_lossy();
    if super::worktree_record(&top_text).is_some()
        && !chosen.chose(&top)
        && !code_folders
            .iter()
            .any(|p| p.canonicalize().ok().as_ref() == Some(&top))
    {
        return Err(ChatError::Invalid(NOT_APPROVED.into()));
    }
    if !allowed(&top_text) {
        return Err(ChatError::Invalid(NOT_APPROVED.into()));
    }
    register(config_dir, &top)
}

/// Forgets a repository and its archived tasks. Refused while it has active tasks. Nothing in
/// the repository changes: its files, branches and commits stay as they are.
pub(in crate::chat) fn remove_repo(config_dir: &Path, repo_id: &str) -> Result<(), ChatError> {
    let path = repos_path(config_dir);
    let _one_writer = cortex_store::file_lock::hold(&path);
    let mut repos = list_repos(config_dir);
    if !repos.iter().any(|r| r.id == repo_id) {
        return Err(ChatError::Invalid("No such repository.".into()));
    }
    let active = list_tasks(config_dir, Some(repo_id))
        .iter()
        .filter(|t| t.state == TaskState::Active)
        .count();
    if active > 0 {
        return Err(ChatError::Invalid(format!(
            "This repository has {active} active tasks. Archive them first."
        )));
    }
    repos.retain(|r| r.id != repo_id);
    store::write_json(&path, &repos)?;
    let records = repo_dir(config_dir, repo_id)?;
    if records.exists() {
        std::fs::remove_dir_all(records).map_err(ChatError::internal)?;
    }
    Ok(())
}

/// Where a repository's task worktrees go inside the app's worktrees folder: its name and the
/// start of its id, so two repositories with the same folder name stay apart.
fn worktree_parent(worktrees: &Path, repo: &Repo) -> PathBuf {
    let name = crate::support::names::slug(&repo.name, 40);
    let short: String = repo
        .id
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .take(8)
        .collect();
    worktrees.join(if name.is_empty() {
        short
    } else {
        format!("{name}-{short}")
    })
}

/// The commit a new task starts from: the default branch's tip, else HEAD; and the branch it was
/// taken from. Local only: no fetch.
fn base_of(
    repo: &Path,
    default_branch: Option<&str>,
) -> Result<(Option<String>, String), ChatError> {
    let commit = |rev: &str| {
        git(
            repo,
            &[
                "rev-parse",
                "--verify",
                "--quiet",
                &format!("{rev}^{{commit}}"),
            ],
        )
        .map(|c| c.trim().to_string())
    };
    if let Some(branch) = default_branch {
        if let Some(tip) = commit(&format!("refs/heads/{branch}")) {
            return Ok((Some(branch.to_string()), tip));
        }
    }
    let head = commit("HEAD")
        .ok_or_else(|| ChatError::Invalid("The repository has no commits yet.".into()))?;
    let branch = git(repo, &["symbolic-ref", "--short", "-q", "HEAD"])
        .map(|b| b.trim().to_string())
        .filter(|b| !b.is_empty());
    Ok((branch, head))
}

/// Creates a task in one step: the branch and its worktree in the app's `worktrees` folder, its
/// environment (configuration, copied files, ports), the task's conversation with that worktree
/// as its Code folder, and the task. The repository must still be an approved Code folder. If
/// anything fails, nothing is left behind.
pub(in crate::chat) fn create_task(
    config_dir: &Path,
    worktrees: &Path,
    code_folders: &[PathBuf],
    repo_id: &str,
    title: &str,
) -> Result<CodeTask, ChatError> {
    create_task_in(
        config_dir,
        worktrees,
        code_folders,
        repo_id,
        title,
        PORT_RANGE,
    )
}

/// Refuses an external agent that cannot run on this computer now.
fn check_agent(config_dir: &Path, agent: &str) -> Result<(), ChatError> {
    if crate::chat::agent_process::available(config_dir)
        .iter()
        .any(|m| m.reference == agent)
    {
        Ok(())
    } else {
        Err(ChatError::Invalid(
            "That agent is not available on this computer.".into(),
        ))
    }
}

/// [`create_task`] run by the external agent `agent` (a model reference, R3.10). An agent that
/// cannot run now is refused before anything is made.
pub(in crate::chat) fn create_task_run_by(
    config_dir: &Path,
    worktrees: &Path,
    code_folders: &[PathBuf],
    repo_id: &str,
    title: &str,
    agent: &str,
) -> Result<CodeTask, ChatError> {
    check_agent(config_dir, agent)?;
    create_task_with(
        config_dir,
        worktrees,
        code_folders,
        repo_id,
        title,
        PORT_RANGE,
        Some(agent.to_string()),
    )
}

/// [`create_task`] with its ports from `ports`.
pub(super) fn create_task_in(
    config_dir: &Path,
    worktrees: &Path,
    code_folders: &[PathBuf],
    repo_id: &str,
    title: &str,
    ports: std::ops::RangeInclusive<u16>,
) -> Result<CodeTask, ChatError> {
    create_task_with(
        config_dir,
        worktrees,
        code_folders,
        repo_id,
        title,
        ports,
        None,
    )
}

/// [`create_task_in`], the chat's model set to `model` when given.
fn create_task_with(
    config_dir: &Path,
    worktrees: &Path,
    code_folders: &[PathBuf],
    repo_id: &str,
    title: &str,
    ports: std::ops::RangeInclusive<u16>,
    model: Option<String>,
) -> Result<CodeTask, ChatError> {
    let title = crate::support::text::clip(title.trim(), 120);
    if title.is_empty() {
        return Err(ChatError::Invalid("Give the task a title.".into()));
    }
    let repo = find_repo(config_dir, repo_id)?;
    check_worktree_source(code_folders, &repo.path)?;
    let top = Path::new(&repo.path);
    // A linked source can be ahead of origin's default branch or detached.
    let default = repo
        .default_branch
        .as_deref()
        .filter(|_| !top.join(".git").is_file());
    let (base_branch, base_commit) = base_of(top, default)?;
    let (folder, branch) = create_worktree(
        top,
        &worktree_parent(worktrees, &repo),
        &title,
        &base_commit,
    )?;
    let folder = folder.canonicalize().unwrap_or(folder);
    let id = uuid::Uuid::new_v4().to_string();
    let files = environment::files_dir(worktrees, &id);
    let mut environment = environment::prepare(top, &files, &folder, !repo.skip_dependencies);
    let names = environment
        .config
        .as_ref()
        .map(|c| c.ports.clone())
        .unwrap_or_default();
    let (_ports_held, leases) =
        match environment::reserve(config_dir, &id, &names, ports, environment::port_is_free) {
            Ok(reserved) => reserved,
            Err(e) => {
                environment::discard_files(&mut environment);
                discard_new_worktree(top, &folder, &branch);
                return Err(e);
            }
        };
    environment.ports = leases;
    environment.check.clone_from(&repo.check);
    let now = Utc::now();
    let mut task = CodeTask {
        id,
        repo_id: repo.id.clone(),
        title: title.clone(),
        branch: branch.clone(),
        base_branch,
        base_commit,
        worktree: folder.to_string_lossy().into_owned(),
        state: TaskState::Active,
        conversations: vec![uuid::Uuid::new_v4().to_string()],
        snapshot: None,
        last_run: None,
        check: None,
        environment,
        pr: None,
        merged: None,
        last_tip: None,
        closed: false,
        agent: model.clone(),
        agent_sessions: Vec::new(),
        agent_usage: super::AgentUsage::default(),
        created_at: now,
        updated_at: now,
    };
    let mut chat = Conversation::new(task.conversations[0].clone(), None, None);
    chat.title = title;
    chat.workdir = Some(task.worktree.clone());
    chat.code_task_id = Some(task.id.clone());
    chat.model = model;
    let saved = match store::save_conversation(config_dir, &chat) {
        Err(e) => Err(ChatError::from(e)),
        Ok(()) => save_task(config_dir, &mut task).inspect_err(|_| {
            let _ = store::delete_conversation(config_dir, &chat.id);
        }),
    };
    if let Err(e) = saved {
        environment::discard_files(&mut task.environment);
        discard_new_worktree(top, &folder, &branch);
        return Err(e);
    }
    Ok(task)
}

/// Archives a task: removes its worktree as "Remove worktree" does (nothing while work that
/// exists nowhere else is not confirmed; uncommitted changes kept in a snapshot) and keeps the
/// branch. A worktree already deleted by hand is pruned from git. The caller has stopped what
/// was running in the folder.
pub(in crate::chat) fn archive_task(
    config_dir: &Path,
    task_id: &str,
    confirmed: bool,
) -> Result<Removal, ChatError> {
    let mut task = load_task(config_dir, task_id)?;
    if task.state == TaskState::Archived {
        return Err(ChatError::Invalid("This task is already archived.".into()));
    }
    let repo = find_repo(config_dir, &task.repo_id)?;
    let removal = if Path::new(&task.worktree).exists() {
        let record = Worktree {
            repo: repo.path.clone(),
            branch: task.branch.clone(),
            base_commit: task.base_commit.clone(),
        };
        remove_worktree(&task.worktree, &record, confirmed)?
    } else {
        prune(Path::new(&repo.path))?;
        Removal::Removed { snapshot: None }
    };
    if let Removal::Removed { snapshot } = &removal {
        task.state = TaskState::Archived;
        task.snapshot.clone_from(snapshot);
        // Its ports are free for other tasks, and its copied files go.
        task.environment.ports.clear();
        environment::discard_files(&mut task.environment);
        save_task(config_dir, &mut task)?;
    }
    Ok(removal)
}

/// Restores an archived or orphaned task: its worktree again, from its branch, with the
/// uncommitted changes kept when it was archived, its environment prepared again (the
/// configuration read anew, files copied, ports reserved), and its chats pointed at it. The
/// repository must still be an approved Code folder and the branch must still exist.
pub(in crate::chat) fn restore_task(
    config_dir: &Path,
    worktrees: &Path,
    code_folders: &[PathBuf],
    task_id: &str,
) -> Result<CodeTask, ChatError> {
    let mut task = load_task(config_dir, task_id)?;
    if task.state == TaskState::Active {
        return Err(ChatError::Invalid("This task is not archived.".into()));
    }
    let repo = find_repo(config_dir, &task.repo_id)?;
    check_worktree_source(code_folders, &repo.path)?;
    // Its old folder, unless something has taken that place since.
    let old = PathBuf::from(&task.worktree);
    let mut folder = old.clone();
    let mut n = 2;
    while folder.exists() {
        let name = old.file_name().unwrap_or_default().to_string_lossy();
        folder = old.with_file_name(format!("{name}-{n}"));
        n += 1;
    }
    if let Some(parent) = folder.parent() {
        std::fs::create_dir_all(parent).map_err(ChatError::internal)?;
    }
    let put_back = restore_worktree(
        Path::new(&repo.path),
        &folder,
        &task.branch,
        task.snapshot.as_deref(),
    )?;
    if put_back {
        task.snapshot = None;
    }
    let folder = folder.canonicalize().unwrap_or(folder);
    let mut environment = environment::prepare(
        Path::new(&repo.path),
        &environment::files_dir(worktrees, &task.id),
        &folder,
        !repo.skip_dependencies,
    );
    let names = environment
        .config
        .as_ref()
        .map(|c| c.ports.clone())
        .unwrap_or_default();
    let (_ports_held, leases) = environment::reserve(
        config_dir,
        &task.id,
        &names,
        PORT_RANGE,
        environment::port_is_free,
    )
    .inspect_err(|_| environment::discard_files(&mut environment))?;
    environment.ports = leases;
    environment.check.clone_from(&repo.check);
    task.environment = environment;
    task.worktree = folder.to_string_lossy().into_owned();
    task.state = TaskState::Active;
    save_task(config_dir, &mut task)?;
    for id in &task.conversations {
        if let Ok(mut chat) = store::load_conversation(config_dir, id) {
            chat.workdir = Some(task.worktree.clone());
            store::save_conversation(config_dir, &chat)?;
        }
    }
    Ok(task)
}

/// Sets who runs the task's turns: the external agent `agent`, or Cortex's own engine (`None`).
pub(in crate::chat) fn set_task_agent(
    config_dir: &Path,
    task_id: &str,
    agent: Option<&str>,
) -> Result<CodeTask, ChatError> {
    if let Some(agent) = agent {
        check_agent(config_dir, agent)?;
    }
    let mut task = load_task(config_dir, task_id)?;
    task.agent = agent.map(str::to_string);
    save_task(config_dir, &mut task)?;
    Ok(task)
}

/// The model a turn of `task`'s chat runs with: the task's agent when it has one, whatever the
/// composer had chosen, else `requested`.
pub(in crate::chat) fn model_for(task: &CodeTask, requested: &str) -> String {
    task.agent.clone().unwrap_or_else(|| requested.to_string())
}

/// Links a new chat that works in the linked worktree `dir` (described by `record`) to its task:
/// the active task whose worktree it is, or a new one for it in its repository, which is added
/// if needed. `chat_send` admitted the folder, so the repository is one the user approved.
pub(in crate::chat) fn join_task(
    config_dir: &Path,
    chat: &mut Conversation,
    dir: &str,
    record: &Worktree,
) -> Result<(), ChatError> {
    let here = Path::new(dir).canonicalize().map_err(ChatError::internal)?;
    let same = |t: &CodeTask| Path::new(&t.worktree).canonicalize().ok().as_deref() == Some(&here);
    if let Some(mut task) = list_tasks(config_dir, None)
        .into_iter()
        .find(|t| t.state == TaskState::Active && same(t))
    {
        if !task.conversations.contains(&chat.id) {
            task.conversations.push(chat.id.clone());
            save_task(config_dir, &mut task)?;
        }
        chat.code_task_id = Some(task.id);
        return Ok(());
    }
    let top = Path::new(&record.repo)
        .canonicalize()
        .map_err(ChatError::internal)?;
    let repo = register(config_dir, &top)?;
    let now = Utc::now();
    let id = uuid::Uuid::new_v4().to_string();
    // Ports only: the folder was made outside the app, so nothing is copied into it.
    let (_ports_held, ports) =
        environment::reserve(config_dir, &id, &[], PORT_RANGE, environment::port_is_free)?;
    let mut task = CodeTask {
        id,
        repo_id: repo.id,
        title: record.branch.clone(),
        branch: record.branch.clone(),
        base_branch: None,
        base_commit: record.base_commit.clone(),
        worktree: here.to_string_lossy().into_owned(),
        state: TaskState::Active,
        conversations: vec![chat.id.clone()],
        snapshot: None,
        last_run: None,
        check: None,
        environment: TaskEnvironment {
            ports,
            check: repo.check,
            ..TaskEnvironment::default()
        },
        pr: None,
        merged: None,
        last_tip: None,
        closed: false,
        agent: None,
        agent_sessions: Vec::new(),
        agent_usage: super::AgentUsage::default(),
        created_at: now,
        updated_at: now,
    };
    save_task(config_dir, &mut task)?;
    chat.code_task_id = Some(task.id);
    Ok(())
}

#[cfg(test)]
pub(super) mod tests;
