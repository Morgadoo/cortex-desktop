//! Stages a folder, leaving out the repositories in it that are not its own.

use std::ffi::OsStr;
use std::path::Path;

use super::worktrees::run;
use crate::chat::error::ChatError;

/// What is not staged with the rest of a folder, as it is a repository of its own.
pub(in crate::chat) struct Apart {
    /// Those that this repository does not know, each as the pathspec that leaves it out.
    pub(in crate::chat) nested: Vec<String>,
    /// Its submodules, from its top.
    submodules: Vec<String>,
}

/// What to leave out in `dir`, with the index that `env` may name.
pub(in crate::chat) fn apart(dir: &Path, env: &[(&str, &OsStr)]) -> Result<Apart, ChatError> {
    Ok(Apart {
        nested: cortex_machines::task_shell::nested_repositories(dir)
            .map_err(ChatError::internal)?,
        submodules: submodules(dir, env)?,
    })
}

/// The submodules in the index, from the top of the repository.
fn submodules(dir: &Path, env: &[(&str, &OsStr)]) -> Result<Vec<String>, ChatError> {
    let args = ["ls-files", "--stage", "-z", "--full-name", "--", ":/"];
    let staged = run(dir, &args, env)?;
    let submodules = staged
        .split_terminator('\0')
        .filter(|entry| entry.starts_with("160000 "))
        .filter_map(|entry| Some(entry.split_once('\t')?.1.to_string()));
    Ok(submodules.collect())
}

/// The submodules that are at another commit than the last one records, as `diff-index` shows
/// them with `format`, without looking into them. Empty before the first commit.
pub(in crate::chat) fn moved(dir: &Path, format: &[&str]) -> Result<String, ChatError> {
    let names = submodules(dir, &[])?;
    if names.is_empty() || run(dir, &["rev-parse", "--verify", "-q", "HEAD"], &[]).is_err() {
        return Ok(String::new());
    }
    let names: Vec<_> = names.iter().map(|n| format!(":(top,literal){n}")).collect();
    let mut args = vec!["diff-index", "--no-renames", "--ignore-submodules=dirty"];
    args.extend_from_slice(format);
    args.extend(["HEAD", "--"]);
    args.extend(names.iter().map(String::as_str));
    run(dir, &args, &[])
}

impl Apart {
    /// Stages the rest of the folder, `all` of it (`-A`) or the files Git has already (`-u`), and
    /// no submodule. Git runs through `run`. `git add` would look into each submodule, with the
    /// settings that it has for itself.
    pub(in crate::chat) fn stage_files<E>(
        &self,
        all: &str,
        run: &dyn Fn(&[&str]) -> Result<String, E>,
    ) -> Result<(), E> {
        // Literal, so a name is never read as a pattern.
        let submodules = self.submodules.iter();
        let submodules = submodules.map(|n| format!(":(top,exclude,literal){n}"));
        let submodules: Vec<String> = submodules.collect();
        let mut add = vec!["add", all, "--"];
        add.extend(self.nested.iter().chain(&submodules).map(String::as_str));
        run(&add).map(drop)
    }

    /// [`Self::stage_files`], and the commit each submodule is at.
    pub(in crate::chat) fn stage_rest<E>(
        &self,
        all: &str,
        run: &dyn Fn(&[&str]) -> Result<String, E>,
    ) -> Result<(), E> {
        self.stage_files(all, run)?;
        if self.submodules.is_empty() {
            return Ok(());
        }
        let up = run(&["rev-parse", "--show-cdup"])?;
        let up = up.trim_end_matches('\n');
        for some in self.submodules.chunks(200) {
            let names: Vec<_> = some.iter().map(|name| format!("{up}{name}")).collect();
            let mut update = vec!["update-index", "--add", "--remove", "--"];
            update.extend(names.iter().map(String::as_str));
            run(&update)?;
        }
        Ok(())
    }
}
