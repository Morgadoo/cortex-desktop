//! Code tasks from their pull request to their cleanup (R3.8): drafting and opening the PR,
//! pushing, reading its CI, the failing checks for "Corrigir CI", merging, cleaning up, and
//! putting the task records right at start; and who runs a task, Cortex or an external agent
//! (R3.10). The page names a task, never a folder, a branch or a remote; every step is a button
//! the user pressed.

use super::*;
use crate::chat::code::{self, Forges};
use crate::chat::terminal::Terminals;
use tokio::task::block_in_place;

/// Makes the suggested test command, as the user was shown it, the check of a task and of the
/// repository's next ones.
#[tauri::command]
pub(crate) fn chat_task_check_use(
    app: AppHandle,
    task_id: String,
    command: String,
) -> Result<(), String> {
    code::use_check(&config_dir(&app)?, &task_id, &command).map_err(String::from)
}

/// What a task's last check printed. Only that output: the id comes from the task's record.
#[tauri::command]
pub(crate) fn chat_task_check_output(app: AppHandle, task_id: String) -> Result<String, String> {
    let config = config_dir(&app)?;
    let check = code::load_task(&config, &task_id)?.check;
    let (chat, id) = check
        .and_then(|check| Some((check.conversation_id, check.output?)))
        .ok_or("This check kept no output.")?;
    crate::chat::engine::saved_tool_output(&config, &chat, &id).map_err(String::from)
}

#[tauri::command]
pub(crate) async fn chat_repo_graph(
    app: AppHandle,
    repo_id: String,
) -> Result<code::RepoGraph, String> {
    let config = config_dir(&app)?;
    let folders = crate::settings::code_folders(&app);
    code::repo_graph(&config, &folders, &repo_id)
        .await
        .map_err(String::from)
}

/// Keep the initial list available while the repository checks run.
pub(super) fn refresh_tasks(
    app: AppHandle,
    state: &ChatState,
    config: &std::path::Path,
    repo_id: Option<String>,
) -> Vec<code::CodeTask> {
    let tasks = code::list_tasks(config, repo_id.as_deref());
    let refresh = state.part::<code::TaskRefresh>();
    for repo in refresh.due(config, &tasks) {
        let app = app.clone();
        let dir = config.to_owned();
        tauri::async_runtime::spawn_blocking(move || {
            for task in code::TaskRefresh::check(&dir, &repo) {
                crate::chat::task_slots::announce(&app, &task);
            }
        });
    }
    tasks
}

/// Runs blocking git and forge work off the async runtime.
async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, crate::chat::error::ChatError> + Send + 'static,
) -> Result<T, String> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|e| e.to_string())?
        .map_err(String::from)
}

pub(super) async fn stop_task_writers(
    config: &std::path::Path,
    state: &ChatState,
    task: &code::CodeTask,
) -> Result<(), String> {
    if task.conversations.iter().any(|id| state.is_running(id)) {
        return Err("Wait for the answer to finish, or stop it, first.".into());
    }
    state
        .part::<Terminals>()
        .stop_for_review(&task.conversations)
        .await
        .map_err(|_| {
            let ui_text = crate::chat::ui_language::shown_text(config);
            ui_text("Background commands did not stop in time. Check the terminal and try again.")
        })
}

/// What removing a task's worktree needs first, as archiving does: no turn writing there, and
/// no command of its terminals holding the folder open.
fn stop_task_work(state: &ChatState, task: &code::CodeTask) -> Result<(), String> {
    if task.conversations.iter().any(|id| state.is_running(id)) {
        return Err("Wait for the answer to finish, or stop it, first.".into());
    }
    let terminals = state.part::<Terminals>();
    for id in &task.conversations {
        for command in terminals.list(id) {
            let _ = terminals.stop(&command.id);
        }
    }
    Ok(())
}

/// The window learns the task's new status, and its PR is read again (and polled while its CI
/// runs) as long as it is open.
fn changed(app: &AppHandle, task: &code::CodeTask) {
    crate::chat::task_slots::announce(app, task);
    if task.merged.is_none() && task.pr.as_ref().is_some_and(code::is_open) {
        crate::chat::pr_watch::watch(app, &task.id);
    }
}

/// "Abrir PR", before anything is sent: the drafted title and body and which way it would go.
#[tauri::command]
pub(crate) async fn chat_task_pr_draft(
    app: AppHandle,
    task_id: String,
) -> Result<code::PrDraft, String> {
    let config = config_dir(&app)?;
    blocking(move || code::draft(&config, &task_id, &Forges::default())).await
}

/// Pushes the task's branch (the user confirmed) and opens its PR with the edited title and
/// body.
#[tauri::command]
pub(crate) async fn chat_task_pr_open(
    app: AppHandle,
    state: State<'_, ChatState>,
    task_id: String,
    title: String,
    body: String,
    to: Option<Vec<String>>,
) -> Result<code::Opened, String> {
    let config = config_dir(&app)?;
    let to = block_in_place(|| code::push_agreed(&config, &task_id, to, false))?;
    stop_task_writers(&config, &state, &code::load_task(&config, &task_id)?).await?;
    let opened =
        blocking(move || code::open_pr(&config, &task_id, &title, &body, to, &Forges::default()))
            .await?;
    changed(&app, &opened.task);
    Ok(opened)
}

/// Pushes the task's branch again, as the user confirmed.
#[tauri::command]
pub(crate) async fn chat_task_push(
    app: AppHandle,
    state: State<'_, ChatState>,
    task_id: String,
    to: Option<Vec<String>>,
) -> Result<code::CodeTask, String> {
    let config = config_dir(&app)?;
    let to = block_in_place(|| code::push_agreed(&config, &task_id, to, false))?;
    stop_task_writers(&config, &state, &code::load_task(&config, &task_id)?).await?;
    let task = blocking(move || code::push(&config, &task_id, to)).await?;
    changed(&app, &task);
    Ok(task)
}

/// Commits on the task's branch that its remote does not have.
#[tauri::command]
pub(crate) async fn chat_task_unpushed(app: AppHandle, task_id: String) -> Result<u32, String> {
    let config = config_dir(&app)?;
    blocking(move || Ok(code::unpushed_of(&config, &task_id))).await
}

/// Reads the task's PR from its forge now; polling goes on while its CI runs.
#[tauri::command]
pub(crate) async fn chat_task_pr_refresh(
    app: AppHandle,
    task_id: String,
) -> Result<code::CodeTask, String> {
    let config = config_dir(&app)?;
    let task = blocking(move || code::refresh_pr(&config, &task_id, &Forges::default())).await?;
    changed(&app, &task);
    Ok(task)
}

/// The failing checks of the task's PR with the end of their logs, for "Corrigir CI".
#[tauri::command]
pub(crate) async fn chat_task_ci_failures(
    app: AppHandle,
    task_id: String,
) -> Result<code::CiFailures, String> {
    let config = config_dir(&app)?;
    blocking(move || code::ci_failures(&config, &task_id, &Forges::default())).await
}

/// "Fazer merge" with `method`: the open PR on its forge, else locally into the default branch.
#[tauri::command]
pub(crate) async fn chat_task_merge(
    app: AppHandle,
    state: State<'_, ChatState>,
    task_id: String,
    method: code::MergeMethod,
    revision: String,
) -> Result<code::CodeTask, String> {
    let config = config_dir(&app)?;
    stop_task_writers(&config, &state, &code::load_task(&config, &task_id)?).await?;
    let task = blocking(move || {
        code::merge_task(&config, &task_id, method, &Forges::default(), &revision)
    })
    .await?;
    changed(&app, &task);
    Ok(task)
}

/// Cleans up a merged task. With files of which no copy is kept it changes nothing and names them,
/// until called with `confirmed`.
#[tauri::command]
pub(crate) async fn chat_task_cleanup(
    app: AppHandle,
    state: State<'_, ChatState>,
    task_id: String,
    confirmed: bool,
    to: Option<Vec<String>>,
) -> Result<code::Cleanup, String> {
    let config = config_dir(&app)?;
    let to = block_in_place(|| code::push_agreed(&config, &task_id, to, true))?;
    stop_task_work(&state, &code::load_task(&config, &task_id)?)?;
    let id = task_id.clone();
    let done = blocking(move || code::cleanup_task(&config, &id, confirmed, to)).await?;
    if let Ok(task) = code::load_task(&config_dir(&app)?, &task_id) {
        changed(&app, &task);
    }
    super::code_commands::forget_built(&app);
    Ok(done)
}

/// Puts the task records right at start (orphans, branches merged outside the app) and polls
/// the PRs still open; returns what changed.
#[tauri::command]
pub(crate) async fn chat_task_reconcile(app: AppHandle) -> Result<Vec<code::Reconciled>, String> {
    let config = config_dir(&app)?;
    let dir = config.clone();
    let found = blocking(move || Ok(code::reconcile(&dir))).await?;
    for task in code::list_tasks(&config, None) {
        if found.iter().any(|r| r.task_id == task.id) || task.pr.is_some() {
            changed(&app, &task);
        }
    }
    Ok(found)
}

/// Forgets an orphaned task; its branch and chats stay.
#[tauri::command]
pub(crate) async fn chat_task_forget(app: AppHandle, task_id: String) -> Result<(), String> {
    let config = config_dir(&app)?;
    blocking(move || code::forget_task(&config, &task_id)).await
}

/// The external agents a new task can be run by now: ACP agents, then agent programs on `PATH`.
#[tauri::command]
pub(crate) fn chat_task_agents(
    app: AppHandle,
) -> Result<Vec<crate::chat::providers::ModelView>, String> {
    Ok(crate::chat::agent_process::available(&config_dir(&app)?))
}

/// Sets who runs a task: an external agent (a model reference from `chat_task_agents`), or
/// Cortex's own engine when `agent` is `None`.
#[tauri::command]
pub(crate) fn chat_task_set_agent(
    app: AppHandle,
    task_id: String,
    agent: Option<String>,
) -> Result<crate::chat::code::CodeTask, String> {
    let config = config_dir(&app)?;
    let task = crate::chat::code::set_task_agent(&config, &task_id, agent.as_deref())?;
    crate::chat::task_slots::announce(&app, &task);
    Ok(task)
}
