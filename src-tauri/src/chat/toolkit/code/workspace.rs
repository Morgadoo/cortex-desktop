//! A coding session's folder: its files, the uncommitted changes and the branch's, commits, new
//! worktrees and what git says about the worktree a chat works in.

use super::*;
use crate::chat::error::ChatError;
use std::path::PathBuf;

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ChangedFile {
    pub path: String,
    /// `modified`, `added`, `deleted`, `renamed` or `untracked`.
    pub status: String,
    pub additions: u32,
    pub deletions: u32,
    /// The path before a rename.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// A submodule: the panel offers no revert, which works on files only.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub submodule: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Changes {
    pub revision: Option<String>,
    pub dirty: bool,
    pub local_author: bool,
    pub has_commits: bool,
    pub background_running: bool,
    pub git: bool,
    pub branch: Option<String>,
    pub files: Vec<ChangedFile>,
    /// The unified diff, cut to a size the page can show.
    pub diff: String,
    pub truncated: bool,
    /// New files that tools made (bytecode, test caches, installed packages), left out of
    /// `files` and `diff` (see [`super::generated`]).
    pub generated: Vec<String>,
    /// The chat's code task, while its worktree is there; filled in by the command, which knows
    /// the chat.
    pub task: Option<super::CodeTask>,
    /// The repository's other active tasks that changed a file this task changed too; filled
    /// in by the command for a task's worktree (change `parallel-work-clarity`).
    pub overlaps: Vec<super::TaskOverlap>,
    // The task's check and what it says of the files now; filled in like `overlaps`.
    pub check: Option<super::TaskCheck>,
}

/// Where a linked worktree came from, worked out from git: the main checkout, the branch and the
/// commit the branch started from. A code task keeps these (see [`super::tasks`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Worktree {
    /// The folder of the repository's main checkout.
    pub repo: String,
    /// The worktree's branch (`HEAD` when it was detached).
    pub branch: String,
    /// The commit the branch started from: the left side of the branch diff.
    pub base_commit: String,
}

/// Which changes the Changes panel shows.
#[derive(Debug, Clone, Copy, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum ChangesMode {
    /// The working tree against HEAD, untracked files included.
    #[default]
    Uncommitted,
    /// What the worktree's branch committed since its base: `<base>...HEAD`.
    Branch,
    /// What changed since one of the task's restore points, untracked files included.
    Checkpoint,
}

/// Files listed at most, and bytes of one file shown.
pub(super) const MAX_FILES: usize = 5_000;
pub(super) const MAX_FILE_BYTES: u64 = 512 * 1024;
/// Folders that are noise to browse.
pub(super) const SKIP_DIRS: &[&str] = &[
    ".git",
    "node_modules",
    "target",
    "dist",
    "build",
    ".venv",
    "venv",
    "__pycache__",
    ".next",
    ".cache",
];

/// The folder's files, relative and sorted; git's own list when it is a repository, so ignored
/// files stay out.
pub(crate) fn files(dir: &str) -> (Vec<String>, bool) {
    let args = ["ls-files", "--cached", "--others", "--exclude-standard"];
    let mut out: Vec<String> = match git(Path::new(dir), &args) {
        Some(listed) => listed.lines().map(str::to_string).collect(),
        None => walkdir::WalkDir::new(dir)
            .into_iter()
            .filter_entry(|e| {
                !(e.file_type().is_dir()
                    && SKIP_DIRS.contains(&e.file_name().to_string_lossy().as_ref()))
            })
            .filter_map(Result::ok)
            .filter(|e| e.file_type().is_file())
            .filter_map(|e| {
                e.path()
                    .strip_prefix(dir)
                    .ok()
                    .map(|p| p.to_string_lossy().replace('\\', "/"))
            })
            .take(MAX_FILES + 1)
            .collect(),
    };
    out.sort();
    let truncated = out.len() > MAX_FILES;
    out.truncate(MAX_FILES);
    (out, truncated)
}

/// One file of the folder as text; refuses paths that leave it.
pub(in crate::chat) fn read_file(dir: &str, path: &str) -> Result<String, ChatError> {
    let root = std::fs::canonicalize(dir).map_err(ChatError::internal)?;
    let full = std::fs::canonicalize(root.join(path))
        .map_err(|_| "No such file.".to_string())
        .map_err(ChatError::Invalid)?;
    if !full.starts_with(&root) {
        return Err(ChatError::Invalid(
            "That file is outside the session's folder.".into(),
        ));
    }
    let meta = std::fs::metadata(&full).map_err(ChatError::internal)?;
    if meta.len() > MAX_FILE_BYTES {
        return Err(ChatError::Invalid(format!(
            "The file is {} KB; only files up to {} KB are shown here.",
            meta.len() / 1024,
            MAX_FILE_BYTES / 1024
        )));
    }
    let bytes = crate::chat::at_rest::read(&full).map_err(ChatError::internal)?;
    if bytes.iter().take(8000).any(|b| *b == 0) {
        return Err(ChatError::Invalid("Binary file.".into()));
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// A live review, including the other tasks that changed the same files.
pub(crate) fn review(
    config: &Path,
    dir: &str,
    task: Option<CodeTask>,
    mode: ChangesMode,
) -> Result<Changes, ChatError> {
    let before =
        git(Path::new(dir), &["rev-parse", "--verify", "HEAD"]).map(|s| s.trim().to_owned());
    let mut result = match mode {
        ChangesMode::Branch => {
            let task = task
                .as_ref()
                .ok_or_else(|| ChatError::Invalid("This conversation has no worktree.".into()))?;
            branch_changes(dir, &task.base_commit)?
        }
        ChangesMode::Uncommitted | ChangesMode::Checkpoint => changes(dir)?,
    };
    if result.git {
        let path = Path::new(dir);
        result.dirty = task_runs::dirty_worktree(path)
            .ok_or_else(|| ChatError::Invalid("Cannot read the working tree.".into()))?;
        result.local_author = needs_author(path);
    }
    if let Some(task) = task {
        if before != result.revision {
            return Err(ChatError::Invalid(
                "This review is out of date. Refresh the changes.".into(),
            ));
        }
        result.has_commits = !worktrees::run(
            Path::new(dir),
            &["rev-list", "-1", &format!("{}..HEAD", task.base_commit)],
            &[],
        )?
        .trim()
        .is_empty();
        result.overlaps = overlaps(config, &task);
        result.check = Some(super::attempt_check::check_view(config, &task));
        result.task = Some(task);
    }
    Ok(result)
}

/// The working tree's changes against HEAD, untracked files included.
pub fn changes(dir: &str) -> Result<Changes, ChatError> {
    let path = Path::new(dir);
    // A repository without commits has no HEAD to compare with; diff the index instead.
    let head = git(path, &["rev-parse", "--verify", "-q", "HEAD"]).is_some();
    diff_against(dir, if head { &["HEAD"] } else { &[] }, true)
}

/// What the branch committed since `base`: the diff of `<base>...HEAD`, which starts from where
/// the branch and `base` meet, so a branch moved onto a newer base still shows only its own work.
/// Uncommitted changes are not part of it; [`changes`] shows those.
pub(crate) fn branch_changes(dir: &str, base: &str) -> Result<Changes, ChatError> {
    let range = format!("{base}...HEAD");
    diff_against(dir, &[&range], false)
}

/// What changed from the tree-ish `from` to the tree-ish `to`: the diff between two captured
/// states, which hold untracked files too (see [`super::checkpoints`]).
pub(super) fn diff_trees(dir: &str, from: &str, to: &str) -> Result<Changes, ChatError> {
    diff_against(dir, &[from, to], false)
}

/// The files and unified diff of `git diff <range…>` in `dir` (the index when `range` is empty),
/// with the untracked files when asked.
fn diff_against(dir: &str, range: &[&str], untracked: bool) -> Result<Changes, ChatError> {
    let path = Path::new(dir);
    if range.is_empty() && git(path, &["rev-parse", "--git-dir"]).is_none() {
        return Ok(Changes {
            revision: None,
            dirty: false,
            local_author: false,
            has_commits: false,
            background_running: false,
            git: false,
            branch: None,
            files: Vec::new(),
            diff: String::new(),
            truncated: false,
            generated: Vec::new(),
            task: None,
            overlaps: Vec::new(),
            check: None,
        });
    }
    let branch = if range.is_empty() {
        worktrees::run(path, &["symbolic-ref", "--short", "HEAD"], &[])?
    } else {
        worktrees::run(path, &["rev-parse", "--abbrev-ref", "HEAD"], &[])?
    };
    let parsed = diff_files(path, range)?;
    let new_files = if untracked {
        folder_git::untracked(path)?
    } else {
        Vec::new()
    };
    // What tools made stays out of the review; a restore point's diff has it as added.
    let (new_files, mut generated) =
        super::generated::split(path, new_files.iter().map(String::as_str));
    let mut files = Vec::new();
    for file in parsed {
        if range.len() == 2
            && file.status == "added"
            && super::generated::is_generated(path, &file.path)
        {
            generated.push(file.path);
        } else {
            files.push(file);
        }
    }
    for &untracked in &new_files {
        let additions = crate::chat::at_rest::read_to_string(path.join(untracked))
            .map(|t| t.lines().count() as u32)
            .unwrap_or(0);
        files.push(ChangedFile {
            path: untracked.to_string(),
            status: "untracked".into(),
            additions,
            deletions: 0,
            from: None,
            submodule: false,
        });
    }
    let mut args = vec!["diff", "-M", "--no-color", "--no-ext-diff"];
    args.extend_from_slice(range);
    let mut diff = worktrees::run(path, &args, &[])?;
    // Their diff goes first, so that a long one never cuts off where a submodule points.
    let (submodules, patch) = submodule_changes(path, range, untracked && range == ["HEAD"])?;
    files.retain(|f| submodules.iter().all(|s| s.path != f.path));
    files.extend(submodules);
    diff.insert_str(0, &patch);
    // A new file is shown whole, as a diff of additions only (U2-13).
    let mut left = new_files.as_slice();
    while !left.is_empty() && diff.len() <= DIFF_BYTES {
        let (now, later) = left.split_at(left.len().min(NEW_FILES_AT_ONCE));
        diff.push_str(&new_files_diff(path, now)?);
        left = later;
    }
    let truncated = diff.len() > DIFF_BYTES;
    if truncated {
        let mut cut = DIFF_BYTES;
        while !diff.is_char_boundary(cut) {
            cut -= 1;
        }
        diff.truncate(cut);
    }
    Ok(Changes {
        revision: git(path, &["rev-parse", "--verify", "HEAD"]).map(|s| s.trim().to_owned()),
        dirty: false,
        local_author: false,
        has_commits: false,
        background_running: false,
        git: true,
        branch: Some(branch.trim().to_string()),
        files,
        diff,
        truncated,
        generated,
        task: None,
        overlaps: Vec::new(),
        check: None,
    })
}

/// The submodules that `range` changes, as rows, and their diff. `git diff` leaves them out
/// (`diff.ignoreSubmodules`), as it would look into them: here only the commits that they
/// point at are compared, with those of the folder itself when `working`.
fn submodule_changes(
    path: &Path,
    range: &[&str],
    working: bool,
) -> Result<(Vec<ChangedFile>, String), ChatError> {
    // Without a last commit there is nothing to compare with.
    let commits = range.len() == 2 || range.iter().any(|r| r.contains(".."));
    if !working && !commits {
        return Ok((Vec::new(), String::new()));
    }
    let ask = |format: &[&str], only: &[String]| {
        if working {
            return super::staging::moved(path, format);
        }
        let mut args = vec!["diff", "--no-renames", "--no-color", "--no-ext-diff"];
        args.push("--ignore-submodules=dirty");
        args.extend_from_slice(format);
        args.extend_from_slice(range);
        args.push("--");
        args.extend(only.iter().map(String::as_str));
        worktrees::run(path, &args, &[])
    };
    // Each change is `:<mode> <mode> <id> <id> <status>`, then its path.
    let raw = ask(&["--raw", "-z"], &[])?;
    let mut fields = raw.split_terminator('\0');
    let mut rows = Vec::new();
    while let (Some(change), Some(name)) = (fields.next(), fields.next()) {
        let mut modes = change.trim_start_matches(':').split(' ');
        let (Some(old), Some(new)) = (modes.next(), modes.next()) else {
            continue;
        };
        if old != "160000" && new != "160000" {
            continue;
        }
        let status = match (old, new) {
            ("000000", _) => "added",
            (_, "000000") => "deleted",
            _ => "modified",
        };
        rows.push(ChangedFile {
            path: name.to_string(),
            status: status.into(),
            // One line of the diff on each side that has a submodule, as `git diff` counts.
            additions: u32::from(new == "160000"),
            deletions: u32::from(old == "160000"),
            from: None,
            submodule: true,
        });
    }
    if rows.is_empty() {
        return Ok((rows, String::new()));
    }
    let only: Vec<String> = rows
        .iter()
        .map(|row| format!(":(top,literal){}", row.path))
        .collect();
    let patch = ask(&["-p", "--submodule=short"], &only)?;
    Ok((rows, patch))
}

pub(super) fn diff_files(path: &Path, range: &[&str]) -> Result<Vec<ChangedFile>, ChatError> {
    let run = |format| {
        let mut args = vec!["diff", format, "-z", "-M"];
        args.extend_from_slice(range);
        worktrees::run(path, &args, &[])
    };
    Ok(parse(&run("--numstat")?, &run("--name-status")?))
}

/// New files shown by one run of git: many small ones cost one start, and a few large ones do
/// not make a diff much longer than what is shown.
const NEW_FILES_AT_ONCE: usize = 50;

/// `files`, untracked in `dir`, as git shows new files: `git diff --no-index` against nothing,
/// which exits 1 when there is a difference. A link shows its target, never what it points to;
/// a binary file, git's one line. Skip directories and files too large to show.
fn new_files_diff(dir: &Path, files: &[&str]) -> Result<String, ChatError> {
    let mut shown = Vec::new();
    for file in files {
        // A background command can delete its temporary file between `ls-files` and here: a file
        // that is gone has nothing to show. Every other failure still fails the review.
        match std::fs::symlink_metadata(dir.join(file)) {
            Ok(meta) if meta.is_dir() || meta.len() > MAX_FILE_BYTES => {}
            Ok(_) => shown.push(*file),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(ChatError::internal(e)),
        }
    }
    if shown.is_empty() {
        return Ok(String::new());
    }
    let args = ["diff", "--no-index", "--no-color", "--", "/dev/null"];
    let runs = match folder_git::git_for_each(dir, &args, &shown)? {
        Some(all) => vec![(all, None)],
        None => shown
            .into_iter()
            .map(|file| {
                Ok((
                    git_in(dir, &[&args[..], &[file]].concat(), &[])?,
                    Some(file),
                ))
            })
            .collect::<Result<_, ChatError>>()?,
    };
    let mut diff = String::new();
    for (mut command, file) in runs {
        let out = command
            .env("GIT_OPTIONAL_LOCKS", "0")
            .env("LC_ALL", "C")
            .output()
            .map_err(ChatError::internal)?;
        // Gone while git read it: as above.
        let gone = file.is_some_and(|file| std::fs::symlink_metadata(dir.join(file)).is_err());
        if matches!(out.status.code(), Some(0 | 1)) {
            diff.push_str(&String::from_utf8_lossy(&out.stdout));
        } else if !gone {
            return Err(ChatError::Invalid(
                String::from_utf8_lossy(&out.stderr).trim().to_string(),
            ));
        }
    }
    Ok(diff)
}

/// Gives a new chat its Code folder and, when that folder is a linked worktree, links the chat to
/// that worktree's code task (made for it if there is none). Worked out from git here, never sent
/// by the page; `chat_send` has already admitted the folder.
pub(in crate::chat) fn set_workdir(
    config_dir: &Path,
    chat: &mut crate::chat::store::Conversation,
    dir: Option<&str>,
) {
    chat.workdir = dir.filter(|d| !d.trim().is_empty()).map(str::to_string);
    let Some(dir) = chat.workdir.clone() else {
        return;
    };
    if let Some(record) = worktree_record(&dir) {
        if let Err(e) = super::tasks::join_task(config_dir, chat, &dir, &record) {
            log::warn!("the chat's worktree has no code task: {e}");
        }
    }
}

/// Only the isolated Git view needs the parent of the shared `.git` directory.
pub(super) fn git_view_root(source: PathBuf) -> Option<PathBuf> {
    if !source.join(".git").is_file() {
        return Some(source);
    }
    let common = git(&source, &["rev-parse", "--git-common-dir"])?;
    let common = source.join(common.trim()).canonicalize().ok()?;
    if common.file_name()? != ".git" {
        return None;
    }
    Some(common.parent()?.to_owned())
}

/// What git says about a folder that is a linked worktree: the main checkout, the branch, and the
/// commit the branch started from (where it meets the main checkout's HEAD; for a worktree just
/// made from that HEAD, the HEAD itself). `None` for a main checkout or a folder outside git.
pub(in crate::chat) fn worktree_record(dir: &str) -> Option<Worktree> {
    let path = Path::new(dir);
    let resolve = |which: &str| {
        // Relative to `dir` when git prints it relative.
        let out = git(path, &["rev-parse", which])?;
        path.join(out.trim()).canonicalize().ok()
    };
    // A linked worktree has a git folder of its own inside the shared one.
    if resolve("--git-dir")? == resolve("--git-common-dir")? {
        return None;
    }
    // Git lists the main worktree first.
    let repo = git(path, &["worktree", "list", "--porcelain"])?
        .lines()
        .find_map(|line| line.strip_prefix("worktree "))?
        .to_string();
    let branch = git(path, &["rev-parse", "--abbrev-ref", "HEAD"])?
        .trim()
        .to_string();
    let head = git(path, &["rev-parse", "HEAD"])?.trim().to_string();
    let repo_head = git(Path::new(&repo), &["rev-parse", "HEAD"]);
    let base_commit = repo_head
        .and_then(|other| git(path, &["merge-base", "HEAD", other.trim()]))
        .map_or(head, |base| base.trim().to_string());
    Some(Worktree {
        repo,
        branch,
        base_commit,
    })
}

/// Commits every change in `dir` (untracked files included) with `message`; returns the commit
/// summary line.
#[cfg(test)]
pub(crate) fn commit(dir: &str, message: &str) -> Result<String, ChatError> {
    commit_at(dir, message, "HEAD", &str::to_owned)
}

/// Require an explicit identity: Git's inferred login and machine name are private.
fn needs_author(path: &Path) -> bool {
    ["user.name", "user.email"]
        .iter()
        .any(|key| git(path, &["config", "--get", key]).is_none_or(|value| value.trim().is_empty()))
}

pub(super) fn ensure_author(path: &Path, command: &mut std::process::Command) {
    if needs_author(path) {
        for role in ["AUTHOR", "COMMITTER"] {
            command.env(format!("GIT_{role}_NAME"), "Cortex");
            command.env(format!("GIT_{role}_EMAIL"), "cortex");
        }
    }
}

pub(crate) fn commit_at(
    dir: &str,
    message: &str,
    base: &str,
    ui_text: &dyn Fn(&str) -> String,
) -> Result<String, ChatError> {
    let message = message.trim();
    if message.is_empty() {
        return Err(ChatError::Invalid("Write a commit message.".into()));
    }
    let path = Path::new(dir);
    if git(path, &["rev-parse", "--is-inside-work-tree"]).is_none() {
        return Err(ChatError::Invalid(
            "This folder is not a git repository.".into(),
        ));
    }
    if base != "HEAD" {
        branch_changes(dir, base)?;
    }
    let review = changes(dir)?;
    let nowhere = tempfile::tempdir().map_err(ChatError::internal)?;
    // All is staged in a copy of the index, which takes its place only once the commit is made:
    // a refusal leaves the index as it was.
    let _lock = IndexLock::take(path, ui_text)?;
    let index = super::checkpoints::TempIndex::copy(path)?;
    let run = |args: &[&str]| -> Result<String, ChatError> {
        let mut command = if args.first() == Some(&"commit") {
            let mut commit = folder_git::committing(path, args, base, nowhere.path())?;
            ensure_author(path, &mut commit);
            commit.envs(index.env());
            commit
        } else {
            git_at(path, args, base, &index.env(), ui_text)?
        };
        let out = command
            .env("LC_ALL", "C")
            .output()
            .map_err(ChatError::internal)?;
        if out.status.success() {
            Ok(String::from_utf8_lossy(&out.stdout).into_owned())
        } else {
            Err(ChatError::Invalid(git_said(
                path,
                args,
                &out.stderr,
                ui_text,
            )))
        }
    };
    let apart = super::staging::apart(path, &index.env())?;
    if !apart.nested.is_empty() {
        let note = ui_text("Cortex cannot commit a Git repository that is inside this one: {0}. Move it or ignore it, and try again.");
        return Err(ChatError::Invalid(
            note.replace("{0}", &apart.nested.join(", ")),
        ));
    }
    // Keep untracked output out of the index without unstaging deliberate additions. A
    // submodule stays as the person staged it, or did not.
    apart.stage_files("-u", &run)?;
    let new_files: Vec<_> = review
        .files
        .iter()
        .filter(|f| f.status == "untracked")
        .map(|f| f.path.as_str())
        .collect();
    for chunk in new_files.chunks(200) {
        let paths: Vec<_> = chunk.iter().map(|p| format!(":(literal){p}")).collect();
        let mut args = vec!["add", "--"];
        args.extend(paths.iter().map(String::as_str));
        run(&args)?;
    }
    let raw = run(&[
        "diff",
        "--cached",
        "--ignore-submodules=none",
        "--no-renames",
        "--no-abbrev",
        "--raw",
        "-z",
    ])?;
    let staged = staged(&raw);
    let cannot = |names: &[&str]| {
        let note = ui_text(
            "Cortex cannot commit the change to {0}. Commit it with Git. Nothing was changed.",
        );
        Err(ChatError::Invalid(note.replace("{0}", &names.join(", "))))
    };
    let attributes: Vec<&str> = staged
        .iter()
        .map(|s| s.path)
        .filter(|p| p.rsplit('/').next() == Some(".gitattributes"))
        .collect();
    if !attributes.is_empty() {
        return cannot(&attributes);
    }
    // A submodule staged by the person stays staged, and out of this commit; with it the list
    // of submodules, when it says that one came or went.
    let came_or_went = staged.iter().any(|s| s.link() && s.came_or_went());
    let (held, rest): (Vec<_>, Vec<_>) = staged
        .iter()
        .partition(|s| s.link() || came_or_went && s.path == ".gitmodules");
    let moved = super::staging::moved(path, &["--name-only", "-z"])?;
    let mut held_names: Vec<&str> = held.iter().map(|s| s.path).collect();
    held_names.extend(moved.split_terminator('\0'));
    held_names.sort_unstable();
    held_names.dedup();
    // Leaving a part out of a merge, a cherry-pick or a revert would undo it.
    let joining = ["MERGE_HEAD", "CHERRY_PICK_HEAD", "REVERT_HEAD"]
        .iter()
        .any(|head| git(path, &["rev-parse", "--verify", "-q", head]).is_some());
    if !held_names.is_empty() && rest.is_empty() || joining && !held.is_empty() {
        return cannot(&held_names);
    }
    for entry in &held {
        entry.set(&run, entry.before)?;
    }
    index.unseen(|| run(&["commit", "-q", "-m", message]))?;
    for entry in &held {
        entry.set(&run, entry.after)?;
    }
    let summary = run(&["log", "-1", "--oneline", "--no-decorate"])?;
    index.keep(path)?;
    Ok(summary.trim().to_string())
}

/// The index's lock, so no other Git writes it while the app commits.
struct IndexLock(std::path::PathBuf);

impl IndexLock {
    fn take(dir: &Path, ui_text: &dyn Fn(&str) -> String) -> Result<Self, ChatError> {
        let lock = super::checkpoints::git_dir(dir)?.join("index.lock");
        std::fs::File::options()
            .write(true)
            .create_new(true)
            .open(&lock)
            .map_err(|e| match e.kind() {
                std::io::ErrorKind::AlreadyExists => ChatError::Invalid(ui_text("Another Git command is at work in this folder. Try again when it has finished.")),
                _ => ChatError::internal(e),
            })?;
        Ok(Self(lock))
    }
}

impl Drop for IndexLock {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// One path of `diff --cached --raw`: its mode and object in HEAD and in the index.
struct Staged<'a> {
    path: &'a str,
    before: (&'a str, &'a str),
    after: (&'a str, &'a str),
}

/// The mode of a path that is not there.
const NONE: &str = "000000";

impl Staged<'_> {
    fn link(&self) -> bool {
        self.before.0 == "160000" || self.after.0 == "160000"
    }

    fn came_or_went(&self) -> bool {
        self.before.0 == NONE || self.after.0 == NONE
    }

    /// Puts `entry` in the index for this path.
    fn set(
        &self,
        run: &dyn Fn(&[&str]) -> Result<String, ChatError>,
        (mode, id): (&str, &str),
    ) -> Result<(), ChatError> {
        if mode == NONE {
            run(&["update-index", "--force-remove", "--", self.path]).map(drop)
        } else {
            let entry = format!("{mode},{id},{}", self.path);
            run(&["update-index", "--add", "--cacheinfo", &entry]).map(drop)
        }
    }
}

fn staged(raw: &str) -> Vec<Staged<'_>> {
    let fields: Vec<&str> = raw.split('\0').collect();
    fields
        .as_chunks::<2>()
        .0
        .iter()
        .filter_map(|[meta, path]| {
            let mut meta = meta.strip_prefix(':')?.split(' ');
            let (old, new) = (meta.next()?, meta.next()?);
            Some(Staged {
                path,
                before: (old, meta.next()?),
                after: (new, meta.next()?),
            })
        })
        .collect()
}

/// Deletes `branch`, which Git keeps when only the files of its worktree could not be written. Not
/// one that holds more than `base`: it is not the one just made.
pub(super) fn take_back_branch(repo: &Path, branch: &str, base: &str) {
    let at = |name: &str| {
        let commit = format!("{name}^{{commit}}");
        super::worktrees::run(repo, &["rev-parse", "--verify", "--quiet", &commit], &[]).ok()
    };
    let tip = at(&format!("refs/heads/{branch}"));
    if tip.is_some() && tip == at(base) {
        let _ = super::worktrees::run(repo, &["branch", "-D", branch], &[]);
    }
}

/// A task's own copy of a repository (Vibe's worktrees): a git worktree in `parent`, on a new
/// branch `cortex/<slug>` from `base`, so its changes stay apart from the main checkout and from
/// every other task. `-2`, `-3`… are added while the folder or the branch exists. Returns the
/// worktree's folder and branch.
pub(in crate::chat) fn create_worktree(
    repo: &Path,
    parent: &Path,
    name: &str,
    base: &str,
) -> Result<(PathBuf, String), ChatError> {
    // Five words at most, as branch names go.
    let words: Vec<&str> = name.split_whitespace().take(5).collect();
    let mut slug = crate::support::names::slug(&words.join(" "), 48);
    if slug.is_empty() {
        slug = chrono::Local::now().format("%Y%m%d-%H%M").to_string();
    }
    std::fs::create_dir_all(parent).map_err(ChatError::internal)?;
    let (mut folder, mut branch) = (parent.join(&slug), format!("cortex/{slug}"));
    let mut n = 2;
    while folder.exists()
        || git(
            repo,
            &[
                "rev-parse",
                "--verify",
                "--quiet",
                &format!("refs/heads/{branch}"),
            ],
        )
        .is_some_and(|o| !o.trim().is_empty())
    {
        folder = parent.join(format!("{slug}-{n}"));
        branch = format!("cortex/{slug}-{n}");
        n += 1;
    }
    let out = cortex_machines::task_shell::host_git_at(repo)
        .args(["worktree", "add", "-q", "-b", &branch])
        .arg(&folder)
        .arg(base)
        .env("LC_ALL", "C")
        .output()
        .map_err(ChatError::internal)?;
    if !out.status.success() {
        take_back_branch(repo, &branch, base);
        return Err(ChatError::Invalid(format!(
            "The worktree could not be made: {}",
            super::git_said(repo, &["worktree"], &out.stderr, &str::to_string)
        )));
    }
    Ok((folder, branch))
}

#[cfg(test)]
mod vanished_tests {
    use super::new_files_diff;

    /// A background command's temporary file, listed by `ls-files` and deleted before the review
    /// reads it, shows nothing instead of failing the whole review.
    #[test]
    fn a_file_gone_before_review_shows_nothing() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(new_files_diff(dir.path(), &["gone.tmp"]).unwrap(), "");
    }
}
