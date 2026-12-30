//! `request_capability` with a folder: the chat asks to change files in a folder that the person
//! added to it (change `code-folder-restore-point`, D9). The yes is kept for this chat and this
//! folder, and read again at each call.

use std::ffi::OsStr;
use std::path::Path;

use super::*;
use crate::chat::{folder_points, grants, script_tools};
use crate::tools::allowed_folder::{AllowedFolder, Mark};
use crate::tools::session_scope::RootOrigin;

pub(super) async fn ask(r: &Runner<'_>, arguments: Value) -> tools::Outcome {
    let refuse = |text: &str| tools::Outcome::err(text);
    let runs = (r.host.chat_state()).part::<crate::chat::scheduled_runs::ScheduledRuns>();
    if runs.unattended(store::owner_chat(r.id)) {
        return refuse(
            "A routine cannot be allowed to change a folder added to its chat. Say in your answer \
             what you would change.",
        );
    }
    let named = arguments["folder"].as_str().unwrap_or_default();
    let mut added = (r.scope.roots.iter()).filter(|root| root.origin == RootOrigin::AddedToChat);
    let named = AllowedFolder::stored(Path::new(named.trim())).path;
    let Some(root) = added.find(|root| named.starts_with(&root.folder.path)) else {
        return refuse(
            "Only a folder that the user added to this chat can be asked for. They add one with + \
             in the message box; it counts from their next message.",
        );
    };
    if root.write {
        return tools::Outcome::ok(
            "This chat may already change files in that folder.".to_string(),
        );
    }
    let folder = AllowedFolder {
        mark: Mark::of(&root.folder.path),
        ..root.folder.clone()
    };
    if let Err(why) = folder.check() {
        return refuse(&why.to_string());
    }
    if too_wide(&folder.path, r.config_dir) {
        return refuse(
            "That folder holds the settings of the user's programs, so a chat cannot be allowed to \
             change it. Ask the user to add the folder inside it that the task is about.",
        );
    }
    let card = async {
        let counted = folder.clone();
        let all = tokio::task::spawn_blocking(move || folder_points::fits(&counted)).await;
        Ok(serde_json::json!({
            "changeFolder": folder.path,
            "undoesCommands": all.unwrap_or(false),
            "reason": arguments.get("reason"),
        }))
    };
    let name = script_tools::REQUEST_CAPABILITY;
    if let Err(told) = r.admitted_with(name, &arguments, Box::pin(card)).await {
        return told;
    }
    // The card may have waited for hours.
    if let Err(why) = folder.check() {
        return refuse(&why.to_string());
    }
    let (chat, agent) = (store::owner_chat(r.id), r.agent.map(|a| a.name.as_str()));
    match grants::allow_changes(r.config_dir, chat, &folder, agent) {
        Ok(()) => tools::Outcome::ok(format!(
            "This chat may now change files in {} until the user takes that back.",
            folder.path.display()
        )),
        Err(e) => refuse(&e.to_string()),
    }
}

/// Whether what is written in `folder` can run by itself later: the person's home folder is in it,
/// it is among the folders of the home where programs keep their settings, or it is in or around
/// Cortex's own.
fn too_wide(folder: &Path, config_dir: &Path) -> bool {
    let real = |path: &Path| path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let folder = real(folder);
    let home = dirs::home_dir().map(|home| real(&home));
    let overlaps = |own: &Path| own.starts_with(&folder) || folder.starts_with(own);
    home.is_some_and(|home| holds_settings(&folder, &home))
        || (saving::cortex_folders(config_dir).iter()).any(|own| overlaps(&real(own)))
}

fn holds_settings(folder: &Path, home: &Path) -> bool {
    let first = folder
        .strip_prefix(home)
        .ok()
        .and_then(|rest| rest.iter().next());
    home.starts_with(folder) || first.is_some_and(for_programs)
}

/// Whether the folder `name` of a home is where programs keep their settings, some of which start
/// by themselves: the hidden ones, and those of macOS and Windows.
fn for_programs(name: &OsStr) -> bool {
    name.as_encoded_bytes().starts_with(b".")
        || (cfg!(target_os = "macos") && name.eq_ignore_ascii_case("Library"))
        || (cfg!(windows) && name.eq_ignore_ascii_case("AppData"))
}

#[test]
fn the_home_and_its_hidden_folders_hold_settings() {
    let home = Path::new("/home/someone");
    let holds = |folder: &str| holds_settings(Path::new(folder), home);
    assert!(holds("/") && holds("/home") && holds("/home/someone"));
    assert!(holds("/home/someone/.config") && holds("/home/someone/.local/bin"));
    assert!(!holds("/home/someone/Notes") && !holds("/home/someone/Notes/.obsidian"));
    assert!(!holds("/media/disk/Notes"));
    let mac = holds("/home/someone/Library/LaunchAgents");
    assert_eq!(mac, cfg!(target_os = "macos"));
    assert_eq!(holds("/home/someone/AppData/Roaming"), cfg!(windows));
}
