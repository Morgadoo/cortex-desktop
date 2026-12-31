//! Saves what a call would change in a chat's own folder before it is decided whether the call
//! asks (change `code-folder-restore-point`, D4): a delete runs without a card only once all that
//! is in the folder is saved, and what cannot be saved asks and says why. A code task's worktree
//! has its own restore points.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use cortex_kernel::approval::decide::{decide, Effect, NoPoint, Place, Raised, Reason, Verdict};

use super::admit::read;
use super::code_auto::resolved;
use super::facts::{self, Call};
use super::ApprovalMode;
use crate::chat::folder_points::holds_repository;
use crate::chat::turn::scope::current::Current;
use crate::tools::allowed_folder::AllowedFolder;
use crate::tools::connectors::bash::{added_folder, changed_folder};
use crate::tools::session_scope::{RootOrigin, Saving, SessionScope, Unsaved};

type Folders = Vec<(AllowedFolder, Arc<dyn Saving>)>;

/// `call` with what could be saved for it, and whether its command could change a repository that
/// is inside the folder.
pub(super) async fn before<'a>(call: &Call<'a>, turn: &SessionScope) -> Call<'a> {
    let call = saved(call, turn).await;
    Call {
        repository: could_change_a_repository(&call, turn).await,
        ..call
    }
}

/// Whether the command of `call` could change a repository that is inside the folder now. Looked at
/// again after a card, which may have waited while one was made there.
pub(super) async fn could_change_a_repository(call: &Call<'_>, turn: &SessionScope) -> bool {
    if call.repository || !facts::runs_command(call.tool) {
        return call.repository;
    }
    let (now, facts) = read(call, turn, None).await;
    // One left running does not count as reading elsewhere, but it changes nothing either.
    let line = call.input["command"].as_str().unwrap_or_default();
    let only_reads = call.input.get("script").is_none()
        && cortex_kernel::read_only::reads_only(line)
        && facts.place != Place::Host;
    let refused = matches!(decide(&facts), Verdict::Refuse(_));
    if refused || only_reads || matches!(facts.effect, Effect::Read | Effect::Note) {
        return false;
    }
    // On this computer a command reaches every repository, and the card for that says so. The yes
    // to change a folder added to the chat was given for isolated commands only.
    let added = added_folder(&now.scope);
    let folder = changed_folder(&now.scope).filter(|_| facts.place != Place::Host);
    repository_in(added.or(folder)).await
}

/// `call` with what could be saved for it. Only what would otherwise run is saved here: a card
/// may wait for hours, and what the person changes meanwhile is theirs.
async fn saved<'a>(call: &Call<'a>, turn: &SessionScope) -> Call<'a> {
    let call = &Call {
        restore_point: call.restore_point && in_worktree(call, turn),
        ..*call
    };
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
            Call {
                restore_point: unsaved.is_none(),
                unsaved: unsaved.and_then(no_point),
                ..*call
            }
        }
        Effect::Delete { restorable: true } => {
            let unsaved = files(call, &now, folders).await;
            Call {
                restore_point: unsaved == Ok(()),
                unsaved: unsaved.err().flatten(),
                ..*call
            }
        }
        // Also the app's own, which is then refused.
        Effect::Code if facts::runs_command(call.tool) && added.is_some() => {
            let unsaved = all(folders).await.err().and_then(no_point);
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

/// Whether the restore point of the task's worktree has all that `call` names. The file tool also
/// reaches the folders added to the chat, which it does not have; a command there does not.
fn in_worktree(call: &Call<'_>, turn: &SessionScope) -> bool {
    if call.tool.connector_id.as_deref() != Some("filesystem") {
        return true;
    }
    let mut roots = turn.roots.iter();
    let tree = roots.find(|root| root.origin == RootOrigin::Worktree);
    let (Some(first), Some(tree)) = (
        turn.roots.first(),
        tree.and_then(|root| resolved(&root.folder.path)),
    ) else {
        return false;
    };
    cortex_kernel::approval::code_auto::file_paths(call.input).all(|path| {
        resolved(&first.folder.path.join(path)).is_some_and(|path| path.starts_with(&tree))
    })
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

/// Whether a repository is inside the folder that a command can change. Only the folder's own
/// `.git` is kept from the commands: any other can be moved out of the way with the folder it is
/// in, and what is written there runs at the person's next commit, outside the isolation.
async fn repository_in(folder: Option<&Path>) -> bool {
    let Some(folder) = folder.map(Path::to_path_buf) else {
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

/// Saves the files that the file tool is about to delete. `Err`: not all of them could be, and why
/// where the person should know. One in a folder open to every chat is not saved.
async fn files(call: &Call<'_>, now: &Current, folders: Folders) -> Result<(), Option<NoPoint>> {
    let first = &now.scope.roots.first().ok_or(None)?.folder.path;
    let paths = cortex_kernel::approval::code_auto::file_paths(call.input);
    let paths: Vec<_> = paths.map(|path| first.join(path)).collect();
    let save = move || {
        let mut found: Vec<Vec<PathBuf>> = vec![Vec::new(); folders.len()];
        for path in paths {
            let path = resolved(&path).ok_or(None)?;
            let mut each = folders.iter().zip(&mut found);
            let inside = each.find_map(|((folder, _), files)| {
                Some((path.strip_prefix(&folder.path).ok()?.to_path_buf(), files))
            });
            let (file, files) = inside.ok_or(None)?;
            files.push(file);
        }
        for ((folder, saves), files) in folders.iter().zip(&found) {
            if !files.is_empty() {
                saves.try_changes(folder, files).map_err(Some)?;
            }
        }
        Ok(())
    };
    let done = tokio::task::spawn_blocking(save).await;
    let done: Result<(), Option<Unsaved>> = done.unwrap_or(Err(Some(Unsaved::Failed)));
    done.map_err(|why| why.and_then(no_point))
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

#[cfg(test)]
mod tests;
