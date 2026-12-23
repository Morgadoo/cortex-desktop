//! What is lost for good when a code task's folder is deleted. The snapshot that a removal makes
//! holds what git can see; this names the rest: files that git ignores, repositories inside the
//! folder, and what cannot be read. Every path that deletes such a folder asks here first.
//!
//! An ignored path is the person's work unless a tool made it or the main checkout has the same,
//! byte for byte. Names such as `node_modules` are a tool's wherever they are; `target`, `dist`,
//! `build` and `coverage` are ordinary words too, so something beside them must say so. A file of
//! the person's inside a folder that counts as a tool's is still missed.

use std::io::{BufRead as _, Read as _};
use std::path::Path;

use serde::Serialize;

use crate::chat::error::ChatError;

/// How many names a question shows.
const NAMED: usize = 5;

/// Folders with ordinary names, and the files beside one that say a tool makes it.
const OUTPUT: &[(&str, &[&str])] = &[
    ("target", &["Cargo.toml", "pom.xml"]),
    (
        "dist",
        &["package.json", "pyproject.toml", "setup.py", "Cargo.toml"],
    ),
    (
        "build",
        &[
            "package.json",
            "pyproject.toml",
            "setup.py",
            "build.gradle",
            "build.gradle.kts",
        ],
    ),
    ("coverage", &["package.json"]),
];

/// How a `CACHEDIR.TAG` starts (<https://bford.info/cachedir/>).
const CACHE_TAG: &[u8] = b"Signature: 8a477f597d28d172789f06886806bc55";

/// Files and folders of which no copy is kept: the first few, and how many more.
#[derive(Debug, Clone, Default, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct Lost {
    /// From the top of the task's folder, a folder with a `/` at its end.
    pub names: Vec<String>,
    pub more: u32,
}

impl Lost {
    fn add(&mut self, name: &str) {
        if self.names.len() < NAMED {
            self.names.push(name.to_string());
        } else {
            self.more += 1;
        }
    }

    pub(in crate::chat) fn is_empty(&self) -> bool {
        self.names.is_empty()
    }
}

/// The work in a folder that is in no commit.
#[derive(Debug, Default)]
pub(in crate::chat) struct Unsaved {
    /// Files with changes that a snapshot keeps, new ones included.
    pub(in crate::chat) uncommitted: u32,
    /// What no snapshot keeps.
    pub(in crate::chat) lost: Lost,
    /// Whether git itself would refuse to remove the folder.
    pub(super) refused: bool,
}

/// What `dir`, a worktree of the checkout `main`, holds that is in no commit. An error means that
/// git could not say, and then the folder must stay.
pub(in crate::chat) fn unsaved(dir: &Path, main: &Path) -> Result<Unsaved, ChatError> {
    let dir = &dir.canonicalize().map_err(ChatError::internal)?;
    let args = [
        "status",
        "--porcelain",
        "-z",
        "--untracked-files=all",
        "--ignored=matching",
    ];
    let (listed, warnings) = super::worktrees::run_saying(dir, &args)?;
    let mut found = Unsaved::default();
    let mut entries = listed.split_terminator('\0');
    while let Some(entry) = entries.next() {
        let (state, name) = entry.split_at_checked(3).unwrap_or((entry, ""));
        if state == "!! " {
            if !kept_elsewhere(dir, main, Path::new(name)) {
                found.lost.add(name);
            }
            continue;
        }
        found.refused = true;
        // All files are listed, so a new folder is a repository of its own: no snapshot has it.
        if state == "?? " && name.ends_with('/') {
            found.lost.add(name);
            continue;
        }
        found.uncommitted += 1;
        if state.contains(['R', 'C']) {
            entries.next(); // The name it had.
        }
    }
    // Git leaves out a folder that it cannot open, and only warns.
    for line in warnings.lines() {
        let folder = line.strip_prefix("warning: could not open directory '");
        if let Some((folder, _)) = folder.and_then(|rest| rest.rsplit_once("': ")) {
            found.lost.add(folder);
        }
    }
    // The snapshot has the commit that a submodule is at, and nothing else of it. Without
    // changes, the removal is refused as long as there is one.
    if found.refused {
        for name in super::submodules::known(dir, &[])? {
            if dir.join(&name).join(".git").symlink_metadata().is_ok() {
                found.lost.add(&format!("{name}/"));
            }
        }
    }
    Ok(found)
}

/// Whether nothing is lost with the ignored `path` of `dir`: a tool made it, or `main` has the
/// same. What cannot be read counts as lost.
fn kept_elsewhere(dir: &Path, main: &Path, path: &Path) -> bool {
    if made_by_a_tool(dir, path) {
        return true;
    }
    let here = dir.join(path);
    let Ok(meta) = here.symlink_metadata() else {
        return false;
    };
    if meta.is_dir() {
        return std::fs::read_dir(&here).is_ok_and(|mut entries| {
            entries.all(|e| e.is_ok_and(|e| kept_elsewhere(dir, main, &path.join(e.file_name()))))
        });
    }
    let there = main.join(path);
    if meta.is_symlink() {
        let target = std::fs::read_link(&here).ok();
        return target.is_some() && target == std::fs::read_link(&there).ok();
    }
    // A link in the checkout may lead back to the very file that goes.
    let apart = there
        .canonicalize()
        .is_ok_and(|real| !real.starts_with(dir));
    meta.is_file() && apart && same(&here, &there).unwrap_or(false)
}

/// Whether two files have the same bytes.
fn same(one: &Path, other: &Path) -> std::io::Result<bool> {
    let meta = other.metadata()?;
    if !meta.is_file() || meta.len() != one.metadata()?.len() {
        return Ok(false);
    }
    let mut one = std::io::BufReader::new(std::fs::File::open(one)?);
    let mut other = std::io::BufReader::new(std::fs::File::open(other)?);
    loop {
        let (a, b) = (one.fill_buf()?, other.fill_buf()?);
        let both = a.len().min(b.len());
        if both == 0 {
            return Ok(a.is_empty() && b.is_empty());
        }
        if a[..both] != b[..both] {
            return Ok(false);
        }
        one.consume(both);
        other.consume(both);
    }
}

/// Whether the ignored `path` of `dir` is what a tool makes and can make again. Stricter than
/// [`super::generated`], which decides what a review shows and deletes nothing.
fn made_by_a_tool(dir: &Path, path: &Path) -> bool {
    let named = |path: &str| {
        use cortex_machines::task_shell::generated_path;
        // The second for the folder itself, or a link in its place.
        generated_path(path) || generated_path(&format!("{path}/."))
    };
    path.to_str().is_some_and(named) || path.ancestors().any(|folder| is_output(dir, folder))
}

/// Whether `folder` has the name of build output and something beside it, or its own cache tag,
/// says that a tool makes it.
fn is_output(dir: &Path, folder: &Path) -> bool {
    let name = folder.file_name().and_then(|n| n.to_str());
    let Some((name, beside)) = OUTPUT.iter().find(|(output, _)| Some(*output) == name) else {
        return false;
    };
    let full = dir.join(folder);
    if !full.symlink_metadata().is_ok_and(|m| m.is_dir()) {
        return false;
    }
    beside.iter().any(|f| full.with_file_name(f).is_file())
        || (*name == "target" && has_cache_tag(&full))
}

fn has_cache_tag(folder: &Path) -> bool {
    let tag = folder.join("CACHEDIR.TAG");
    let mut start = Vec::new();
    tag.is_file()
        && std::fs::File::open(tag)
            .and_then(|f| f.take(CACHE_TAG.len() as u64).read_to_end(&mut start))
            .is_ok()
        && start == CACHE_TAG
}
