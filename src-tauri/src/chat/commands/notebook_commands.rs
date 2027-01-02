//! A project's notebook (R4.3): the Notebook tab's view, edit, history and "Update now", and what a project chat uses from its project (its "Using:" line).

use super::*;
use crate::chat::artifacts::ArtifactStore;
use crate::chat::project_notebook::stored as notebook;

/// The project `id`, or an error the window shows.
fn project_named(dir: &std::path::Path, id: &str) -> Result<Project, String> {
    store::load_projects(dir)
        .into_iter()
        .find(|p| p.id == id)
        .ok_or_else(|| "There is no such project.".to_string())
}

/// The project's notebook as its tab shows it; `None` when it has none yet.
#[tauri::command]
pub(crate) fn chat_project_notebook(
    app: AppHandle,
    project_id: String,
) -> Result<Option<notebook::View>, String> {
    let dir = config_dir(&app)?;
    project_named(&dir, &project_id)?;
    Ok(notebook::load(&ArtifactStore::local(&dir), &project_id)?
        .as_ref()
        .map(notebook::view))
}

/// Who may read the project's notebook, decisions or tasks (R5.10); for an empty id, the person's own list.
#[tauri::command]
pub(crate) fn chat_project_marks(
    app: AppHandle,
    project_id: String,
    kind: cortex_artifacts::ArtifactType,
) -> Result<crate::chat::project_marks::ProjectMarks, String> {
    let dir = config_dir(&app)?;
    Ok(crate::chat::project_marks::marks(&dir, &project_id, kind)?)
}

/// The text of version `number` (1 for the first) of the project's notebook.
#[tauri::command]
pub(crate) fn chat_project_notebook_version(
    app: AppHandle,
    project_id: String,
    number: usize,
) -> Result<String, String> {
    let dir = config_dir(&app)?;
    let artifacts = ArtifactStore::local(&dir);
    let envelope = notebook::find(&artifacts, &project_id)
        .ok_or_else(|| "This project has no notebook.".to_string())?;
    Ok(notebook::version_text(&artifacts, &envelope, number)?)
}

/// Saves the person's edit of the notebook (creating it on the first save): one version, none
/// when the text is unchanged.
#[tauri::command]
pub(crate) fn chat_save_project_notebook(
    app: AppHandle,
    project_id: String,
    markdown: String,
    expected: Option<String>,
) -> Result<Option<notebook::View>, String> {
    let dir = config_dir(&app)?;
    let project = project_named(&dir, &project_id)?;
    let artifacts = ArtifactStore::local(&dir);
    notebook::check_expected(&artifacts, &project_id, expected.as_deref())?;
    notebook::save_by_person(&artifacts, &project, &markdown)?;
    Ok(notebook::load(&artifacts, &project_id)?
        .as_ref()
        .map(notebook::view))
}

/// Makes version `number` of the notebook current again, as a new version.
#[tauri::command]
pub(crate) fn chat_restore_project_notebook(
    app: AppHandle,
    project_id: String,
    number: usize,
    expected: Option<String>,
) -> Result<Option<notebook::View>, String> {
    let dir = config_dir(&app)?;
    let project = project_named(&dir, &project_id)?;
    let artifacts = ArtifactStore::local(&dir);
    notebook::check_expected(&artifacts, &project_id, expected.as_deref())?;
    notebook::restore(&artifacts, &project, number)?;
    Ok(notebook::load(&artifacts, &project_id)?
        .as_ref()
        .map(notebook::view))
}

/// "Update now": consolidates the notebook from every chat that shares with the project, at
/// once, and returns it.
#[tauri::command]
pub(crate) async fn chat_refresh_project_notebook(
    app: AppHandle,
    project_id: String,
) -> Result<Option<notebook::View>, String> {
    let host = crate::chat::host::TauriHost::new(app);
    let head = engine::notebook::run(&host, &project_id, engine::notebook::Mode::All, None).await?;
    Ok(head.as_ref().map(notebook::view))
}

/// What the chat `conversation_id` of the project uses from it now, as its next turn will: the
/// chat's "Using:" line. A new chat (no id yet) uses what any chat of the project would.
#[tauri::command]
pub(crate) fn chat_project_context(
    app: AppHandle,
    project_id: String,
    conversation_id: Option<String>,
) -> Result<crate::chat::project_notebook::ContextInUse, String> {
    let dir = config_dir(&app)?;
    let project = project_named(&dir, &project_id)?;
    let id = conversation_id.unwrap_or_default();
    let model = store::list_conversations(&dir)
        .into_iter()
        .find(|c| c.id == id)
        .and_then(|c| c.model)
        .unwrap_or_default();
    let cache = app
        .state::<ChatState>()
        .part::<crate::chat::turn::state_cache::TurnStateCache>();
    let state = cache.at(&dir);
    let gate = crate::chat::artifact_gate::Gate::for_model(&dir, &model);
    Ok(engine::notebook::project_context(&state, &project, &id, &model, &gate).used)
}
