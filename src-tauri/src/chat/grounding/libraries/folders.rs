//! Mirrored folders: walking them and keeping the library in step with what changed.
//!
//! Each folder is held open and its files are reached from there without following links
//! (`support/folder.rs`), so only what is in the folder is read, also while it changes.

use super::*;
use crate::chat::error::ChatError;
use crate::support::folder::{is_link, Folder};
use crate::tools::allowed_folder::{AllowedFolder, Refused};

/// File types a mirrored folder indexes.
pub(super) const SYNC_EXTENSIONS: &[&str] = &[
    "pdf", "docx", "pptx", "odt", "odp", "md", "markdown", "txt", "html", "htm", "csv", "json",
    "yaml", "yml", "xml", "rs", "py", "js", "ts", "go", "java", "c", "cpp", "h", "sql", "log",
    "rst", "org", "tex",
];
/// Files indexed per folder, and how deep a folder is walked.
pub(super) const SYNC_MAX_FILES: usize = 2_000;
pub(super) const SYNC_MAX_DEPTH: usize = 6;

/// What a sync changed.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SyncReport {
    pub added: usize,
    pub updated: usize,
    pub removed: usize,
    pub errors: Vec<String>,
    /// Links in a mirrored folder that lead outside of it, by their place in it: not followed.
    pub links: Vec<String>,
    /// Mirrored folders with a link in their place: not read, and their documents stay.
    pub replaced: Vec<String>,
}

/// A file of a mirrored folder.
struct Mirrored {
    /// Its folder, by its place among the open ones.
    folder: usize,
    relative: PathBuf,
    /// Its path under the folder as the library names it.
    source: String,
    modified: Option<i64>,
}

fn is_document(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| SYNC_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
}

/// Whether the link at `relative` leads outside `folder`, to something that would be mirrored.
fn leads_outside(folder: &Folder, relative: &Path) -> bool {
    let Ok(target) = folder.path_of(relative).canonicalize() else {
        return false;
    };
    !target.starts_with(folder.path()) && (target.is_dir() || is_document(relative))
}

/// The documents under `relative`, sorted, and the links that lead outside.
fn walk(folder: &Folder, relative: &Path, files: &mut Vec<PathBuf>, links: &mut Vec<PathBuf>) {
    if relative.components().count() > SYNC_MAX_DEPTH || files.len() >= SYNC_MAX_FILES {
        return;
    }
    let Ok(mut entries) = folder.list(relative, usize::MAX) else {
        return;
    };
    entries.sort_by(|a, b| a.relative.cmp(&b.relative));
    for entry in entries {
        let path = entry.relative;
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        // Hidden files and folders, and build and dependency folders, are not documents.
        if name.starts_with('.')
            || matches!(
                name.as_ref(),
                "node_modules" | "target" | "__pycache__" | "venv" | ".venv"
            )
        {
            continue;
        }
        if entry.kind.is_symlink() {
            if leads_outside(folder, &path) {
                links.push(path);
            }
        } else if entry.kind.is_dir() {
            walk(folder, &path, files, links);
        } else if entry.kind.is_file() && is_document(&path) {
            files.push(path);
            if files.len() >= SYNC_MAX_FILES {
                return;
            }
        }
    }
}

fn modified_secs(meta: &std::fs::Metadata) -> Option<i64> {
    let m = meta.modified().ok()?;
    Some(m.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() as i64)
}

/// The library's folders, open, and the documents in them. A folder that is not there has none.
fn mirrored(folders: &[String], report: &mut SyncReport) -> (Vec<Folder>, Vec<Mirrored>) {
    let (mut open, mut found) = (Vec::new(), Vec::new());
    for name in folders {
        let base = Path::new(name);
        let folder = match Folder::allowed(&AllowedFolder::stored(base)) {
            Ok(folder) => folder,
            Err(Refused::Replaced) => {
                report.replaced.push(name.clone());
                continue;
            }
            Err(_) => continue,
        };
        let (mut files, mut links) = (Vec::new(), Vec::new());
        walk(&folder, Path::new(""), &mut files, &mut links);
        for relative in files {
            // Gone, or a link by now.
            let Ok(meta) = folder.hold(&relative).and_then(|file| file.metadata()) else {
                continue;
            };
            found.push(Mirrored {
                folder: open.len(),
                source: base.join(&relative).to_string_lossy().into_owned(),
                modified: modified_secs(&meta),
                relative,
            });
        }
        let named = |link: PathBuf| link.to_string_lossy().into_owned();
        report.links.extend(links.into_iter().map(named));
        open.push(folder);
    }
    (open, found)
}

/// The text of `file`, read from the file that is held, and when that one last changed.
fn read(folder: &Folder, file: &Mirrored) -> Result<(String, Option<i64>), ChatError> {
    use std::io::Read as _;
    let held = folder.hold(&file.relative).map_err(|e| match is_link(&e) {
        true => ChatError::Invalid(format!(
            "{} is a link now, so it was not read.",
            file.source
        )),
        false => ChatError::internal(e),
    })?;
    let meta = held.metadata().map_err(ChatError::internal)?;
    if !meta.is_file() {
        return Err(ChatError::Invalid(format!(
            "{} is no longer a file.",
            file.source
        )));
    }
    let mut bytes = Vec::new();
    held.read()
        .and_then(|mut file| file.read_to_end(&mut bytes))
        .map_err(ChatError::internal)?;
    Ok((
        extract(Path::new(&file.source), bytes)?,
        modified_secs(&meta),
    ))
}

/// Brings a library's mirrored documents in line with its folders: new files are added, changed
/// ones re-read, and files that are gone (or folders no longer mirrored) leave the library.
pub(crate) fn sync(config_dir: &Path, library_id: &str) -> Result<SyncReport, ChatError> {
    let mut library = load(config_dir, library_id)?;
    let docs = docs_dir(config_dir, library_id)?;
    std::fs::create_dir_all(&docs).map_err(ChatError::internal)?;
    let mut report = SyncReport::default();
    let (folders, files) = mirrored(&library.folders, &mut report);
    let present: HashMap<&str, Option<i64>> = files
        .iter()
        .map(|file| (file.source.as_str(), file.modified))
        .collect();
    // Gone, or changed: the old copy goes.
    let mut keep = Vec::new();
    for doc in std::mem::take(&mut library.documents) {
        // Documents from connectors are kept in step by `sync_connectors`.
        let Some(source) = doc
            .source
            .clone()
            .filter(|s| !s.starts_with(CONNECTOR_SOURCE))
        else {
            keep.push(doc);
            continue;
        };
        let now = present.get(source.as_str());
        let unread = || {
            let of = |folder: &String| Path::new(&source).starts_with(folder);
            now.is_none() && report.replaced.iter().any(of)
        };
        if now == Some(&doc.modified) || unread() {
            keep.push(doc);
            continue;
        }
        drop_document_files(&docs, &doc.id);
        if now.is_some() {
            report.updated += 1;
        } else {
            report.removed += 1;
        }
    }
    library.documents = keep;
    let known: std::collections::HashSet<String> = library
        .documents
        .iter()
        .filter_map(|d| d.source.clone())
        .collect();
    for file in files {
        if known.contains(&file.source) {
            continue;
        }
        match read(&folders[file.folder], &file) {
            Ok((text, modified)) => {
                let doc = Document {
                    id: uuid::Uuid::new_v4().to_string(),
                    // The path inside the folder, so files with the same name stay apart.
                    name: file.relative.to_string_lossy().into_owned(),
                    chars: text.chars().count(),
                    added_at: Utc::now(),
                    modified,
                    source: Some(file.source),
                };
                crate::chat::at_rest::write(docs.join(format!("{}.txt", doc.id)), text)
                    .map_err(ChatError::internal)?;
                library.documents.push(doc);
                report.added += 1;
            }
            // Files without text (scans, empty files) are skipped quietly; others say why.
            Err(e)
                if e.to_string().contains("no readable text")
                    || e.to_string().contains("no text layer") => {}
            Err(e) => report.errors.push(e.to_string()),
        }
    }
    // A document re-read after a change was counted as added too.
    report.added = report.added.saturating_sub(report.updated);
    library.synced_at = Some(Utc::now());
    // The sync that runs by itself has nobody to tell: the library's page does.
    library.not_read = report.replaced.clone();
    library.left_links = report.links.clone();
    save(config_dir, &library)?;
    for folder in &report.replaced {
        log::warn!("{folder}: a link is in the place of this mirrored folder; it was not read");
    }
    Ok(report)
}

/// Removes a document's text and its embeddings.
pub(super) fn drop_document_files(docs: &Path, id: &str) {
    let _ = std::fs::remove_file(docs.join(format!("{id}.txt")));
    if let Ok(entries) = std::fs::read_dir(docs) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with(&format!("{id}.")) && name.ends_with(".vec.json") {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
}
