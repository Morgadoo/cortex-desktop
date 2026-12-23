//! Going back in a chat's own folder (change `code-folder-restore-point`).

use std::path::Path;

use super::*;
use crate::chat::folder_points::{self, FolderPlan, WentBack};
use crate::chat::terminal::Terminals;
use crate::tools::allowed_folder::AllowedFolder;

const IN_USE: &str =
    "A chat is working in this folder. Wait for it to finish, or stop it, and try again.";

/// The folder of chat `id`, while the person still lets chats work in it.
fn folder_of(app: &AppHandle, dir: &Path, id: &str) -> Result<AllowedFolder, String> {
    let chat = store::load_conversation(dir, id)?;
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

/// Whether any chat has a reply or a command left running in `folder`, one around it or one in it.
fn in_use(dir: &Path, state: &ChatState, folder: &Path) -> bool {
    let mut working = crate::chat::live_runs::live_conversations(dir);
    working.extend(state.running_chats());
    working.extend(state.part::<Terminals>().chats_running());
    working.iter().any(|id| {
        // One that cannot be read may be working anywhere.
        let Ok(chat) = store::load_conversation(dir, store::owner_chat(id)) else {
            return true;
        };
        let mut folders = chat.workdir.iter().chain(&chat.folders).map(Path::new);
        folders.any(|other| meet(folder, other))
    })
}

/// What going back in the chat's folder to before its request `before` would do.
#[tauri::command]
pub(crate) async fn chat_folder_plan(
    app: AppHandle,
    id: String,
    before: u32,
) -> Result<FolderPlan, String> {
    let dir = config_dir(&app)?;
    let folder = folder_of(&app, &dir, &id)?;
    let plan = move || folder_points::plan_for(&dir, &folder, &id, before);
    let plan = tokio::task::spawn_blocking(plan).await;
    plan.map_err(|e| e.to_string())?.map_err(|e| e.to_string())
}

/// Goes back in the chat's folder to before its request `before`, at the `picked` paths.
#[tauri::command]
pub(crate) async fn chat_folder_go_back(
    app: AppHandle,
    id: String,
    before: u32,
    picked: Vec<folder_points::Place>,
) -> Result<WentBack, String> {
    let dir = config_dir(&app)?;
    let folder = folder_of(&app, &dir, &id)?;
    let work = move || {
        if in_use(&dir, &app.state::<ChatState>(), &folder.path) {
            return Err(IN_USE.to_string());
        }
        let picked = picked.into_iter().map(|place| place.0).collect();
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
