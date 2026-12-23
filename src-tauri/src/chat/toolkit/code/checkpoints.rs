//! Restore points of a code task's worktree (report 08 §5.2, "checkpoints sem tocar no ramo"): a
//! commit of every file git does not ignore, untracked ones included, kept under
//! `refs/cortex/checkpoints/<task_id>/<n>` and on no branch. Made before each agent turn that
//! edits files and on demand; "Go back here" makes the files those of a point, and a file or one
//! hunk can go back to the left side of the diff shown. Each of those first makes a point of the
//! current state, so it can be undone. HEAD, the index and the branch's commits are never
//! written, and only a task's linked worktree is ever changed, never the main checkout.

use std::path::{Component, Path, PathBuf};

use chrono::{DateTime, TimeZone, Utc};
use serde::{Deserialize, Serialize};

use super::worktrees::{run, run_input};
use super::{CodeTask, TaskState};
use crate::chat::error::ChatError;
use crate::chat::store;
use crate::support::folder::Folder;

/// Where points go, one folder of refs per task.
const REFS: &str = "refs/cortex/checkpoints";
/// Points kept per task unless the user chose otherwise, and the bounds of that choice.
pub const DEFAULT_KEEP: u32 = 20;
const MIN_KEEP: u32 = 5;
const MAX_KEEP: u32 = 200;

/// Why a point was made.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum CheckpointKind {
    /// Before an agent turn that edits files.
    Turn,
    /// The user asked for it.
    Manual,
    /// Before going back or reverting, so that can be undone.
    Undo,
}

impl CheckpointKind {
    fn as_str(self) -> &'static str {
        match self {
            Self::Turn => "turn",
            Self::Manual => "manual",
            Self::Undo => "undo",
        }
    }

    fn parse(text: &str) -> Self {
        match text {
            "turn" => Self::Turn,
            "undo" => Self::Undo,
            _ => Self::Manual,
        }
    }
}

/// One restore point of a task.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct Checkpoint {
    /// Its number in the task, the last part of its ref; never reused while points exist.
    pub n: u32,
    pub commit: String,
    pub at: DateTime<Utc>,
    pub kind: CheckpointKind,
    /// For a turn's point, the turn it was made before (the chat's user messages, counted from 1).
    pub turn: Option<u32>,
    /// The chat whose turn it was made before, or where the user made it.
    pub conversation: Option<String>,
}

/// A point asked for, and whether it is new: one with the same files as the newest point is not
/// made again, and that one comes back instead.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct Made {
    pub checkpoint: Checkpoint,
    pub created: bool,
}

/// What a file or hunk goes back to: the left side of the diff the panel shows.
#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", tag = "kind")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum RevertTo {
    /// The branch's last commit ("Uncommitted").
    Head,
    /// The task's base commit ("Branch").
    Base,
    /// A restore point ("Restore points").
    Point { n: u32 },
}

/// The user's choice of how many points each task keeps.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct CheckpointSettings {
    pub keep: u32,
}

impl Default for CheckpointSettings {
    fn default() -> Self {
        Self { keep: DEFAULT_KEEP }
    }
}

fn settings_path(config_dir: &Path) -> PathBuf {
    store::chat_dir(config_dir).join("checkpoints.json")
}

/// How many points each task keeps, within bounds.
pub(in crate::chat) fn checkpoint_settings(config_dir: &Path) -> CheckpointSettings {
    let stored: CheckpointSettings =
        store::read_json(&settings_path(config_dir)).unwrap_or_default();
    CheckpointSettings {
        keep: stored.keep.clamp(MIN_KEEP, MAX_KEEP),
    }
}

pub(in crate::chat) fn save_checkpoint_settings(
    config_dir: &Path,
    keep: u32,
) -> Result<(), ChatError> {
    let value = CheckpointSettings {
        keep: keep.clamp(MIN_KEEP, MAX_KEEP),
    };
    Ok(store::write_json(&settings_path(config_dir), &value)?)
}

// --- Git: capturing, committing, listing ---------------------------------------------------

/// The worktree's own git folder, absolute.
pub(super) fn git_dir(dir: &Path) -> Result<PathBuf, ChatError> {
    Ok(dir.join(run(dir, &["rev-parse", "--git-dir"], &[])?.trim()))
}

/// When the index at `path` was written.
fn written(path: &Path) -> Result<std::time::SystemTime, ChatError> {
    let meta = std::fs::metadata(path);
    meta.and_then(|m| m.modified()).map_err(ChatError::internal)
}

/// A temporary index in the worktree's git folder, removed when dropped.
pub(super) struct TempIndex(PathBuf);

impl TempIndex {
    fn new(dir: &Path) -> Result<Self, ChatError> {
        let name = format!("cortex-index-{}", uuid::Uuid::new_v4().simple());
        Ok(Self(git_dir(dir)?.join(name)))
    }

    /// One that starts as the real index is, or holds what HEAD does where there is none.
    pub(super) fn copy(dir: &Path) -> Result<Self, ChatError> {
        let index = Self::new(dir)?;
        let real = git_dir(dir)?.join("index");
        if real.is_file() {
            std::fs::copy(&real, &index.0).map_err(ChatError::internal)?;
            index.written(written(&real)?)?;
        } else if head(dir).is_some() {
            run(dir, &["read-tree", "HEAD"], &index.env())?;
        }
        Ok(index)
    }

    /// Runs `git`, which writes this index without seeing the files, and gives the index back
    /// the time it had.
    pub(super) fn unseen<T>(
        &self,
        git: impl FnOnce() -> Result<T, ChatError>,
    ) -> Result<T, ChatError> {
        let before = written(&self.0)?;
        let made = git()?;
        self.written(before)?;
        Ok(made)
    }

    /// Keeps `at` as the time of this index, when its files were last looked at: git rehashes an
    /// entry written in the same second as the index ("racily clean"), and an index stamped now
    /// would let a same-size edit made in that second pass as unchanged.
    fn written(&self, at: std::time::SystemTime) -> Result<(), ChatError> {
        std::fs::File::options()
            .write(true)
            .open(&self.0)
            .and_then(|f| f.set_modified(at))
            .map_err(ChatError::internal)
    }

    /// Makes this the real index.
    pub(super) fn keep(self, dir: &Path) -> Result<(), ChatError> {
        std::fs::rename(&self.0, git_dir(dir)?.join("index")).map_err(ChatError::internal)
    }

    pub(super) fn env(&self) -> [(&'static str, &std::ffi::OsStr); 1] {
        [("GIT_INDEX_FILE", self.0.as_os_str())]
    }
}

impl Drop for TempIndex {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
        let _ = std::fs::remove_file(self.0.with_extension("lock"));
    }
}

fn head(dir: &Path) -> Option<String> {
    run(
        dir,
        &["rev-parse", "--verify", "--quiet", "HEAD^{commit}"],
        &[],
    )
    .ok()
    .map(|h| h.trim().to_string())
    .filter(|h| !h.is_empty())
}

/// The tree of every file in `dir` that git does not ignore, as it is in the folder, untracked
/// files included; written to git's objects without touching the index, HEAD or the files. The
/// temporary index starts from a copy of the real one, whose cached file stats spare hashing
/// files that did not change.
pub(in crate::chat) fn capture(dir: &Path) -> Result<String, ChatError> {
    let index = TempIndex::copy(dir)?;
    let env = index.env();
    super::apart(dir, &env)?.stage_rest("-A", &|args| run(dir, args, &env))?;
    Ok(run(dir, &["write-tree"], &env)?.trim().to_string())
}

/// A commit of `tree` on top of HEAD (none without one), by the app rather than the user, so it
/// works without a git identity. On no branch: the caller points a ref of its own at it.
pub(super) fn commit_tree(dir: &Path, tree: &str, message: &str) -> Result<String, ChatError> {
    let name = std::ffi::OsStr::new("Cortex");
    let email = std::ffi::OsStr::new("cortex@localhost");
    let parent = head(dir);
    let mut args = vec!["commit-tree", tree];
    if let Some(parent) = parent.as_deref() {
        args.extend(["-p", parent]);
    }
    args.extend(["-m", message]);
    Ok(run(
        dir,
        &args,
        &[
            ("GIT_AUTHOR_NAME", name),
            ("GIT_AUTHOR_EMAIL", email),
            ("GIT_COMMITTER_NAME", name),
            ("GIT_COMMITTER_EMAIL", email),
        ],
    )?
    .trim()
    .to_string())
}

fn ref_name(key: &str, n: u32) -> String {
    format!("{REFS}/{key}/{n}")
}

/// The task's points, newest first.
fn list(dir: &Path, key: &str) -> Result<Vec<Checkpoint>, ChatError> {
    let out = run(
        dir,
        &[
            "for-each-ref",
            "--format=%(refname)%00%(objectname)%00%(committerdate:unix)%00%(contents:body)%01",
            &format!("{REFS}/{key}/"),
        ],
        &[],
    )?;
    let mut points: Vec<Checkpoint> = out
        .split('\u{1}')
        .filter_map(|record| {
            let mut fields = record.trim_start_matches('\n').split('\0');
            let name = fields.next()?;
            let commit = fields.next()?.to_string();
            let at = fields.next()?.trim().parse::<i64>().ok()?;
            let body = fields.next().unwrap_or_default();
            let n = name.rsplit('/').next()?.parse().ok()?;
            let field = |key: &str| {
                body.lines()
                    .find_map(|line| line.strip_prefix(key)?.strip_prefix(": "))
                    .map(str::trim)
                    .filter(|v| !v.is_empty())
            };
            Some(Checkpoint {
                n,
                commit,
                at: Utc.timestamp_opt(at, 0).single()?,
                kind: CheckpointKind::parse(field("kind").unwrap_or_default()),
                turn: field("turn").and_then(|t| t.parse().ok()),
                conversation: field("conversation").map(str::to_string),
            })
        })
        .collect();
    points.sort_by_key(|p| std::cmp::Reverse(p.n));
    Ok(points)
}

fn find(dir: &Path, key: &str, n: u32) -> Result<Checkpoint, ChatError> {
    list(dir, key)?
        .into_iter()
        .find(|p| p.n == n)
        .ok_or_else(|| ChatError::Invalid("That restore point no longer exists.".into()))
}

fn tree_of(dir: &Path, commit: &str) -> Result<String, ChatError> {
    Ok(
        run(dir, &["rev-parse", &format!("{commit}^{{tree}}")], &[])?
            .trim()
            .to_string(),
    )
}

/// A point of the folder as it is now, unless the newest point already has the same files.
fn create(
    dir: &Path,
    key: &str,
    kind: CheckpointKind,
    turn: Option<u32>,
    conversation: Option<&str>,
) -> Result<Made, ChatError> {
    let points = list(dir, key)?;
    let tree = capture(dir)?;
    if let Some(newest) = points.first() {
        if tree_of(dir, &newest.commit)? == tree {
            return Ok(Made {
                checkpoint: newest.clone(),
                created: false,
            });
        }
    }
    let mut message = format!("Cortex restore point\n\nkind: {}\n", kind.as_str());
    if let Some(turn) = turn {
        message.push_str(&format!("turn: {turn}\n"));
    }
    if let Some(conversation) = conversation {
        message.push_str(&format!("conversation: {conversation}\n"));
    }
    let commit = commit_tree(dir, &tree, &message)?;
    let n = points.first().map_or(1, |p| p.n + 1);
    // Only if the ref does not exist yet: two points made at once never overwrite each other.
    run(dir, &["update-ref", &ref_name(key, n), &commit, ""], &[])?;
    Ok(Made {
        checkpoint: find(dir, key, n)?,
        created: true,
    })
}

/// Deletes the task's points beyond the newest `keep`.
fn prune(dir: &Path, key: &str, keep: u32) -> Result<(), ChatError> {
    for old in list(dir, key)?.iter().skip(keep as usize) {
        run(dir, &["update-ref", "-d", &ref_name(key, old.n)], &[])?;
    }
    Ok(())
}

/// Deletes every point of the task `key` (it ended); returns how many there were. `dir` is the
/// repository or any of its worktrees: they share refs.
pub(super) fn delete_points(dir: &Path, key: &str) -> Result<u32, ChatError> {
    let names = run(
        dir,
        &[
            "for-each-ref",
            "--format=%(refname)",
            &format!("{REFS}/{key}/"),
        ],
        &[],
    )?;
    let mut deleted = 0;
    for name in names.lines().filter(|n| !n.trim().is_empty()) {
        run(dir, &["update-ref", "-d", name.trim()], &[])?;
        deleted += 1;
    }
    Ok(deleted)
}

// --- Changing files ------------------------------------------------------------------------

/// A path git gave, checked to stay inside the folder before anything is written or removed.
fn inside(path: &str) -> Result<&Path, ChatError> {
    let p = Path::new(path);
    if path.is_empty() || !p.components().all(|c| matches!(c, Component::Normal(_))) {
        return Err(ChatError::Invalid(format!("Unexpected path {path}.")));
    }
    Ok(p)
}

/// Removes a file of the folder, and the folders it leaves empty up to the folder itself.
fn remove(dir: &Path, path: &str) -> Result<(), ChatError> {
    let path = inside(path)?;
    dir.canonicalize()
        .and_then(|dir| Folder::open(&dir)?.remove_file(path))
        .map_err(ChatError::internal)
}

/// Writes `paths` into the folder as `commit` has them, through a temporary index, so the real
/// index stays as it is.
pub(super) fn write_from(dir: &Path, commit: &str, paths: &[&str]) -> Result<(), ChatError> {
    if paths.is_empty() {
        return Ok(());
    }
    for path in paths {
        inside(path)?;
    }
    let index = TempIndex::new(dir)?;
    let env = index.env();
    run(dir, &["read-tree", commit], &env)?;
    let list = paths.join("\0");
    run_input(
        dir,
        &["checkout-index", "-f", "-z", "--stdin"],
        &env,
        Some(list.as_bytes()),
    )?;
    Ok(())
}

/// Fails if a file of `paths` cannot be written as `commit` has it, before any file of the folder
/// is touched: where a filter might not do its part, they are first written elsewhere.
fn check_writable(dir: &Path, commit: &str, paths: &[&str]) -> Result<(), ChatError> {
    if paths.is_empty() {
        return Ok(());
    }
    let Some(elsewhere) = super::folder_git::elsewhere(dir)? else {
        return Ok(());
    };
    let index = TempIndex::new(dir)?;
    let env = index.env();
    run(dir, &["read-tree", commit], &env)?;
    let prefix = format!("--prefix={}/", elsewhere.path().display());
    let args = ["checkout-index", "-f", "-z", &prefix, "--stdin"];
    run_input(dir, &args, &env, Some(paths.join("\0").as_bytes()))?;
    Ok(())
}

/// [`check_writable`] for what going from HEAD to `commit` writes.
pub(super) fn check_forward(dir: &Path, commit: &str) -> Result<(), ChatError> {
    let args = [
        "diff",
        "--name-only",
        "--no-renames",
        "--diff-filter=d",
        "-z",
        "HEAD",
        commit,
    ];
    let changed = run(dir, &args, &[])?;
    let paths: Vec<&str> = changed.split_terminator('\0').collect();
    check_writable(dir, commit, &paths)
}

/// Makes the folder's files those of `to`, given `from`, the tree the folder holds now.
pub(super) fn apply_tree(dir: &Path, from: &str, to: &str) -> Result<(), ChatError> {
    let out = run(
        dir,
        &["diff", "--name-status", "--no-renames", "-z", from, to],
        &[],
    )?;
    let mut fields = out.split('\0').filter(|f| !f.is_empty());
    let (mut gone, mut write) = (Vec::new(), Vec::new());
    while let (Some(status), Some(path)) = (fields.next(), fields.next()) {
        inside(path)?;
        if status.starts_with('D') {
            gone.push(path);
        } else {
            write.push(path);
        }
    }
    check_writable(dir, to, &write)?;
    // Removed first: a file may give its place to a folder of the same name, or the other way.
    for path in gone {
        remove(dir, path)?;
    }
    write_from(dir, to, &write)
}

/// The folder's files become those of point `n`, after a point of the current state; returns
/// that undo point.
fn restore(dir: &Path, key: &str, n: u32) -> Result<Made, ChatError> {
    let point = find(dir, key, n)?;
    let undo = create(dir, key, CheckpointKind::Undo, None, None)?;
    apply_tree(dir, &undo.checkpoint.commit, &point.commit)?;
    Ok(undo)
}

/// One file back to `left` (a commit), or removed when `left` lacks it, after an undo point.
fn revert_file(dir: &Path, key: &str, path: &str, left: &str) -> Result<Made, ChatError> {
    inside(path)?;
    let undo = create(dir, key, CheckpointKind::Undo, None, None)?;
    if run(dir, &["cat-file", "-e", &format!("{left}:{path}")], &[]).is_ok() {
        check_writable(dir, left, &[path])?;
        write_from(dir, left, &[path])?;
    } else {
        remove(dir, path)?;
    }
    Ok(undo)
}

/// The lines of a file's diff without the trailing empty ones `split` leaves.
fn diff_lines(text: &str) -> Vec<&str> {
    let mut lines: Vec<&str> = text.split('\n').collect();
    while lines.last().is_some_and(|l| l.is_empty()) {
        lines.pop();
    }
    lines
}

/// The patch of the one hunk of `diff` (one file's `git diff`) whose lines are `hunk`: the file's
/// header and that hunk. `None` when no hunk has exactly those lines.
fn hunk_patch(diff: &str, hunk: &str) -> Option<String> {
    let lines = diff_lines(diff);
    let wanted = diff_lines(hunk);
    let first = lines.iter().position(|l| l.starts_with("@@"))?;
    let starts: Vec<usize> = (first..lines.len())
        .filter(|&i| lines[i].starts_with("@@"))
        .collect();
    starts.iter().enumerate().find_map(|(k, &start)| {
        let end = starts.get(k + 1).copied().unwrap_or(lines.len());
        (lines[start..end] == wanted[..]).then(|| {
            let mut patch = lines[..first].join("\n");
            patch.push('\n');
            patch.push_str(&lines[start..end].join("\n"));
            patch.push('\n');
            patch
        })
    })
}

/// One hunk of a file's diff back to the left side. `diff` is the arguments of the `git diff`
/// that gave the panel this file (before `-- <path>`); the hunk must still be in it as the page
/// showed it. Checked to apply before the undo point is made.
fn revert_hunk(
    dir: &Path,
    key: &str,
    path: &str,
    diff: &[&str],
    hunk: &str,
) -> Result<Made, ChatError> {
    inside(path)?;
    let mut args = vec!["diff", "--no-color", "--no-ext-diff", "--no-renames"];
    args.extend_from_slice(diff);
    args.extend(["--", path]);
    let text = run(dir, &args, &[])?;
    let stale = || {
        ChatError::Invalid(
            "This part of the file changed since the panel showed it. Refresh and try again."
                .into(),
        )
    };
    let patch = hunk_patch(&text, hunk).ok_or_else(stale)?;
    // Apply to blobs only: plain apply consults worktree attributes and can
    // invoke a host filter. Only the trusted HEAD controls checkout conversion.
    let before = capture(dir)?;
    let index = TempIndex::new(dir)?;
    let env = index.env();
    run(dir, &["read-tree", &before], &env)?;
    run_input(
        dir,
        &["apply", "--cached", "-R", "-"],
        &env,
        Some(patch.as_bytes()),
    )
    .map_err(|_| stale())?;
    let after = run(dir, &["write-tree"], &env)?;
    let undo = create(dir, key, CheckpointKind::Undo, None, None)?;
    if tree_of(dir, &undo.checkpoint.commit)? != before {
        return Err(stale());
    }
    apply_tree(dir, &before, after.trim())?;
    Ok(undo)
}

// --- A conversation's task -----------------------------------------------------------------

/// The active code task of a conversation and its worktree, checked to be a linked worktree of
/// its repository (never the main checkout).
fn task_folder(config_dir: &Path, conversation_id: &str) -> Result<(CodeTask, PathBuf), ChatError> {
    let chat = store::load_conversation(config_dir, conversation_id)?;
    let task = super::task_of(config_dir, &chat)
        .filter(|t| t.state == TaskState::Active)
        .ok_or_else(|| {
            ChatError::Invalid("This chat is not a code task, so it has no restore points.".into())
        })?;
    let dir = PathBuf::from(&task.worktree);
    if super::worktree_record(&task.worktree).is_none() {
        return Err(ChatError::Invalid(
            "The task's folder is not a worktree of its repository.".into(),
        ));
    }
    Ok((task, dir))
}

/// What the folder changes need afterwards: old points pruned.
fn pruned(config_dir: &Path, dir: &Path, key: &str, made: Made) -> Result<Made, ChatError> {
    prune(dir, key, checkpoint_settings(config_dir).keep)?;
    Ok(made)
}

/// The points of a conversation's task, newest first.
pub(in crate::chat) fn list_points(
    config_dir: &Path,
    conversation_id: &str,
) -> Result<Vec<Checkpoint>, ChatError> {
    let (task, dir) = task_folder(config_dir, conversation_id)?;
    list(&dir, &task.id)
}

/// A point of the task's worktree now: by hand, or before turn `turn` of the conversation.
pub(in crate::chat) fn make_point(
    config_dir: &Path,
    conversation_id: &str,
    turn: Option<u32>,
) -> Result<Made, ChatError> {
    let (task, dir) = task_folder(config_dir, conversation_id)?;
    let kind = if turn.is_some() {
        CheckpointKind::Turn
    } else {
        CheckpointKind::Manual
    };
    let made = create(&dir, &task.id, kind, turn, Some(conversation_id))
        .map_err(|e| super::in_their_words(config_dir, e))?;
    pruned(config_dir, &dir, &task.id, made)
}

/// "Go back here": the task's files become those of point `n`; returns the undo point.
pub(in crate::chat) fn go_back(
    config_dir: &Path,
    conversation_id: &str,
    n: u32,
) -> Result<Made, ChatError> {
    let (task, dir) = task_folder(config_dir, conversation_id)?;
    let made = restore(&dir, &task.id, n).map_err(|e| super::in_their_words(config_dir, e))?;
    pruned(config_dir, &dir, &task.id, made)
}

/// The commit a file or hunk goes back to.
fn left_side(dir: &Path, task: &CodeTask, to: RevertTo) -> Result<String, ChatError> {
    Ok(match to {
        RevertTo::Head => "HEAD".to_string(),
        RevertTo::Base => task.base_commit.clone(),
        RevertTo::Point { n } => find(dir, &task.id, n)?.commit,
    })
}

/// One file of the task's worktree back to the left side of the panel's diff.
pub(in crate::chat) fn revert_file_to(
    config_dir: &Path,
    conversation_id: &str,
    path: &str,
    to: RevertTo,
) -> Result<Made, ChatError> {
    let (task, dir) = task_folder(config_dir, conversation_id)?;
    let left = left_side(&dir, &task, to)?;
    let made = revert_file(&dir, &task.id, path, &left)
        .map_err(|e| super::in_their_words(config_dir, e))?;
    pruned(config_dir, &dir, &task.id, made)
}

/// One hunk of a file of the task's worktree back to the left side of the panel's diff.
pub(in crate::chat) fn revert_hunk_to(
    config_dir: &Path,
    conversation_id: &str,
    path: &str,
    to: RevertTo,
    hunk: &str,
) -> Result<Made, ChatError> {
    let (task, dir) = task_folder(config_dir, conversation_id)?;
    let left = left_side(&dir, &task, to)?;
    let (range, now);
    let diff: Vec<&str> = match to {
        RevertTo::Head => vec!["HEAD"],
        RevertTo::Base => {
            range = format!("{left}...HEAD");
            vec![&range]
        }
        RevertTo::Point { .. } => {
            now = capture(&dir).map_err(|e| super::in_their_words(config_dir, e))?;
            vec![&left, &now]
        }
    };
    let made = revert_hunk(&dir, &task.id, path, &diff, hunk)
        .map_err(|e| super::in_their_words(config_dir, e))?;
    pruned(config_dir, &dir, &task.id, made)
}

/// What changed in the task's worktree since point `n`, untracked files included.
pub(in crate::chat) fn changes_since(
    config_dir: &Path,
    conversation_id: &str,
    n: u32,
) -> Result<super::Changes, ChatError> {
    let (task, dir) = task_folder(config_dir, conversation_id)?;
    let point = find(&dir, &task.id, n)?;
    let now = capture(&dir).map_err(|e| super::in_their_words(config_dir, e))?;
    super::workspace::diff_trees(&task.worktree, &point.commit, &now)
}

#[cfg(test)]
mod tests;
