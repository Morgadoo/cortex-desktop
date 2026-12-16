//! The files a new worktree gets from the main checkout: `.worktreeinclude`'s gitignore-style
//! globs over what git ignores, and `cortex.json`'s `env` paths over what git does not track.
//! Copied into the app's own data and linked into the worktree, so the task's processes read
//! them while the model's file tools, which refuse the app's data, cannot (design D2, D3).

use std::path::{Component, Path, PathBuf};

use glob::{MatchOptions, Pattern};

use super::super::git;
use crate::chat::error::ChatError;

pub(super) const INCLUDE_FILE: &str = ".worktreeinclude";
/// Bytes of `.worktreeinclude` read.
const INCLUDE_BYTES: u64 = 64 * 1024;
/// Files copied into one worktree at most.
const MAX_COPIES: usize = 2_000;
/// Bytes of one copied file at most.
const COPY_BYTES: u64 = 20 * 1024 * 1024;
/// Bytes copied into one worktree at most.
const TOTAL_BYTES: u64 = 200 * 1024 * 1024;

const GLOB: MatchOptions = MatchOptions {
    case_sensitive: true,
    require_literal_separator: true,
    require_literal_leading_dot: false,
};

/// One line of `.worktreeinclude`.
#[derive(Debug)]
struct Rule {
    pattern: Pattern,
    /// The pattern as written, without `!`, slashes at the ends: to see whether it points inside
    /// a directory.
    text: String,
    negate: bool,
    /// A trailing `/`: only a directory matches.
    dir_only: bool,
    /// A leading or inner `/`: matched against the path from the root, else against a name.
    anchored: bool,
}

/// `.worktreeinclude`'s rules, in order: the last that matches a path decides.
#[derive(Debug, Default)]
pub(super) struct IncludeRules(Vec<Rule>);

impl IncludeRules {
    /// Gitignore-style lines: blanks and `#` comments skipped, `!` negates, a trailing `/` means
    /// a directory, a leading or inner `/` anchors. A line that is not a valid glob is skipped.
    pub(super) fn parse(text: &str) -> Self {
        let rules = text
            .lines()
            .map(str::trim_end)
            .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
            .filter_map(|line| {
                let (negate, line) = match line.strip_prefix('!') {
                    Some(rest) => (true, rest),
                    None => (false, line.strip_prefix('\\').unwrap_or(line)),
                };
                let dir_only = line.ends_with('/');
                let line = line.trim_end_matches('/');
                let anchored = line.starts_with('/') || line.contains('/');
                let text = line.trim_start_matches('/').to_string();
                if text.is_empty() || text.split('/').any(|part| part == "..") {
                    return None;
                }
                let pattern = Pattern::new(&text).ok()?;
                Some(Rule {
                    pattern,
                    text,
                    negate,
                    dir_only,
                    anchored,
                })
            })
            .collect();
        Self(rules)
    }

    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Whether `rule` matches `path` itself (a `/`-separated path from the root).
    fn hits(rule: &Rule, path: &str, is_dir: bool) -> bool {
        if rule.dir_only && !is_dir {
            return false;
        }
        if rule.anchored {
            rule.pattern.matches_with(path, GLOB)
        } else {
            let name = path.rsplit('/').next().unwrap_or(path);
            rule.pattern.matches_with(name, GLOB)
        }
    }

    /// Whether the rules include `path`: a rule that matches it, or one of the directories it is
    /// in, includes or (negated) excludes it; the last such rule decides.
    pub(super) fn includes(&self, path: &str, is_dir: bool) -> bool {
        let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
        let mut included = false;
        for rule in &self.0 {
            let hit = (1..=parts.len()).any(|n| {
                let prefix = parts[..n].join("/");
                Self::hits(rule, &prefix, n < parts.len() || is_dir)
            });
            if hit {
                included = !rule.negate;
            }
        }
        included
    }

    /// Whether an ignored directory is worth walking: the rules include it, or an anchored
    /// rule points inside it.
    pub(super) fn reaches_into(&self, dir: &str) -> bool {
        let dir = dir.trim_end_matches('/');
        self.includes(dir, true)
            || self.0.iter().any(|rule| {
                !rule.negate && rule.anchored && rule.text.starts_with(&format!("{dir}/"))
            })
    }
}

/// Whether `rel` is a plain relative path inside a folder: no root, drive, `.`, `..`, backslash,
/// `.git` part or glob character, and not too long.
pub(super) fn plain_relative(rel: &str) -> bool {
    !rel.is_empty()
        && rel.len() <= 255
        && !rel.contains(['\\', '*', '?', '[', ']', '\0'])
        && Path::new(rel)
            .components()
            .all(|c| matches!(c, Component::Normal(n) if n != ".git"))
        && rel
            .split('/')
            .all(|p| !p.is_empty() && p != "." && p != "..")
}

/// `.worktreeinclude` in the main checkout, when it is there.
pub(super) fn read_rules(repo: &Path) -> IncludeRules {
    let path = repo.join(INCLUDE_FILE);
    let small = std::fs::symlink_metadata(&path)
        .is_ok_and(|m| m.file_type().is_file() && m.len() <= INCLUDE_BYTES);
    if !small {
        return IncludeRules::default();
    }
    std::fs::read_to_string(&path)
        .map(|t| IncludeRules::parse(&t))
        .unwrap_or_default()
}

/// The files of the main checkout `repo` (canonical) to copy into a new worktree: those
/// `.worktreeinclude` includes among what git ignores, then `env` entries git does not track.
/// Relative, `/`-separated, without duplicates.
pub(super) fn wanted(repo: &Path, rules: &IncludeRules, env: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if !rules.is_empty() {
        let listed = git(
            repo,
            &[
                "ls-files",
                "-z",
                "--others",
                "--ignored",
                "--exclude-standard",
                "--directory",
            ],
        )
        .unwrap_or_default();
        for entry in listed.split('\0').filter(|e| !e.is_empty()) {
            if out.len() >= MAX_COPIES {
                break;
            }
            if let Some(dir) = entry.strip_suffix('/') {
                if rules.reaches_into(dir) {
                    walk(repo, dir, rules, &mut out);
                }
            } else if rules.includes(entry, false) {
                out.push(entry.to_string());
            }
        }
    }
    for rel in env {
        let tracked = git(repo, &["ls-files", "-z", "--", rel]).is_some_and(|o| !o.is_empty());
        if !tracked && !out.contains(rel) {
            out.push(rel.clone());
        }
    }
    out.retain(|rel| plain_relative(rel));
    out.truncate(MAX_COPIES);
    out
}

/// The files under the ignored directory `dir` that the rules include, without following links.
fn walk(repo: &Path, dir: &str, rules: &IncludeRules, out: &mut Vec<String>) {
    for entry in walkdir::WalkDir::new(repo.join(dir))
        .follow_links(false)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_file())
    {
        if out.len() >= MAX_COPIES {
            return;
        }
        let Ok(rel) = entry.path().strip_prefix(repo) else {
            continue;
        };
        let rel = rel
            .components()
            .map(|c| c.as_os_str().to_string_lossy())
            .collect::<Vec<_>>()
            .join("/");
        if rules.includes(&rel, false) && !out.contains(&rel) {
            out.push(rel);
        }
    }
}

/// Makes the folders of `rel`'s parent under `root`, refusing any part that is a symbolic link
/// (a tracked link in the worktree could point outside it).
fn real_parent(root: &Path, rel: &str) -> Option<PathBuf> {
    let mut at = root.to_path_buf();
    let parts: Vec<&str> = rel.split('/').collect();
    for part in &parts[..parts.len().saturating_sub(1)] {
        at.push(part);
        match std::fs::symlink_metadata(&at) {
            Ok(m) if m.file_type().is_dir() => {}
            Ok(_) => return None,
            Err(_) => std::fs::create_dir(&at).ok()?,
        }
    }
    Some(at)
}

/// Copies each of `wanted` from the main checkout `repo` (canonical) into `store` and links it
/// into `worktree` (a copy there when the system refuses links: Windows without the right).
/// Only regular files whose real path is inside the repository, within the size limits, and
/// not already in the worktree. Returns the paths placed. Contents are never read into memory
/// as text, logged or shown: only names are.
pub(super) fn place(
    repo: &Path,
    worktree: &Path,
    store: &Path,
    wanted: &[String],
) -> Result<Vec<String>, ChatError> {
    let mut placed = Vec::new();
    let mut total = 0u64;
    for rel in wanted {
        let source = repo.join(rel);
        let regular = std::fs::symlink_metadata(&source)
            .ok()
            .filter(|m| m.file_type().is_file());
        let inside = source
            .canonicalize()
            .is_ok_and(|real| real.starts_with(repo));
        let Some(meta) = regular.filter(|_| inside) else {
            log::info!("not copying {rel} into the worktree: not a file inside the repository");
            continue;
        };
        if meta.len() > COPY_BYTES || total + meta.len() > TOTAL_BYTES {
            log::info!("not copying {rel} into the worktree: too large");
            continue;
        }
        let target = worktree.join(rel);
        if std::fs::symlink_metadata(&target).is_ok() {
            continue;
        }
        let (Some(_), Some(_)) = (real_parent(worktree, rel), real_parent(store, rel)) else {
            log::info!("not copying {rel} into the worktree: a folder on its way is a link");
            continue;
        };
        let copy = store.join(rel);
        std::fs::copy(&source, &copy).map_err(ChatError::internal)?;
        private(&copy);
        if !link(&copy, &target) {
            std::fs::copy(&source, &target).map_err(ChatError::internal)?;
            private(&target);
        }
        total += meta.len();
        placed.push(rel.clone());
    }
    Ok(placed)
}

/// Makes `store` (the task's folder for copies) with only its owner allowed in.
pub(super) fn make_store(store: &Path) -> Result<(), ChatError> {
    std::fs::create_dir_all(store).map_err(ChatError::internal)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let _ = std::fs::set_permissions(store, std::fs::Permissions::from_mode(0o700));
    }
    Ok(())
}

/// Only the owner may read a copied file.
fn private(file: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let _ = std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o600));
    }
    #[cfg(not(unix))]
    let _ = file;
}

/// A symbolic link at `at` to `to`; false when the system refuses one.
fn link(to: &Path, at: &Path) -> bool {
    #[cfg(unix)]
    return std::os::unix::fs::symlink(to, at).is_ok();
    #[cfg(windows)]
    return std::os::windows::fs::symlink_file(to, at).is_ok();
    #[cfg(not(any(unix, windows)))]
    {
        let _ = (to, at);
        false
    }
}
