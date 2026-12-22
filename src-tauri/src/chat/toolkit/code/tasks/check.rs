//! The records a task's check lives in: the result with the task, the chosen command with its
//! repository.
use super::*;

/// Puts `check` in the saved task when `accept` says so of the task as it is; returns the result
/// that is not kept, if any.
pub(in super::super) fn replace_check(
    config_dir: &Path,
    task_id: &str,
    accept: impl FnOnce(&CodeTask) -> bool,
    check: super::super::AttemptCheck,
) -> Result<Option<super::super::AttemptCheck>, ChatError> {
    let path = task_path(
        config_dir,
        &load_task(config_dir, task_id)?.repo_id,
        task_id,
    )?;
    let _one_writer = cortex_store::file_lock::hold(&path);
    let mut task = load_task(config_dir, task_id)?;
    if !accept(&task) {
        return Ok(Some(check));
    }
    let replaced = task.check.replace(check);
    store::write_json(&path, &task)?;
    Ok(replaced)
}

/// Keeps the test command the person chose for a repository that names none.
pub(in super::super) fn set_check(
    config_dir: &Path,
    repo_id: &str,
    command: &str,
) -> Result<(), ChatError> {
    update_repo(config_dir, repo_id, |repo| {
        repo.check = Some(command.to_string())
    })
}
