//! A project's plain-text copy and its source folders (R4.6): where the copy goes, turning it
//! on through the system picker and off, and picking a folder for the project's sources.

use super::*;
use crate::chat::project_folder;

/// Where project `project_id` keeps its plain-text copy on this computer, if it does (R4.6).
#[tauri::command]
pub(crate) fn chat_project_folder(
    app: AppHandle,
    project_id: String,
) -> Result<Option<project_folder::ProjectFolder>, String> {
    Ok(project_folder::folder(
        &config_dir(&app)?,
        &project_id,
    ))
}

/// "Save in a folder of my choice": the system picker, then the copy of the project's artifacts
/// in the folder picked. The window asked the person to confirm first; it never sends a path.
#[tauri::command]
pub(crate) async fn chat_choose_project_folder(
    app: AppHandle,
    project_id: String,
) -> Result<project_folder::FolderChoice, String> {
    use tauri_plugin_dialog::DialogExt;
    let Some(path) = crate::support::dialogs::pick_folder(
        app.dialog()
            .file()
            .set_title("Choose a folder for the plain-text copy"),
    )
    .await?
    else {
        return Ok(project_folder::FolderChoice::Cancelled);
    };
    let folder = path.into_path().map_err(|e| e.to_string())?;
    let dir = config_dir(&app)?;
    tokio::task::spawn_blocking(move || {
        project_folder::choose(&dir, &project_id, &folder)
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(String::from)
}

/// Turns project `project_id`'s plain-text copy off; the files already there stay.
#[tauri::command]
pub(crate) fn chat_stop_project_folder(app: AppHandle, project_id: String) -> Result<(), String> {
    project_folder::stop(&config_dir(&app)?, &project_id).map_err(String::from)
}

/// A folder for a project's sources, from the system picker; `None` when the person cancels.
#[tauri::command]
pub(crate) async fn chat_pick_source_folder(app: AppHandle) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let Some(path) = crate::support::dialogs::pick_folder(
        app.dialog().file().set_title("Choose a source folder"),
    )
    .await?
    else {
        return Ok(None);
    };
    let folder = path.into_path().map_err(|e| e.to_string())?;
    Ok(Some(folder.to_string_lossy().into_owned()))
}
