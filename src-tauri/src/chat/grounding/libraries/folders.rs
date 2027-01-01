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
    let failed = |e| about(Path::new(&file.source), ChatError::internal(e));
    let held = folder.hold(&file.relative).map_err(|e| match is_link(&e) {
        true => ChatError::Invalid(format!(
            "{} is a link now, so it was not read.",
            file.source
        )),
        false => failed(e),
    })?;
    let meta = held.metadata().map_err(failed)?;
    if !meta.is_file() {
        return Err(ChatError::Invalid(format!(
            "{} is no longer a file.",
            file.source
        )));
    }
    let mut bytes = Vec::new();
    held.read()
        .and_then(|mut file| file.read_to_end(&mut bytes))
        .map_err(failed)?;
    Ok((
        extract(Path::new(&file.source), bytes)?,
        modified_secs(&meta),
    ))
}

/// Brings a library's mirrored documents in line with its folders: new files are added, changed
/// ones re-read, and files that are gone (or folders no longer mirrored) leave the library.
pub(crate) fn sync(config_dir: &Path, library_id: &str) -> Result<SyncReport, ChatError> {
    let mut library = load(config_dir, library_id)?;
    let before = library.documents.clone();
    let docs = docs_dir(config_dir, library_id)?;
    std::fs::create_dir_all(&docs).map_err(ChatError::internal)?;
    let mut report = SyncReport::default();
    let (folders, mut files) = mirrored(&library.folders, &mut report);
    // Once each: a folder and one inside it can both be mirrored.
    let mut present = HashMap::new();
    files.retain(|f| present.insert(f.source.clone(), f.modified).is_none());
    // The copy of one that is gone or changed goes in `save_synced`, once the library is saved.
    let mut old = Vec::new();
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
        let now = present.get(&source);
        let unread = || {
            let of = |folder: &String| Path::new(&source).starts_with(folder);
            now.is_none() && report.replaced.iter().any(of)
        };
        if now == Some(&doc.modified) || unread() {
            keep.push(doc);
            continue;
        }
        if now.is_some() {
            old.push(doc);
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
            Err(e) => {
                // With its old time too, so the next sync tries again.
                let same = |d: &mut Document| d.source.as_ref() == Some(&file.source);
                library.documents.extend(old.extract_if(.., same));
                report.errors.push(e.to_string());
            }
        }
    }
    // A document re-read after a change was counted as added too.
    report.updated = old.len();
    report.added = report.added.saturating_sub(report.updated);
    // The sync that runs by itself has nobody to tell: the library's page does.
    library.not_read = report.replaced.clone();
    library.left_links = report.links.clone();
    save_synced(config_dir, &before, library)?;
    for folder in &report.replaced {
        log::warn!("{folder}: a link is in the place of this mirrored folder; it was not read");
    }
    Ok(report)
}

/// Saves what a sync changed in the documents it started from (`before`), into the library as it is
/// now: a sync takes minutes, in which the person may have changed the rest.
pub(super) fn save_synced(
    config_dir: &Path,
    before: &[Document],
    synced: Library,
) -> Result<(), ChatError> {
    let has = |documents: &[Document], id: &str| documents.iter().any(|d| d.id == id);
    let (_, mut gone) = change(config_dir, &synced.id, |now| {
        let mut gone = Vec::new();
        now.documents.retain(|d| {
            let leaves = has(before, &d.id) && !has(&synced.documents, &d.id);
            leaves.then(|| gone.push(d.id.clone()));
            !leaves
        });
        for doc in synced.documents.iter().filter(|d| !has(before, &d.id)) {
            // Another sync brought the same file at the same time.
            match now.documents.iter().any(|d| d.source == doc.source) {
                true => gone.push(doc.id.clone()),
                false => now.documents.push(doc.clone()),
            }
        }
        now.synced_at = Some(Utc::now());
        now.not_read = synced.not_read.clone();
        now.left_links = synced.left_links.clone();
        Ok(gone)
    })?;
    let docs = docs_dir(config_dir, &synced.id)?;
    gone.drain(..)
        .for_each(|id| drop_document_files(&docs, &id));
    Ok(())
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
