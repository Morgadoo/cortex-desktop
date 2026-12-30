//! Going back in a chat's own folder (change `code-folder-restore-point`).

use std::path::Path;

use super::*;
use crate::chat::folder_points::{
    self, FolderPick, FolderPlan, FolderPoint, FolderPointsTotal, WentBack,
};
use crate::chat::terminal::Terminals;
use crate::tools::allowed_folder::AllowedFolder;

const IN_USE: &str =
    "A chat is working in this folder. Wait for it to finish, or stop it, and try again.";

/// The folder of chat `id`, while the person still lets chats work in it; or `added`, one they
/// added to it, also after they took back that the chat may change it: going back is theirs.
fn folder_of(
    app: &AppHandle,
    dir: &Path,
    id: &str,
    added: Option<&str>,
) -> Result<AllowedFolder, String> {
    let chat = store::load_conversation(dir, id)?;
    if let Some(added) = added {
        let mut folders = chat.folders.iter();
        let folder = folders.find(|folder| *folder == added);
        let folder = folder.ok_or("This folder is not one of the chat's.")?;
        return Ok(AllowedFolder::stored(folder.as_ref()));
    }
    let own = chat.workdir.as_deref().map(Path::new);
    crate::settings::code_folders(app)
        .into_iter()
        .find(|folder| own == Some(folder.path.as_path()))
        .ok_or_else(|| "This chat has no folder that Cortex may change.".into())
}

/// Whether one of the folders contains the other.
fn meet(one: &Path, other: &Path) -> bool {
    one.starts_with(other) || other.starts_with(one)
}

/// The chats that have a reply or a command left running.
fn working(dir: &Path, state: &ChatState) -> Vec<String> {
    let mut working: Vec<String> = Vec::new();
    working.extend(crate::chat::live_runs::live_conversations(dir));
    working.extend(state.running_chats());
    working.extend(state.part::<Terminals>().chats_running());
    working
}

/// Whether chat `id` works now, itself or through a worker.
fn works(dir: &Path, state: &ChatState, id: &str) -> bool {
    let all = working(dir, state);
    all.iter().any(|other| store::owner_chat(other) == id)
}

/// Whether any chat has a reply or a command left running in `folder`, one around it or one in it.
fn in_use(dir: &Path, state: &ChatState, folder: &Path) -> bool {
    working(dir, state).iter().any(|id| {
        // One that cannot be read may be working anywhere.
        let Ok(chat) = store::load_conversation(dir, store::owner_chat(id)) else {
            return true;
        };
        let mut folders = chat.workdir.iter().chain(&chat.folders).map(Path::new);
        folders.any(|other| meet(folder, other))
    })
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, folder_points::NotSaved> + Send + 'static,
) -> Result<T, String> {
    let done = tokio::task::spawn_blocking(work).await;
    done.map_err(|e| e.to_string())?.map_err(|e| e.to_string())
}

/// Goes on without waiting for the restore point that the chat's request saves now.
#[tauri::command]
pub(crate) fn chat_folder_point_skip(state: State<'_, ChatState>, id: String) -> bool {
    crate::chat::engine::go_without(&state, &id)
}

/// The points of the chat's own folder, the newest first.
#[tauri::command]
pub(crate) async fn chat_folder_points(
    app: AppHandle,
    id: String,
    added: Option<String>,
) -> Result<Vec<FolderPoint>, String> {
    let dir = config_dir(&app)?;
    let folder = folder_of(&app, &dir, &id, added.as_deref())?;
    blocking(move || folder_points::list(&dir, &folder, &id)).await
}

/// Deletes one point of the chat's own folder, and leaves the folder as it is.
#[tauri::command]
pub(crate) async fn chat_folder_point_delete(
    app: AppHandle,
    id: String,
    n: u32,
    added: Option<String>,
) -> Result<(), String> {
    let dir = config_dir(&app)?;
    let folder = folder_of(&app, &dir, &id, added.as_deref())?;
    if works(&dir, &app.state::<ChatState>(), &id) {
        return Err(IN_USE.into());
    }
    blocking(move || folder_points::delete(&dir, &folder, &id, n)).await
}

/// How many points all chats have, and what they take on the disk.
#[tauri::command]
pub(crate) async fn chat_folder_points_total(app: AppHandle) -> Result<FolderPointsTotal, String> {
    let dir = config_dir(&app)?;
    blocking(move || folder_points::total(&dir)).await
}

/// Deletes the points of all chats that do not work now, and says what is left.
#[tauri::command]
pub(crate) async fn chat_folder_points_delete_all(
    app: AppHandle,
) -> Result<FolderPointsTotal, String> {
    let dir = config_dir(&app)?;
    blocking(move || {
        folder_points::delete_all(&dir, &|id| works(&dir, &app.state::<ChatState>(), id));
        folder_points::total(&dir)
    })
    .await
}

/// What going back in the chat's folder to before its request `before` would do.
#[tauri::command]
pub(crate) async fn chat_folder_plan(
    app: AppHandle,
    id: String,
    before: u32,
    added: Option<String>,
) -> Result<FolderPlan, String> {
    let dir = config_dir(&app)?;
    let folder = folder_of(&app, &dir, &id, added.as_deref())?;
    blocking(move || folder_points::plan_for(&dir, &folder, &id, before)).await
}

/// Goes back in the chat's folder to before its request `before`, at the `picked` paths.
#[tauri::command]
pub(crate) async fn chat_folder_go_back(
    app: AppHandle,
    id: String,
    before: u32,
    picked: Vec<FolderPick>,
    added: Option<String>,
) -> Result<WentBack, String> {
    let dir = config_dir(&app)?;
    let folder = folder_of(&app, &dir, &id, added.as_deref())?;
    let work = move || {
        if in_use(&dir, &app.state::<ChatState>(), &folder.path) {
            return Err(IN_USE.to_string());
        }
        let settings = Default::default();
        folder_points::go_back(&dir, &folder, &id, before, &picked, &settings)
            .map_err(|e| e.to_string())
    };
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_is_in_use_by_a_chat_in_it_or_around_it() {
        let data = tempfile::tempdir().unwrap();
        let state = ChatState::default();
        let mut chat = store::Conversation::new("busy".into(), None, None);
        chat.workdir = Some("/work/project".into());
        store::save_conversation(data.path(), &chat).unwrap();
        let used = |folder: &str| in_use(data.path(), &state, Path::new(folder));
        assert!(!used("/work/project"));
        let _turn = state.begin("busy").unwrap();
        assert!(used("/work/project"));
        assert!(used("/work"));
        assert!(used("/work/project/part"));
        assert!(!used("/work/project-2"));
    }
}
