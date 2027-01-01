//! The lockfiles in the last commit of a project's main checkout (rule 3 of design D7 of
//! `trusted-packages`). Never those of a working copy, nor of a task's branch: the assistant can
//! change both.

#![cfg_attr(
    not(any(test, target_os = "linux")),
    allow(dead_code, reason = "only Linux has the package store")
)]

use std::path::Path;

use cortex_packages::lockfile::{self, Committed, LARGEST};

use super::find::{is_passed_over, Is, MOST_FILES};
use crate::chat::code::{git_offline, main_checkout};

/// What the project of `folder`, where a command runs, already had. What cannot be read is not in
/// it, so its versions follow the other rules.
pub(super) fn committed(folder: &Path) -> Committed {
    let is_folder = |dir: &Path| Some(dir.join(".git").symlink_metadata().ok()?.is_dir());
    let mut trees = folder.ancestors();
    let main = match trees.find_map(|dir| Some((dir, is_folder(dir)?))) {
        Some((tree, false)) => main_checkout(tree),
        _ => Some(folder.to_path_buf()),
    };
    let git = |args: &[&str]| git_offline(main.as_deref()?, args);
    let mut committed = Committed::default();
    // One answer has the names and the numbers of what they were in that commit.
    let listed = git(&["ls-tree", "-r", "-l", "-z", "HEAD"]).unwrap_or_default();
    let lockfiles = listed.split('\0').filter_map(|entry| {
        let (facts, path) = entry.split_once('\t')?;
        let [mode, "blob", id, size] = facts.split_whitespace().collect::<Vec<_>>()[..] else {
            return None;
        };
        let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
        let is_read = mode != "120000" && size.parse::<usize>().is_ok_and(|size| size <= LARGEST);
        match Is::of(Path::new(folder), name)? {
            Is::Lockfile(kind) if is_read && !folder.split('/').any(is_passed_over) => {
                Some((kind, id))
            }
            _ => None,
        }
    });
    for (kind, id) in lockfiles.take(MOST_FILES) {
        let text = git(&["cat-file", "blob", id]);
        let contents = text.and_then(|text| lockfile::read(kind, text.as_bytes()).ok());
        contents.into_iter().for_each(|c| committed.add(c));
    }
    committed
}
