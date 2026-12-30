//! Saves what a call would change in a chat's own folder before it is decided whether the call
//! asks (change `code-folder-restore-point`, D4): a delete runs without a card only once all that
//! is in the folder is saved, and what cannot be saved asks and says why. A code task's worktree
//! has its own restore points.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use cortex_kernel::approval::decide::{decide, Effect, NoPoint, Raised, Reason, Verdict};

use super::admit::read;
use super::code_auto::resolved;
use super::facts::{self, Call};
use super::ApprovalMode;
use crate::chat::folder_points::holds_repository;
use crate::chat::turn::scope::current::Current;
use crate::tools::allowed_folder::AllowedFolder;
use crate::tools::connectors::bash::added_folder;
use crate::tools::session_scope::{Saving, SessionScope, Unsaved};

type Folders = Vec<(AllowedFolder, Arc<dyn Saving>)>;

/// `call` with what could be saved for it. Only what would otherwise run is saved here: a card
/// may wait for hours, and what the person changes meanwhile is theirs.
pub(super) async fn before<'a>(call: &Call<'a>, turn: &SessionScope) -> Call<'a> {
    if turn.saves.is_none() || call.restore_point {
        return *call;
    }
    let undone = Call {
        restore_point: true,
        ..*call
    };
    let (now, facts) = read(&undone, turn, None).await;
    if decide(&facts) != Verdict::Run {
        return *call;
    }
    let folders: Folders = (now.scope.roots.iter())
        .filter_map(|root| {
            let saves = now.scope.saves_in(&root.folder.path)?;
            Some((root.folder.clone(), saves.clone()))
        })
        .collect();
    // Automatic promises that what runs alone can be undone, and so does the card with which the
    // person let the chat change a folder, in every mode.
    let added = added_folder(&now.scope);
    let asks = !call.quiet && (call.mode == ApprovalMode::Auto || added.is_some());
    match facts.effect {
        Effect::Delete { restorable: true } if facts::runs_command(call.tool) => {
            if !facts::deletes_only_in(call, &now, facts.place, &folders_of(&folders)) {
                return *call;
            }
            let unsaved = all(folders).await.err();
            let repository = unsaved.is_none() && repository_in(added).await;
            Call {
                restore_point: unsaved.is_none() && !repository,
                unsaved: unsaved
                    .and_then(no_point)
                    .or(repository.then_some(NoPoint::Repository)),
                ..*call
            }
        }
        // Also the app's own, which is then refused.
        Effect::Code if facts::runs_command(call.tool) && added.is_some() => {
            let unsaved = match all(folders).await {
                Err(why) => no_point(why),
                Ok(()) => (repository_in(added).await).then_some(NoPoint::Repository),
            };
            Call { unsaved, ..*call }
        }
        Effect::Change { undo: false }
            if asks && call.tool.connector_id.as_deref() == Some("filesystem") =>
        {
            Call {
                unsaved: file(call, &now, folders).await,
                ..*call
            }
        }
        _ => *call,
    }
}

/// Keeps the person's yes to a card about space for the rest of the request.
pub(super) fn allowed(turn: &SessionScope, asked: Verdict) {
    let no_room = Reason::Raised(Raised::NoRestorePoint(NoPoint::NoRoom));
    if let (Verdict::Ask { reason, .. }, Some(saves)) = (asked, &turn.saves) {
        if reason == no_room {
            saves.0.go_on();
        }
    }
}

fn folders_of(folders: &Folders) -> Vec<PathBuf> {
    folders
        .iter()
        .map(|(folder, _)| folder.path.clone())
        .collect()
}

/// Whether a repository is inside the folder that the person let the chat change. Only its own
/// `.git` is kept from the commands: any other can be moved out of the way with the folder it is
/// in, and what is written there runs at the person's next commit, outside the isolation.
async fn repository_in(added: Option<&Path>) -> bool {
    let Some(folder) = added.map(Path::to_path_buf) else {
        return false;
    };
    let looked = tokio::task::spawn_blocking(move || holds_repository(&folder)).await;
    looked.unwrap_or(true)
}

/// Saves all that is in `folders`.
async fn all(folders: Folders) -> Result<(), Unsaved> {
    let save = move || {
        folders
            .iter()
            .try_for_each(|(folder, saves)| saves.try_command(folder))
    };
    let done = tokio::task::spawn_blocking(save).await;
    done.unwrap_or(Err(Unsaved::Failed))
}

/// Saves the file that the file tool is about to write; why not, where the person should know.
async fn file(call: &Call<'_>, now: &Current, folders: Folders) -> Option<NoPoint> {
    let first = now.scope.roots.first()?.folder.path.clone();
    let path = first.join(call.input["path"].as_str()?);
    let save = move || {
        let path = resolved(&path).filter(|path| !path.is_dir())?;
        let (folder, saves) = folders.iter().find(|(f, _)| path.starts_with(&f.path))?;
        let file = path.strip_prefix(&folder.path).ok()?;
        let why = saves.try_change(folder, file).err()?;
        (why != Unsaved::NoRoom || !saves.goes_on()).then_some(why)
    };
    let done = tokio::task::spawn_blocking(save).await;
    done.unwrap_or(Some(Unsaved::Failed)).and_then(no_point)
}

fn no_point(why: Unsaved) -> Option<NoPoint> {
    Some(match why {
        Unsaved::FolderTooBig => NoPoint::FolderTooBig,
        Unsaved::FileTooBig => NoPoint::FileTooBig,
        Unsaved::NoRoom => NoPoint::NoRoom,
        Unsaved::Unreadable => NoPoint::Unreadable,
        Unsaved::LeftOut => NoPoint::LeftOut,
        Unsaved::Skipped => NoPoint::Skipped,
        Unsaved::Failed => NoPoint::Failed,
        Unsaved::Stopped => return None,
    })
}
