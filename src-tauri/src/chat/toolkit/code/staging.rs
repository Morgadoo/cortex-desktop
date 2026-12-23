//! Stages a folder, leaving out the repositories in it that are not its own.

use std::ffi::OsStr;
use std::path::Path;

use super::folder_git::untracked;
use super::submodules;
use crate::chat::error::ChatError;

/// What is not staged with the rest of a folder, as it is a repository of its own.
pub(in crate::chat) struct Apart {
    /// Those that this repository does not know, from the folder.
    pub(in crate::chat) nested: Vec<String>,
    /// Its submodules, from its top.
    submodules: Vec<String>,
}

/// What to leave out in `dir`, with the index that `env` may name.
pub(in crate::chat) fn apart(dir: &Path, env: &[(&str, &OsStr)]) -> Result<Apart, ChatError> {
    // Two questions at once, as each is a start of Git.
    let (names, submodules) = std::thread::scope(|scope| {
        let submodules = scope.spawn(|| submodules::known(dir, env));
        (untracked(dir), submodules.join())
    });
    let submodules =
        submodules.map_err(|_| ChatError::internal("the index could not be read"))??;
    let names = names?;
    let nested = names.iter().filter_map(|name| name.strip_suffix('/'));
    Ok(Apart {
        nested: nested.map(str::to_string).collect(),
        submodules,
    })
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
        let nested = self.nested.iter().map(|n| format!(":(exclude,literal){n}"));
        let submodules = self.submodules.iter();
        let submodules = submodules.map(|n| format!(":(top,exclude,literal){n}"));
        let left: Vec<String> = nested.chain(submodules).collect();
        let mut add = vec!["add", all, "--"];
        add.extend(left.iter().map(String::as_str));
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
