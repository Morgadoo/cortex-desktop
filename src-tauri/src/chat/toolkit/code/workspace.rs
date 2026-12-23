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
        });
    }
    let mut args = vec!["diff", "-M", "--no-color", "--no-ext-diff"];
    args.extend_from_slice(range);
    let mut diff = worktrees::run(path, &args, &[])?;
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
    let run = |args: &[&str]| -> Result<String, ChatError> {
        let mut command = if args.first() == Some(&"commit") {
            let mut commit = folder_git::committing(path, args, base, nowhere.path())?;
            ensure_author(path, &mut commit);
            commit
        } else {
            git_at(path, args, base, ui_text)?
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
    let apart = apart(path, &[])?;
    if !apart.nested.is_empty() {
        let note = ui_text("Cannot commit a nested Git repository.");
        return Err(ChatError::Invalid(note));
    }
    // Keep untracked output out of the index without unstaging deliberate additions.
    apart.stage_rest("-u", &run)?;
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
        "--raw",
        "-z",
    ])?;
    for pair in raw.split('\0').collect::<Vec<_>>().as_chunks::<2>().0 {
        if pair[0].starts_with(":160000 ")
            || pair[0].split_whitespace().nth(1) == Some("160000")
            || pair[1].rsplit('/').next() == Some(".gitattributes")
        {
            let note = ui_text("Cannot commit submodule or .gitattributes changes.");
            return Err(ChatError::Invalid(note));
        }
    }
    run(&["commit", "-q", "-m", message])?;
    Ok(run(&["log", "-1", "--oneline", "--no-decorate"])?
        .trim()
        .to_string())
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
