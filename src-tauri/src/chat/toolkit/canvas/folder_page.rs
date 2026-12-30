//! An app from a page in the chat's own work folder (change `one-prompt-loop`).
//!
//! Code the model runs leaves its files in the chat's work folder, where the person has nothing
//! to open them with. A page there becomes an app: the page and the local text files it uses,
//! read once, from that folder only.

use std::path::Path;
use std::time::SystemTime;

use super::{bundle, AppFile};
use crate::chat::error::ChatError;

/// Bytes of one file, and of all the files of one app.
const FILE_BYTES: u64 = 1_000_000;
const APP_BYTES: usize = 4_000_000;
/// Files a folder may have for its page to be an app; past it, the page is a part of a project.
const FOLDER_FILES: usize = 40;
/// A smaller page is an example or a test.
const SMALLEST: usize = 3_000;
/// Files that say the folder is a project, whose page is not the result by itself.
const PROJECT: &[&str] = &[
    "package.json",
    "Cargo.toml",
    "pyproject.toml",
    "requirements.txt",
    "go.mod",
];
/// Text files an app can hold.
const TEXT: &[&str] = &[
    "html", "htm", "css", "js", "mjs", "json", "svg", "txt", "csv",
];

/// The text of an app made of `page` (its path in the work folder of `chat`) and the local files
/// it uses: the page alone, or a bundle in which the page is `index.html`.
pub(in crate::chat) fn app_of(
    config_dir: &Path,
    chat: &str,
    page: &str,
) -> Result<String, ChatError> {
    let refused = |why: &str| ChatError::Invalid(format!("`{page}` {why}"));
    let folder = crate::chat::sandbox::workspace(config_dir, chat)?;
    let root = folder
        .canonicalize()
        .map_err(|_| refused("is not in this chat's work folder."))?;
    let parts = crate::chat::code::safe_relative(page)
        .map_err(|_| refused("is not a path inside this chat's work folder."))?;
    let path = parts.join("/");
    let read = |rel: &str| crate::chat::code::read_confined(&root, rel, FILE_BYTES);
    let text = read(&path).ok_or_else(|| {
        refused("could not be read. Give the path of an HTML file under 1 MB in this chat's work folder.")
    })?;
    let beside = path
        .rsplit_once('/')
        .map_or(String::new(), |(dir, _)| format!("{dir}/"));
    let others: Vec<String> = crate::chat::outputs::files(config_dir, chat)
        .into_iter()
        .filter_map(|f| f.id.strip_prefix(&beside).map(String::from))
        .filter(|rel| format!("{beside}{rel}") != path && has_type(rel, TEXT))
        .collect();
    let mut files = vec![AppFile {
        path: "index.html".into(),
        content: text,
    }];
    let mut at = 0;
    // What the page names, then what those files name.
    while let Some(from) = files.get(at).map(|f| f.content.clone()) {
        at += 1;
        for rel in &others {
            let name = rel.rsplit('/').next().unwrap_or(rel);
            if files.iter().any(|f| f.path == *rel)
                || !(from.contains(rel.as_str()) || at > 1 && from.contains(name))
            {
                continue;
            }
            if let Some(content) = read(&format!("{beside}{rel}")) {
                files.push(AppFile {
                    path: rel.clone(),
                    content,
                });
            }
        }
    }
    if files.iter().map(|f| f.content.len()).sum::<usize>() > APP_BYTES {
        return Err(refused("and its files are too big for an app (4 MB)."));
    }
    match files.as_slice() {
        [page] => Ok(page.content.clone()),
        files => bundle(files),
    }
}

/// The page a turn that began at `since` left in the work folder of `chat`: the one whole page
/// made there, or its `index.html`. `None` in a folder that holds a project. A page made before
/// the turn is not taken, also when the turn changed it; nor is one whose file system does not
/// say when it was made.
pub(in crate::chat) fn left_behind(
    config_dir: &Path,
    chat: &str,
    since: SystemTime,
) -> Option<String> {
    let files = crate::chat::outputs::files(config_dir, chat);
    let name = |path: &str| path.rsplit('/').next().unwrap_or(path).to_string();
    if files.len() > FOLDER_FILES
        || files
            .iter()
            .any(|f| PROJECT.contains(&name(&f.id).as_str()))
    {
        return None;
    }
    let folder = crate::chat::sandbox::workspace(config_dir, chat).ok()?;
    let made = |path: &str| std::fs::symlink_metadata(folder.join(path)).and_then(|m| m.created());
    let pages: Vec<&str> = files
        .iter()
        .map(|f| f.id.as_str())
        .filter(|f| has_type(f, &["html", "htm"]) && made(f).is_ok_and(|at| at >= since))
        .collect();
    let mut index = pages.iter().filter(|p| name(p) == "index.html");
    let page = match (pages.as_slice(), index.next(), index.next()) {
        ([one], ..) => one,
        (_, Some(index), None) => index,
        _ => return None,
    };
    let app = app_of(config_dir, chat, page).ok()?;
    let whole = app.contains("</html>") || app.contains("</HTML>");
    (whole && app.len() >= SMALLEST).then(|| page.to_string())
}

fn has_type(path: &str, types: &[&str]) -> bool {
    path.rsplit_once('.')
        .is_some_and(|(_, ext)| types.contains(&ext.to_ascii_lowercase().as_str()))
}

/// The scripts, styles and modules an app's `content` loads from the internet, which an app has
/// no way to reach here; the libraries that come with Cortex are not among them.
pub(in crate::chat) fn from_the_internet(content: &str) -> Vec<String> {
    let Ok(remote) = regex::Regex::new(
        r#"(?i)(?:<script[^>]*\ssrc=|<link[^>]*\shref=|\bfrom\s*|\bimport\s*\(?\s*|@import\s+(?:url\()?|"\s*:\s*)["']?(https?://[^"'\s)>\\]+\.(?:m?js|css)|https?://(?:esm\.sh|cdn\.skypack\.dev|esm\.run|unpkg\.com|cdn\.jsdelivr\.net)/[^"'\s)>\\]+)"#,
    ) else {
        return Vec::new();
    };
    // In a bundle the pages are JSON strings: their quotes are escaped.
    let plain = super::frames::offline_libraries(&content.replace("\\\"", "\""));
    let mut found: Vec<String> = remote
        .captures_iter(&plain)
        .map(|c| c[1].to_string())
        .collect();
    found.sort();
    found.dedup();
    found.truncate(3);
    found
}

/// The title a page gives itself.
pub(in crate::chat) fn title_of(page: &str) -> Option<String> {
    let lower = page.to_ascii_lowercase();
    let from = lower.find("<title>")? + "<title>".len();
    let to = from + lower[from..].find("</title>")?;
    let title = page
        .get(from..to)?
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    (!title.is_empty()).then(|| crate::support::text::clip(title, 80))
}

#[cfg(test)]
mod tests;
