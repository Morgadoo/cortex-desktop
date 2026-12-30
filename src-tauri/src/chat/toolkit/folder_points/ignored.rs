//! The folders that Git ignores in a repository: what a picture leaves out when the folder is too
//! big with them.

use std::path::{Path, PathBuf};

/// The ignored folders of the repository `dir`, from it; none where it is no repository or Git
/// does not say. A single ignored file, such as `.env`, is not among them.
pub(super) fn folders(dir: &Path) -> Vec<PathBuf> {
    // One that is only inside a repository is not asked about: the Git folder is elsewhere.
    if dir.join(".git").symlink_metadata().is_err() {
        return Vec::new();
    }
    let args = [
        "ls-files",
        "--others",
        "--ignored",
        "--exclude-standard",
        "--directory",
        "-z",
    ];
    let listed = crate::chat::code::git_in(dir, &args, &[])
        .map_err(|e| e.to_string())
        .and_then(|mut git| git.output().map_err(|e| e.to_string()));
    match listed {
        Ok(listed) if listed.status.success() => listed
            .stdout
            .split(|b| *b == 0)
            .filter_map(|name| name.strip_suffix(b"/"))
            .filter_map(|name| Some(PathBuf::from(std::str::from_utf8(name).ok()?)))
            .collect(),
        Ok(_) => Vec::new(),
        Err(e) => {
            log::warn!("Git did not say what it ignores: {e}");
            Vec::new()
        }
    }
}
