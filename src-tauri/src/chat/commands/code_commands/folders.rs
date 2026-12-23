//! The folder that a Code chat's panels, the app's own work and `@` mentions open.

use tauri::AppHandle;

use crate::chat::store;

/// The folder of `conversation`, for the panels and the app's own work in it: refused when a link or
/// another folder is in its place, or while it is off.
pub(super) fn chat_folder(
    app: &AppHandle,
    conversation: &store::Conversation,
) -> Result<String, String> {
    let dir = conversation
        .workdir
        .as_deref()
        .ok_or("This conversation has no folder.")?;
    crate::chat::code::usable(&crate::settings::code_folders(app), dir).map_err(String::from)
}

/// `dir`, a chat's Code folder or one added to it, for `@` mentions.
pub(super) fn mention_folder(app: &AppHandle, dir: &str) -> Result<String, String> {
    use crate::tools::allowed_folder::{AllowedFolder, Refused};
    let dir = crate::chat::code::usable(&crate::settings::code_folders(app), dir)?;
    let folder = AllowedFolder::stored(dir.as_ref());
    match folder.check() {
        Err(why @ Refused::Replaced) => Err(why.to_string()),
        _ => Ok(dir),
    }
}
