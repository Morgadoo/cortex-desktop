//! Importing an archive of documents into a library.

use super::*;
use crate::chat::error::ChatError;
use crate::support::archive::{Archive, Limits, Refusal, SOME_PARTS};

/// Extensions an archive import reads; the rest (images, styles, scripts) are passed over.
pub(super) const ARCHIVE_EXTENSIONS: &[&str] = &[
    "md", "markdown", "txt", "csv", "tsv", "html", "htm", "pdf", "docx", "pptx", "odt", "odp",
    "json", "yaml", "yml", "org", "rst",
];

/// A page's name without the id Notion adds (`Trip plan 1a2b…(32 hex)`), with its folders:
/// `Projects/Trip plan 1a2b….md` → `Projects / Trip plan.md`.
pub(in crate::chat::grounding) fn archive_name(path: &str) -> String {
    let clean = |part: &str| -> String {
        let (stem, ext) = match part.rsplit_once('.') {
            Some((stem, ext)) if !stem.is_empty() && ext.len() <= 8 => (stem, Some(ext)),
            _ => (part, None),
        };
        let stem = match stem.rsplit_once(' ') {
            Some((head, id)) if id.len() == 32 && id.chars().all(|c| c.is_ascii_hexdigit()) => head,
            _ => stem,
        };
        let stem = stem.trim();
        match ext {
            Some(ext) => format!("{stem}.{ext}"),
            None => stem.to_string(),
        }
    };
    path.split('/')
        .filter(|p| !p.is_empty())
        .map(clean)
        .collect::<Vec<_>>()
        .join(" / ")
}

/// What one import unpacks at most, the archives inside it included.
pub(super) const ARCHIVE: Limits = Limits {
    part: 50 * 1024 * 1024,
    total: 300 * 1024 * 1024,
    ..SOME_PARTS
};

/// A file's path in the archive and its bytes, or why it was not read.
type ArchiveFile = (String, Result<Vec<u8>, Refusal>);

/// The readable files of a ZIP archive (a Notion or Confluence export, a folder of notes), as
/// names and bytes. ZIPs inside it (Notion splits large exports into parts) are opened too. `left` is what may still be unpacked ([`Archive::read`]).
pub(super) fn archive_files(
    bytes: &[u8],
    depth: u8,
    left: &mut u64,
) -> Result<Vec<ArchiveFile>, Refusal> {
    let mut archive = Archive::open(bytes, ARCHIVE)?;
    let mut out = Vec::new();
    for name in archive.names() {
        let path = name.replace('\\', "/");
        let path = path.strip_prefix("./").unwrap_or(&path);
        if path
            .split('/')
            .any(|p| p.starts_with("__MACOSX") || p.starts_with('.'))
        {
            continue;
        }
        let ext = path
            .rsplit_once('.')
            .map(|(_, e)| e.to_ascii_lowercase())
            .unwrap_or_default();
        if ext != "zip" && !ARCHIVE_EXTENSIONS.contains(&ext.as_str()) {
            continue;
        }
        let data = archive.read(&name, left);
        let inner = match (&data, ext.as_str()) {
            (Err(refusal), _) => Err(*refusal),
            (Ok(_), "zip") if depth >= 2 => continue,
            (Ok(data), "zip") => archive_files(data, depth + 1, left),
            _ => Ok(vec![(path.to_string(), data)]),
        };
        match inner {
            Ok(files) => out.extend(files),
            Err(Refusal::Full) => return Err(Refusal::Full),
            Err(refusal) => out.push((path.to_string(), Err(refusal))),
        }
    }
    Ok(out)
}

/// What an archive import did.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveReport {
    pub library: Library,
    pub added: usize,
    pub skipped: Vec<String>,
}

/// Adds every readable file of a ZIP archive to a library, one document each.
pub(in crate::chat) fn import_archive(
    config_dir: &Path,
    library_id: &str,
    bytes: &[u8],
) -> Result<ArchiveReport, ChatError> {
    let mut left = ARCHIVE.total;
    let files = archive_files(bytes, 0, &mut left).map_err(|e| match e {
        Refusal::Full => ChatError::Invalid("That archive is too large to import.".into()),
        other => reading::not_opened(other),
    })?;
    if files.is_empty() {
        return Err(ChatError::Invalid(
            "No pages or documents were found in that archive.".into(),
        ));
    }
    let scratch = std::env::temp_dir().join(format!("cortex-import-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&scratch).map_err(ChatError::internal)?;
    let mut added = 0;
    let mut skipped = Vec::new();
    let mut library = load(config_dir, library_id)?;
    for (i, (path, data)) in files.iter().enumerate() {
        let name = archive_name(path);
        let ext = path
            .rsplit_once('.')
            .map(|(_, e)| e.to_ascii_lowercase())
            .unwrap_or_default();
        // Read through a file, so every kind is read as when it is added from disk.
        let file = scratch.join(format!("{i}.{ext}"));
        let result = data.as_ref().map_err(|e| (*e).into()).and_then(|data| {
            if OFFICE_EXTENSIONS.contains(&ext.as_str()) {
                return reading::office_text_within(data, &ext, &mut left);
            }
            crate::chat::at_rest::write(&file, data).map_err(ChatError::internal)?;
            read_text(&file)
        });
        let _ = std::fs::remove_file(&file);
        match result.and_then(|text| add_text(config_dir, library_id, &name, &text)) {
            Ok(updated) => {
                library = updated;
                added += 1;
            }
            Err(e) => skipped.push(format!("{name}: {e}")),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
    Ok(ArchiveReport {
        library,
        added,
        skipped,
    })
}

impl Document {
    /// When the document last changed: its file's time for a mirrored folder, else when it was added.
    pub(super) fn changed_at(&self) -> DateTime<Utc> {
        self.modified
            .and_then(|secs| DateTime::from_timestamp(secs, 0))
            .unwrap_or(self.added_at)
    }
}
