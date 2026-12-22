//! The result of the project's own tests, run by the app over a code task's files (change
//! `attempt-check`): what was run, over exactly which files, and whether the tests themselves
//! changed since the task began. A result belongs to a git tree ([`super::capture`]), so an
//! answer to older files never stands for the current ones.

use std::collections::HashSet;
use std::path::Path;

use chrono::{DateTime, Utc};
use cortex_kernel::verify::{judges, source_file, Judges};
use serde::{Deserialize, Serialize};

use super::{generated, git, CodeTask};
use crate::chat::error::ChatError;

/// Changed test files and settings named in a result; the rest are only counted.
const JUDGING_SHOWN: usize = 20;

/// How a check of a task's files ended.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum CheckOutcome {
    Passed,
    Failed,
    TimedOut,
    /// The files it judged changed while it ran.
    FilesMoved,
    /// Nothing on this computer can isolate the command.
    NoSandbox,
    NotAllowed,
    /// A program or package the tests need is not there.
    NotFound,
    Error,
}

/// One run of the task's check.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct AttemptCheck {
    pub command: String,
    /// The git tree of the files it judged.
    pub tree: String,
    pub outcome: CheckOutcome,
    pub exit_code: Option<i32>,
    /// It ran after the turn's one correction.
    pub corrected: bool,
    /// Test files and test settings changed since the task began, the first [`JUDGING_SHOWN`].
    pub judging: Vec<String>,
    pub judging_total: u32,
    /// The saved output's id, in the chat `conversation_id`.
    pub output: Option<String>,
    pub conversation_id: String,
    /// The turn's id, as the activity log has it.
    pub run: String,
    pub at: DateTime<Utc>,
    pub seconds: u32,
}

/// What a task's review shows of its check.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct TaskCheck {
    pub command: Option<String>,
    /// The usual command to offer when there is none.
    pub suggestion: Option<String>,
    pub result: Option<AttemptCheck>,
    /// Whether the result is about the files as they are now.
    pub current: bool,
}

/// The check of `task` as its review shows it, against its files now.
pub(super) fn check_view(config_dir: &Path, task: &CodeTask) -> TaskCheck {
    TaskCheck {
        command: task.environment.check_command().map(str::to_string),
        suggestion: suggested_check(config_dir, task),
        result: task.check.clone(),
        current: check_is_current(task),
    }
}

/// The files that differ between two trees, each with git's letter (`A`, `M`, `D`, `T`); a
/// rename is a deletion and an addition. `None` when git no longer has one of them.
fn differences(dir: &Path, before: &str, after: &str) -> Option<Vec<(char, String)>> {
    let args = ["diff", "--name-status", "-z", "--no-renames"];
    let out = git(dir, &[&args[..], &[before, after, "--"]].concat())?;
    let mut fields = out.split_terminator('\0');
    let mut files = Vec::new();
    while let (Some(status), Some(path)) = (fields.next(), fields.next()) {
        files.push((status.chars().next()?, path.to_string()));
    }
    // Build output and caches are not the attempt's, unless the repository versions them.
    if files
        .iter()
        .any(|(_, path)| generated::untracked_output(dir, path))
    {
        let tracked = git(dir, &["ls-files", "-z"])?;
        let tracked: HashSet<&str> = tracked.split_terminator('\0').collect();
        files.retain(|(_, path)| {
            tracked.contains(path.as_str()) || !generated::untracked_output(dir, path)
        });
    }
    Some(files)
}

/// Files that say which packages a project uses, which its own test command may bring up to
/// date (`cargo test` after a version change).
fn lockfile(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.ends_with(".lock") || matches!(name, "package-lock.json" | "pnpm-lock.yaml" | "go.sum")
}

/// Whether the files a check judged (`before`) moved while it ran (`after`): one of them changed
/// or went, or new source appeared. A report the tests wrote, or a lockfile, is not a move.
pub(in crate::chat) fn moved(dir: &Path, before: &str, after: &str) -> bool {
    before != after
        && differences(dir, before, after).is_none_or(|files| {
            files
                .iter()
                .any(|(status, path)| !lockfile(path) && (*status != 'A' || source_file(path)))
        })
}

/// Whether `check` answers for `command` and the files in the tree `now`.
fn covers(dir: &Path, check: &AttemptCheck, command: Option<&str>, now: &str) -> bool {
    command == Some(check.command.as_str())
        && (check.tree == now
            || differences(dir, &check.tree, now).is_some_and(|files| files.is_empty()))
}

/// Whether the task's result, if it has one, is about its files as they are now.
pub(in crate::chat) fn check_is_current(task: &CodeTask) -> bool {
    let dir = Path::new(&task.worktree);
    task.check.as_ref().is_some_and(|check| {
        super::capture(dir)
            .is_ok_and(|now| covers(dir, check, task.environment.check_command(), &now))
    })
}

/// Whether the files in `tree` already passed `command`.
pub(in crate::chat) fn already_passed(task: &CodeTask, command: &str, tree: &str) -> bool {
    task.check.as_ref().is_some_and(|check| {
        check.outcome == CheckOutcome::Passed
            && covers(Path::new(&task.worktree), check, Some(command), tree)
    })
}

/// The command to offer as the check of a task whose project names none: the usual one for the
/// files of the repository's own checkout, which the assistant does not work in.
pub(in crate::chat) fn suggested_check(config_dir: &Path, task: &CodeTask) -> Option<String> {
    if task.environment.check_command().is_some() {
        return None;
    }
    let repo = super::tasks::find_repo(config_dir, &task.repo_id).ok()?;
    super::tests_command(Path::new(&repo.path))
}

/// Makes the command the person was shown the check of this task and of the repository's next
/// ones. Another text is refused, so what runs is what they read.
pub(in crate::chat) fn use_check(
    config_dir: &Path,
    task_id: &str,
    shown: &str,
) -> Result<(), ChatError> {
    let mut task = super::load_task(config_dir, task_id)?;
    if suggested_check(config_dir, &task).as_deref() != Some(shown) {
        return Err(ChatError::Invalid(
            "The project's usual test command changed; look at it again.".into(),
        ));
    }
    super::tasks::set_check(config_dir, &task.repo_id, shown)?;
    task.environment.check = Some(shown.to_string());
    super::tasks::save_task(config_dir, &mut task)
}

/// The tests, and the settings that decide how they run, that differ between the commit the
/// task started from and `tree`. A new test takes nothing away, so it is not one of them; one
/// that was changed, deleted or renamed is, whichever turn did it.
pub(in crate::chat) fn changed_judges(
    dir: &Path,
    base: &str,
    tree: &str,
    command: &str,
) -> Vec<String> {
    let files = differences(dir, base, tree).unwrap_or_default();
    files
        .into_iter()
        .filter(|(status, path)| match judges(path) {
            _ if named(command, path) => true,
            Some(Judges::Setting) => true,
            Some(Judges::Test) => *status != 'A',
            None => {
                *status != 'A' && path.ends_with(".rs") && rust_tests_differ(dir, base, tree, path)
            }
        })
        .map(|(_, path)| path)
        .collect()
}

/// Whether `command` names the file `path` (`./run_tests.sh`), from the root or a folder of it.
fn named(command: &str, path: &str) -> bool {
    command
        .split(|c: char| c.is_whitespace() || matches!(c, ';' | '&' | '|' | '"' | '\'' | '='))
        .map(|word| word.trim_start_matches("./"))
        .filter(|word| !word.is_empty())
        .any(|word| path == word || path.strip_suffix(word).is_some_and(|p| p.ends_with('/')))
}

/// Whether the test module of a Rust file, which starts at its first `#[cfg(test)]`, was changed
/// or removed.
fn rust_tests_differ(dir: &Path, base: &str, tree: &str, path: &str) -> bool {
    let tests = |at: &str| {
        let text = git(dir, &["show", &format!("{at}:{path}")])?;
        Some(text[text.find("#[cfg(test)]")?..].to_string())
    };
    tests(base).is_some_and(|before| tests(tree).as_ref() != Some(&before))
}

impl AttemptCheck {
    /// Keeps the changed `judges` in the result.
    pub(in crate::chat) fn with_judges(mut self, mut judges: Vec<String>) -> Self {
        self.judging_total = judges.len() as u32;
        judges.truncate(JUDGING_SHOWN);
        self.judging = judges;
        self
    }
}

/// Records `check` as the task's result, unless the saved one answers for the current files and
/// this one does not, or neither does and the saved one is newer: chats of one task can end in
/// any order. Returns the result left out, whose output nobody will read.
pub(in crate::chat) fn record_check(
    config_dir: &Path,
    task_id: &str,
    check: AttemptCheck,
) -> Result<Option<AttemptCheck>, ChatError> {
    super::tasks::replace_check(
        config_dir,
        task_id,
        |task| {
            let Some(saved) = task.check.as_ref() else {
                return true;
            };
            let dir = Path::new(&task.worktree);
            let Ok(now) = super::capture(dir) else {
                return check.at >= saved.at;
            };
            let current = |c: &AttemptCheck| covers(dir, c, task.environment.check_command(), &now);
            current(&check) || (!current(saved) && check.at >= saved.at)
        },
        check.clone(),
    )
}

#[cfg(test)]
mod tests;
