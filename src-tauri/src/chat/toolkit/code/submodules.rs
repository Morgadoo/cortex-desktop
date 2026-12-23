//! What a repository says of its submodules, without looking into them: which it has, and the
//! commits that they are at.

use std::ffi::OsStr;
use std::path::Path;

use super::worktrees::run;
use super::ChangedFile;
use crate::chat::error::ChatError;

/// The mode of a submodule in the index and in a commit.
pub(super) const MODE: &str = "160000";

/// The submodules in the index, from the top of the repository.
pub(super) fn known(dir: &Path, env: &[(&str, &OsStr)]) -> Result<Vec<String>, ChatError> {
    let args = ["ls-files", "--stage", "-z", "--full-name", "--", ":/"];
    let staged = run(dir, &args, env)?;
    let submodules = staged
        .split_terminator('\0')
        .filter(|entry| entry.starts_with("160000 "))
        .filter_map(|entry| Some(entry.split_once('\t')?.1.to_string()));
    Ok(submodules.collect())
}

/// The submodules of the last commit that the index has no more, from the top of the repository.
fn gone(dir: &Path) -> Result<Vec<String>, ChatError> {
    let mut args = vec!["diff-index", "--cached", "--no-renames"];
    args.extend(["--ignore-submodules=dirty", "--raw", "-z", "HEAD"]);
    let raw = run(dir, &args, &[])?;
    let fields: Vec<&str> = raw.split('\0').collect();
    let changes = fields.as_chunks::<2>().0.iter();
    let gone = changes.filter(|[change, _]| {
        change.starts_with(":160000 ") && !change.starts_with(":160000 160000 ")
    });
    Ok(gone.map(|[_, name]| name.to_string()).collect())
}

/// The submodules that are at another commit than the last one records, or gone, as `diff-index`
/// shows them with `format`, without looking into them. Empty before the first commit.
pub(in crate::chat) fn moved(dir: &Path, format: &[&str]) -> Result<String, ChatError> {
    // Two questions at once, as each is a start of Git.
    let (names, gone) = std::thread::scope(|scope| {
        let gone = scope.spawn(|| gone(dir));
        (known(dir, &[]), gone.join())
    });
    let mut names = names?;
    match gone.map_err(|_| ChatError::internal("the index could not be read"))? {
        Ok(gone) => names.extend(gone),
        Err(_) if run(dir, &["rev-parse", "--verify", "-q", "HEAD"], &[]).is_err() => {
            return Ok(String::new());
        }
        Err(e) => return Err(e),
    }
    if names.is_empty() {
        return Ok(String::new());
    }
    let names: Vec<_> = names.iter().map(|n| format!(":(top,literal){n}")).collect();
    let mut args = vec!["diff-index", "--no-renames", "--ignore-submodules=dirty"];
    args.extend_from_slice(format);
    args.extend(["HEAD", "--"]);
    args.extend(names.iter().map(String::as_str));
    run(dir, &args, &[])
}

/// What `git diff` shows in `format` of the submodules that `range` changes, all or `only` some.
/// It leaves them out by itself (`diff.ignoreSubmodules`), as it would look into them: here only
/// the commits that they point at are compared, with those of the folder itself for `HEAD`.
pub(super) fn changed(
    path: &Path,
    range: &[&str],
    format: &[&str],
    only: &[String],
) -> Result<String, ChatError> {
    if range == ["HEAD"] {
        return moved(path, format);
    }
    // Without a last commit there is nothing to compare with.
    if range.is_empty() {
        return Ok(String::new());
    }
    let mut args = vec!["diff", "--no-renames", "--no-color", "--no-ext-diff"];
    args.push("--ignore-submodules=dirty");
    args.extend_from_slice(format);
    args.extend_from_slice(range);
    args.push("--");
    args.extend(only.iter().map(String::as_str));
    run(path, &args, &[])
}

/// The diff of the submodules in `files`, which `range` changes.
pub(super) fn diff(
    path: &Path,
    range: &[&str],
    files: &[ChangedFile],
) -> Result<String, ChatError> {
    let only: Vec<String> = files
        .iter()
        .filter(|file| file.submodule)
        .map(|file| format!(":(top,literal){}", file.path))
        .collect();
    if only.is_empty() {
        return Ok(String::new());
    }
    let patch = changed(path, range, &["-p", "--submodule=short"], &only)?;
    // Files that came in the place of a submodule are in the diff of the files.
    let starts = patch.match_indices("\ndiff --git ").map(|(at, _)| at + 1);
    let mut from = 0;
    let parts = starts.chain([patch.len()]).map(|to| {
        let part = &patch[from..to];
        from = to;
        part
    });
    let of_submodule = |part: &&str| {
        let mode = part.lines().nth(1).and_then(|line| line.rsplit(' ').next());
        mode == Some(MODE)
    };
    Ok(parts.filter(of_submodule).collect())
}
