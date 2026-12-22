//! Code sessions: files, changes, the terminal, pull requests, snippets run from answers, and sessions imported from other coding agents.

use super::*;
use crate::chat::terminal::Terminals;

/// Whether code runs without asking each time.
#[tauri::command]
pub fn chat_code_runs_allowed(app: AppHandle) -> Result<bool, String> {
    Ok(crate::chat::sandbox::always_allowed(&config_dir(&app)?))
}

#[tauri::command]
pub fn chat_set_code_runs_allowed(app: AppHandle, allowed: bool) -> Result<(), String> {
    crate::chat::sandbox::set_always_allowed(&config_dir(&app)?, allowed).map_err(String::from)
}

/// A coding session's changes for the Changes panel: the working tree's, or what its task's
/// branch committed since its base. Carries the chat's code task while its worktree is there, so
/// the panel knows which modes and actions to offer.
#[tauri::command]
pub async fn chat_code_changes(
    app: AppHandle,
    state: State<'_, ChatState>,
    conversation_id: String,
    mode: Option<crate::chat::code::ChangesMode>,
    checkpoint: Option<u32>,
) -> Result<crate::chat::code::Changes, String> {
    use crate::chat::code::ChangesMode;
    let config = config_dir(&app)?;
    let conversation = store::load_conversation(&config, &conversation_id)?;
    let task = crate::chat::code::task_of(&config, &conversation);
    let background_running = task.as_ref().is_some_and(|t| {
        !state
            .part::<Terminals>()
            .running_in(&t.conversations)
            .is_empty()
    });
    if mode == Some(ChangesMode::Checkpoint) {
        let n = checkpoint.ok_or("Choose a restore point.")?;
        let mut changes = tokio::task::spawn_blocking(move || {
            crate::chat::code::changes_since(&config, &conversation_id, n)
        })
        .await
        .map_err(|e| e.to_string())??;
        changes.background_running = background_running;
        changes.task = task;
        return Ok(changes);
    }
    let task = task.filter(|t| t.state == crate::chat::code::TaskState::Active);
    let dir = conversation
        .workdir
        .ok_or("This conversation has no folder.")?;
    let mut changes = tokio::task::spawn_blocking(move || {
        crate::chat::code::review(&config, &dir, task, mode.unwrap_or_default())
    })
    .await
    .map_err(|e| e.to_string())??;
    changes.background_running = background_running;
    Ok(changes)
}

/// Adds a git repository to the Código pillar: one inside an approved Code folder, or just chosen
/// in the folder picker. Its own folder becomes an approved Code folder, so its tasks' worktrees
/// are admitted as their chats' folders. Adding it again returns the same record.
#[tauri::command]
pub(crate) fn chat_repo_add(
    app: AppHandle,
    state: State<'_, ChatState>,
    path: String,
) -> Result<crate::chat::code::Repo, String> {
    let code_folders = crate::settings::code_folders(&app);
    let repo = crate::chat::code::add_repo(
        &config_dir(&app)?,
        &code_folders,
        &state.part::<crate::chat::code::PickedFolders>(),
        &path,
    )?;
    if !code_folders
        .iter()
        .any(|f| f.to_string_lossy() == repo.path)
    {
        crate::settings::approve_code_folder(&app, &repo.path)?;
    }
    Ok(repo)
}

#[tauri::command]
pub(crate) fn chat_repo_list(app: AppHandle) -> Result<Vec<crate::chat::code::Repo>, String> {
    Ok(crate::chat::code::list_repos(&config_dir(&app)?))
}

/// Forgets a repository with no active task; its files and branches are not touched.
#[tauri::command]
pub(crate) fn chat_repo_remove(app: AppHandle, repo_id: String) -> Result<(), String> {
    crate::chat::code::remove_repo(&config_dir(&app)?, &repo_id).map_err(String::from)
}

#[tauri::command]
pub(crate) fn chat_repo_dependencies(
    app: AppHandle,
    repo_id: String,
    enabled: bool,
) -> Result<(), String> {
    crate::chat::code::set_dependencies(&config_dir(&app)?, &repo_id, enabled).map_err(String::from)
}

/// Creates a code task: its branch, its worktree in the app's own folder with its environment
/// (`cortex.json`, copied files, ports), and its conversation, which gets the worktree as its
/// Code folder. The page names only the repository and a title. When the user already approved
/// the repository's commands, the setup starts in the task's terminal. `agent`, when given, is
/// the external agent that runs the task (a model reference from `chat_task_agents`).
#[tauri::command]
pub(crate) async fn chat_task_create(
    app: AppHandle,
    state: State<'_, ChatState>,
    repo_id: String,
    title: String,
    agent: Option<String>,
    project_id: Option<String>,
    role_id: Option<String>,
) -> Result<crate::chat::code::CodeTask, String> {
    let config = config_dir(&app)?;
    let worktrees = crate::settings::worktrees_dir(&app)?;
    let code_folders = crate::settings::code_folders(&app);
    let made = config.clone();
    let lock = state.part::<project_ownership::Ownership>();
    let task = tokio::task::spawn_blocking(move || {
        project_ownership::create_task(
            &lock,
            &made,
            &worktrees,
            &code_folders,
            (&repo_id, &title),
            agent,
            (project_id, role_id),
        )
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(String::from)?;
    crate::chat::task_slots::announce(&app, &task);
    let chat = &task.conversations[0];
    let conversation = store::load_conversation(&config, chat)?;
    let ready = crate::chat::code::environment_view(&config, &conversation).is_some_and(|v| {
        v.approved && v.environment.setup == crate::chat::code::SetupState::Waiting
    });
    if ready {
        if let Err(e) = crate::chat::code::start_task_command(
            &config,
            &state.part::<Terminals>(),
            chat,
            crate::chat::code::TaskCommand::Setup,
        ) {
            log::warn!("starting a new task's setup: {e}");
        }
    }
    Ok(crate::chat::code::load_task(&config, &task.id).unwrap_or(task))
}

/// A code task chat's environment for its header: configuration, approval, ports and the files
/// kept from the model. `None` for any other chat.
#[tauri::command]
pub(crate) fn chat_task_environment(
    app: AppHandle,
    conversation_id: String,
) -> Result<Option<crate::chat::code::TaskEnvironmentView>, String> {
    let config = config_dir(&app)?;
    let conversation = store::load_conversation(&config, &conversation_id)?;
    Ok(crate::chat::code::environment_view(&config, &conversation))
}

/// Approves the repository's `cortex.json` commands, as the user was shown them (by their hash).
#[tauri::command]
pub(crate) fn chat_task_approve(
    app: AppHandle,
    task_id: String,
    config_hash: String,
) -> Result<(), String> {
    crate::chat::code::approve_environment(&config_dir(&app)?, &task_id, &config_hash)
        .map_err(String::from)
}

/// Makes the suggested test command, as the user was shown it, the check of a task and of the
/// repository's next ones.
#[tauri::command]
pub(crate) fn chat_task_check_use(
    app: AppHandle,
    task_id: String,
    command: String,
) -> Result<(), String> {
    crate::chat::code::use_check(&config_dir(&app)?, &task_id, &command).map_err(String::from)
}

/// What a task's last check printed. Only that output: the id comes from the task's record.
#[tauri::command]
pub(crate) fn chat_task_check_output(app: AppHandle, task_id: String) -> Result<String, String> {
    let config = config_dir(&app)?;
    let check = crate::chat::code::load_task(&config, &task_id)?.check;
    let (chat, id) = check
        .and_then(|check| Some((check.conversation_id, check.output?)))
        .ok_or("This check kept no output.")?;
    crate::chat::engine::saved_tool_output(&config, &chat, &id).map_err(String::from)
}

/// Starts a task's setup, run or test command in its terminal, with its ports; returns the
/// terminal command's id. Refused until the user approved the repository's commands. Async so
/// it runs on the runtime, which spawning the process needs.
#[tauri::command]
pub(crate) async fn chat_task_command(
    app: AppHandle,
    state: State<'_, ChatState>,
    conversation_id: String,
    command: crate::chat::code::TaskCommand,
) -> Result<String, String> {
    crate::chat::code::start_task_command(
        &config_dir(&app)?,
        &state.part::<Terminals>(),
        &conversation_id,
        command,
    )
    .map_err(String::from)
}

/// The code tasks of one repository, or of all, newest first.
#[tauri::command]
pub(crate) fn chat_task_list(
    app: AppHandle,
    state: State<'_, ChatState>,
    repo_id: Option<String>,
) -> Result<Vec<crate::chat::code::CodeTask>, String> {
    let config = config_dir(&app)?;
    Ok(refresh_tasks(app, &state, &config, repo_id))
}

/// Archives a code task: removes its worktree and keeps its branch. With work that exists nowhere
/// else it removes nothing and says how much, until called with `confirmed`.
#[tauri::command]
pub(crate) async fn chat_task_archive(
    app: AppHandle,
    state: State<'_, ChatState>,
    task_id: String,
    confirmed: bool,
) -> Result<crate::chat::code::Removal, String> {
    let config = config_dir(&app)?;
    let task = crate::chat::code::load_task(&config, &task_id)?;
    // The model could be writing in the folder.
    if task.conversations.iter().any(|id| state.is_running(id)) {
        return Err("Wait for the answer to finish, or stop it, first.".into());
    }
    // Commands still running there hold the folder open.
    let terminals = state.part::<Terminals>();
    for id in &task.conversations {
        for command in terminals.list(id) {
            let _ = terminals.stop(&command.id);
        }
    }
    let removal = tokio::task::spawn_blocking(move || {
        crate::chat::code::archive_task(&config, &task_id, confirmed)
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(String::from)?;
    if let Ok(task) = crate::chat::code::load_task(&config_dir(&app)?, &task.id) {
        crate::chat::task_slots::announce(&app, &task);
    }
    Ok(removal)
}

/// Restores an archived code task: its worktree again from its branch, with the uncommitted
/// changes kept when it was archived.
#[tauri::command]
pub(crate) async fn chat_task_restore(
    app: AppHandle,
    task_id: String,
) -> Result<crate::chat::code::CodeTask, String> {
    let config = config_dir(&app)?;
    let worktrees = crate::settings::worktrees_dir(&app)?;
    let code_folders = crate::settings::code_folders(&app);
    let task = tokio::task::spawn_blocking(move || {
        crate::chat::code::restore_task(&config, &worktrees, &code_folders, &task_id)
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(String::from)?;
    crate::chat::task_slots::announce(&app, &task);
    Ok(task)
}

/// Every code task's status (queued, working, needs you, to review, inactive, archived), for a
/// window that opens; changes arrive on `chat://code-task`.
#[tauri::command]
pub(crate) fn chat_task_states(app: AppHandle) -> Vec<crate::chat::code::CodeTaskStatus> {
    crate::chat::task_slots::statuses(&app)
}

/// The limit on code tasks running at once.
#[tauri::command]
pub(crate) fn chat_task_settings(
    app: AppHandle,
) -> Result<crate::chat::code::TaskSettings, String> {
    Ok(crate::chat::code::load_settings(&config_dir(&app)?))
}

/// Saves the limit on code tasks running at once; a higher limit starts queued turns at once.
#[tauri::command]
pub(crate) fn chat_task_set_settings(
    app: AppHandle,
    settings: crate::chat::code::TaskSettings,
) -> Result<crate::chat::code::TaskSettings, String> {
    let saved = crate::chat::code::save_settings(&config_dir(&app)?, settings)?;
    crate::chat::task_slots::pump(&app);
    Ok(saved)
}

/// The restore points of a chat's code task, newest first.
#[tauri::command]
pub(crate) async fn chat_checkpoint_list(
    app: AppHandle,
    conversation_id: String,
) -> Result<Vec<crate::chat::code::Checkpoint>, String> {
    let config = config_dir(&app)?;
    tokio::task::spawn_blocking(move || crate::chat::code::list_points(&config, &conversation_id))
        .await
        .map_err(|e| e.to_string())?
        .map_err(String::from)
}

/// A restore point of the task's worktree now, made by hand.
#[tauri::command]
pub(crate) async fn chat_checkpoint_create(
    app: AppHandle,
    conversation_id: String,
) -> Result<crate::chat::code::Made, String> {
    let config = config_dir(&app)?;
    tokio::task::spawn_blocking(move || {
        crate::chat::code::make_point(&config, &conversation_id, None)
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(String::from)
}

/// Refuses while the model could be writing in the task's folder.
fn idle_task(app: &AppHandle, state: &ChatState, conversation_id: &str) -> Result<(), String> {
    let conversation = store::load_conversation(&config_dir(app)?, conversation_id)?;
    let chats = crate::chat::code::task_of(&config_dir(app)?, &conversation)
        .map_or_else(|| vec![conversation_id.to_string()], |t| t.conversations);
    if chats.iter().any(|id| state.is_running(id)) {
        return Err("Wait for the answer to finish, or stop it, first.".into());
    }
    Ok(())
}

/// "Go back here": the task's files become those of restore point `n`, after a point of the
/// current state, which is returned so the page can say how to undo.
#[tauri::command]
pub(crate) async fn chat_checkpoint_restore(
    app: AppHandle,
    state: State<'_, ChatState>,
    conversation_id: String,
    n: u32,
) -> Result<crate::chat::code::Made, String> {
    idle_task(&app, &state, &conversation_id)?;
    let config = config_dir(&app)?;
    tokio::task::spawn_blocking(move || crate::chat::code::go_back(&config, &conversation_id, n))
        .await
        .map_err(|e| e.to_string())?
        .map_err(String::from)
}

/// One file of the task's worktree back to the left side of the panel's diff.
#[tauri::command]
pub(crate) async fn chat_code_revert_file(
    app: AppHandle,
    state: State<'_, ChatState>,
    conversation_id: String,
    path: String,
    to: crate::chat::code::RevertTo,
) -> Result<crate::chat::code::Made, String> {
    idle_task(&app, &state, &conversation_id)?;
    let config = config_dir(&app)?;
    tokio::task::spawn_blocking(move || {
        crate::chat::code::revert_file_to(&config, &conversation_id, &path, to)
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(String::from)
}

/// One hunk, as the panel showed it, back to the left side of the panel's diff.
#[tauri::command]
pub(crate) async fn chat_code_revert_hunk(
    app: AppHandle,
    state: State<'_, ChatState>,
    conversation_id: String,
    path: String,
    to: crate::chat::code::RevertTo,
    hunk: String,
) -> Result<crate::chat::code::Made, String> {
    idle_task(&app, &state, &conversation_id)?;
    let config = config_dir(&app)?;
    tokio::task::spawn_blocking(move || {
        crate::chat::code::revert_hunk_to(&config, &conversation_id, &path, to, &hunk)
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(String::from)
}

/// How many restore points each task keeps.
#[tauri::command]
pub(crate) fn chat_checkpoint_settings(
    app: AppHandle,
) -> Result<crate::chat::code::CheckpointSettings, String> {
    Ok(crate::chat::code::checkpoint_settings(&config_dir(&app)?))
}

#[tauri::command]
pub(crate) fn chat_set_checkpoint_settings(app: AppHandle, keep: u32) -> Result<(), String> {
    crate::chat::code::save_checkpoint_settings(&config_dir(&app)?, keep).map_err(String::from)
}

#[tauri::command]
pub fn chat_terminal_list(
    state: State<'_, ChatState>,
    conversation_id: String,
) -> Vec<crate::chat::terminal::CommandView> {
    state.part::<Terminals>().list(&conversation_id)
}

/// Starts a background command the user typed in the Terminal panel, with the ports and the
/// env files' variables of the chat's code task; in a task's chat its output is kept from the
/// model, since it may hold them.
#[tauri::command]
pub async fn chat_terminal_start(
    app: AppHandle,
    state: State<'_, ChatState>,
    conversation_id: String,
    command: String,
) -> Result<String, String> {
    let config = config_dir(&app)?;
    let conversation = store::load_conversation(&config, &conversation_id)?;
    let env = crate::chat::code::user_env(&config, &conversation);
    let dir = conversation
        .workdir
        .ok_or("This conversation has no folder.")?;
    state
        .part::<Terminals>()
        .start(&conversation_id, &dir, &command, &env, !env.is_empty())
        .map_err(String::from)
}

#[tauri::command]
pub fn chat_terminal_stop(state: State<'_, ChatState>, id: String) -> Result<(), String> {
    state.part::<Terminals>().stop(&id).map_err(String::from)
}

#[tauri::command]
pub fn chat_terminal_clear(state: State<'_, ChatState>, conversation_id: String) {
    state.part::<Terminals>().clear_finished(&conversation_id);
}

/// Commits the working tree of a coding session's folder.
#[tauri::command]
pub async fn chat_code_commit(
    app: AppHandle,
    state: State<'_, ChatState>,
    conversation_id: String,
    message: String,
) -> Result<String, String> {
    idle_task(&app, &state, &conversation_id)?;
    let config = config_dir(&app)?;
    let conversation = store::load_conversation(&config, &conversation_id)?;
    let task = crate::chat::code::task_of(&config, &conversation);
    if let Some(task) = &task {
        stop_task_writers(&config, &state, task).await?;
    }
    let dir = conversation
        .workdir
        .ok_or("This conversation has no folder.")?;
    tokio::task::spawn_blocking(move || {
        let ui_text = crate::chat::ui_language::shown_text(&config);
        let base = task.as_ref().map_or("HEAD", |t| t.base_commit.as_str());
        let summary = crate::chat::code::commit_at(&dir, &message, base, &ui_text)?;
        if let Some(task) = task {
            crate::chat::code::remember_tip(&config, &task.id);
        }
        Ok::<_, crate::chat::error::ChatError>(summary)
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(String::from)
}

#[tauri::command]
pub async fn chat_code_pr_status(
    app: AppHandle,
    conversation_id: String,
) -> Result<Option<crate::chat::code::PrStatus>, String> {
    let conversation = store::load_conversation(&config_dir(&app)?, &conversation_id)?;
    let dir = conversation
        .workdir
        .ok_or("This conversation has no folder.")?;
    tokio::task::spawn_blocking(move || crate::chat::code::pr_status(&dir))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn chat_code_pull_request(
    app: AppHandle,
    state: State<'_, ChatState>,
    conversation_id: String,
    title: String,
) -> Result<crate::chat::code::PullRequest, String> {
    let config = config_dir(&app)?;
    let conversation = store::load_conversation(&config, &conversation_id)?;
    let task = crate::chat::code::task_of(&config, &conversation);
    let dir = conversation
        .workdir
        .ok_or("This conversation has no folder.")?;
    if title.trim().is_empty() {
        return Err("Give the pull request a title.".into());
    }
    if let Some(task) = &task {
        stop_task_writers(&config, &state, task).await?;
    }
    tokio::task::spawn_blocking(move || {
        if let Some(task) = task {
            crate::chat::code::branch_changes(&dir, &task.base_commit)?;
        }
        crate::chat::code::open_pull_request(&dir, &title)
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(String::from)
}

/// Opens a workspace file (a video, a document) in the system's app for it. A file kept
/// encrypted is opened from a plain copy in the temporary folder.
#[tauri::command]
pub fn chat_open_workspace_file(
    app: AppHandle,
    conversation_id: String,
    path: String,
) -> Result<(), String> {
    let real = workspace_file(&app, &conversation_id, &path)?;
    let bytes = crate::chat::at_rest::read(&real).map_err(|e| e.to_string())?;
    let on_disk = std::fs::read(&real).map_err(|e| e.to_string())?;
    let target = if bytes == on_disk {
        real
    } else {
        let dir = std::env::temp_dir().join("cortex-open");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let t = dir.join(real.file_name().ok_or("No such file.")?);
        std::fs::write(&t, bytes).map_err(|e| e.to_string())?;
        t
    };
    open::that_detached(&target).map_err(|e| format!("No app here opens this file: {e}"))
}

/// Approves a folder the user just chose in the folder picker for Code chats on this computer.
/// Gives no chat access by itself. Returns the folder as it is stored.
#[tauri::command]
pub fn chat_approve_code_folder(
    app: AppHandle,
    state: State<'_, ChatState>,
    dir: String,
) -> Result<String, String> {
    let dir = crate::chat::code::picked(&state.part::<crate::chat::code::PickedFolders>(), &dir)?;
    crate::settings::approve_code_folder(&app, &dir)?;
    Ok(dir)
}

/// Lets one chat read a folder the user just chose in the folder picker; returns the chat's
/// folders.
#[tauri::command]
pub fn chat_add_chat_folder(
    app: AppHandle,
    state: State<'_, ChatState>,
    conversation_id: String,
    dir: String,
) -> Result<Vec<String>, String> {
    crate::chat::code::add_to_chat(
        &config_dir(&app)?,
        &state.part::<crate::chat::code::PickedFolders>(),
        &conversation_id,
        &dir,
    )
    .map_err(String::from)
}

/// Saves bytes the page made (a code block, a diagram) to a file the user picks.
#[tauri::command]
pub async fn chat_save_file(app: AppHandle, name: String, data: String) -> Result<bool, String> {
    use base64::Engine as _;
    use tauri_plugin_dialog::DialogExt;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data.as_bytes())
        .map_err(|e| e.to_string())?;
    if bytes.len() > 64 * 1024 * 1024 {
        return Err("The file is too large.".into());
    }
    let name: String = name
        .chars()
        .filter(|c| !matches!(c, '/' | '\\' | ':') && !c.is_control())
        .take(120)
        .collect();
    let Some(path) =
        crate::support::dialogs::save_file(app.dialog().file().set_file_name(if name.is_empty() {
            "file".to_string()
        } else {
            name
        }))
        .await?
    else {
        return Ok(false);
    };
    crate::chat::at_rest::write(path.into_path().map_err(|e| e.to_string())?, bytes)
        .map_err(|e| e.to_string())?;
    Ok(true)
}

/// Files attached lately, newest first, to attach again.
#[tauri::command]
pub fn chat_recent_files(
    app: AppHandle,
) -> Result<Vec<crate::chat::recent_files::RecentFile>, String> {
    Ok(crate::chat::recent_files::load(&config_dir(&app)?))
}

/// Remembers the files a message carried.
#[tauri::command]
pub fn chat_remember_files(
    app: AppHandle,
    files: Vec<crate::chat::recent_files::RecentFile>,
) -> Result<(), String> {
    crate::chat::recent_files::add(&config_dir(&app)?, files).map_err(String::from)
}

/// The files of a coding session's folder.
#[tauri::command]
pub async fn chat_code_files(
    app: AppHandle,
    conversation_id: String,
) -> Result<(Vec<String>, bool), String> {
    let conversation = store::load_conversation(&config_dir(&app)?, &conversation_id)?;
    let dir = conversation
        .workdir
        .ok_or("This conversation has no folder.")?;
    tokio::task::spawn_blocking(move || crate::chat::code::files(&dir))
        .await
        .map_err(|e| e.to_string())
}

/// A folder's files for `@` mentions: tracked and new ones, not ignored (git-aware).
#[tauri::command]
pub async fn chat_folder_files(dir: String) -> Result<(Vec<String>, bool), String> {
    if !std::path::Path::new(&dir).is_dir() {
        return Err("That folder does not exist.".into());
    }
    tokio::task::spawn_blocking(move || crate::chat::code::files(&dir))
        .await
        .map_err(|e| e.to_string())
}

/// One file of a folder, as text, for an `@` mention; paths that leave the folder are refused.
#[tauri::command]
pub fn chat_folder_read(dir: String, path: String) -> Result<String, String> {
    crate::chat::code::read_file(&dir, &path).map_err(String::from)
}

/// One file of a coding session's folder, as text.
#[tauri::command]
pub fn chat_code_read_file(
    app: AppHandle,
    conversation_id: String,
    path: String,
) -> Result<String, String> {
    let conversation = store::load_conversation(&config_dir(&app)?, &conversation_id)?;
    let dir = conversation
        .workdir
        .ok_or("This conversation has no folder.")?;
    crate::chat::code::read_file(&dir, &path).map_err(String::from)
}

/// What a session holds, for the Debug panel: model, folder, usage, summary and the raw history.
#[tauri::command]
pub fn chat_debug(app: AppHandle, id: String) -> Result<serde_json::Value, String> {
    let c = store::load_conversation(&config_dir(&app)?, &id)?;
    Ok(serde_json::json!({
        "id": c.id,
        "model": c.model,
        "workdir": c.workdir,
        "agentId": c.agent_id,
        "createdAt": c.created_at,
        "updatedAt": c.updated_at,
        "usage": c.usage,
        "summary": c.summary,
        "messages": c.messages,
    }))
}

/// A text file from a chat's workspace, to show as a side-panel tab.
#[tauri::command]
pub fn chat_workspace_text(
    app: AppHandle,
    conversation_id: String,
    path: String,
) -> Result<String, String> {
    let root = crate::chat::sandbox::workspace(&config_dir(&app)?, &conversation_id)?;
    let real = root
        .join(&path)
        .canonicalize()
        .map_err(|_| format!("There is no file at {path}."))?;
    if !real.starts_with(root.canonicalize().map_err(|e| e.to_string())?) {
        return Err("Only files in this chat's workspace open here.".into());
    }
    let bytes = crate::chat::at_rest::read(&real).map_err(|e| e.to_string())?;
    if bytes.len() > 2_000_000 {
        return Err("The file is too large to show here; save it instead.".into());
    }
    if bytes.iter().take(8000).any(|b| *b == 0) {
        return Err("This file is not text; save it to open it in another app.".into());
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// Runs a code block from an answer in the sandbox, at the user's click; returns its output.
#[tauri::command]
pub async fn chat_run_snippet(
    app: AppHandle,
    language: String,
    code: String,
) -> Result<String, String> {
    let outcome = crate::chat::sandbox::run(
        &app.state::<ChatState>()
            .part::<crate::chat::workbench::Bench>(),
        &config_dir(&app)?,
        "snippets",
        &serde_json::json!({ "language": language, "code": code }),
    )
    .await;
    if outcome.is_error {
        Err(outcome.text)
    } else {
        Ok(outcome.text)
    }
}

/// Sessions of other coding agents (Claude Code, Codex) on this computer, newest first.
#[tauri::command]
pub async fn chat_find_coding_sessions(
    app: AppHandle,
) -> Result<Vec<crate::chat::coding_import::Found>, String> {
    let dir = config_dir(&app)?;
    tokio::task::spawn_blocking(move || crate::chat::coding_import::find(&dir, None))
        .await
        .map_err(|e| e.to_string())
}

/// Imports the chosen sessions as Code conversations; returns their ids.
#[tauri::command]
pub async fn chat_import_coding_sessions(
    app: AppHandle,
    paths: Vec<String>,
) -> Result<Vec<String>, String> {
    let dir = config_dir(&app)?;
    // Only files the search found can be imported.
    let found: Vec<String> = crate::chat::coding_import::find(&dir, None)
        .into_iter()
        .map(|f| f.path)
        .collect();
    tokio::task::spawn_blocking(move || {
        paths
            .iter()
            .filter(|p| found.contains(p))
            .map(|p| crate::chat::coding_import::import(&dir, std::path::Path::new(p)))
            .collect::<Result<Vec<_>, _>>()
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(String::from)
}

/// The artifacts made in a chat's code task, newest change first (R3.11): the Changes panel's
/// Deliverables.
#[tauri::command]
pub(crate) async fn chat_task_deliverables(
    app: AppHandle,
    conversation_id: String,
) -> Result<Vec<crate::chat::gallery::GalleryItem>, String> {
    let config = config_dir(&app)?;
    tokio::task::spawn_blocking(move || crate::chat::code::deliverables(&config, &conversation_id))
        .await
        .map_err(|e| e.to_string())
}

/// Where "Copy to repository" proposes to put an artifact: `docs/<title>.<extension>`.
#[tauri::command]
pub(crate) fn chat_deliverable_path(app: AppHandle, id: String) -> Result<String, String> {
    crate::chat::code::proposed_path(&config_dir(&app)?, &id).map_err(String::from)
}

/// "Copy to repository": writes an artifact's file at `path` in the worktree of the task it was
/// made in, after the person confirmed the path (and, with `replace`, replacing a file).
#[tauri::command]
pub(crate) async fn chat_copy_artifact_to_repo(
    app: AppHandle,
    id: String,
    path: String,
    replace: bool,
) -> Result<crate::chat::code::CopyOutcome, String> {
    let config = config_dir(&app)?;
    tokio::task::spawn_blocking(move || {
        crate::chat::code::copy_to_worktree(&config, &id, &path, replace)
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(String::from)
}
