//! Exporting a Documento to Word or PDF (R2.15, design of `document-export`): its Markdown,
//! read once into blocks, written by the app itself (no other program, nothing fetched), saved
//! where the person chose and recorded in the artifact's envelope against the version it came
//! from, so a later edit shows the export as out of date.

mod blocks;
mod docx;
mod pdf;

use std::path::Path;

use cortex_artifacts::{ArtifactType, Envelope, ExportPath, MediaType, Slug, Uuid7};
use serde::{Deserialize, Serialize};

use crate::chat::artifacts::{ArtifactStore, NewExport};
use crate::chat::error::ChatError;
use crate::support::error::StoreError;

/// The formats a document exports to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum DocumentFormat {
    Docx,
    Pdf,
}

impl DocumentFormat {
    pub(in crate::chat) fn extension(self) -> &'static str {
        match self {
            DocumentFormat::Docx => "docx",
            DocumentFormat::Pdf => "pdf",
        }
    }

    /// The save dialog's filter name.
    pub(in crate::chat) fn filter(self) -> &'static str {
        match self {
            DocumentFormat::Docx => "Word document",
            DocumentFormat::Pdf => "PDF",
        }
    }

    fn media_type(self) -> &'static str {
        match self {
            DocumentFormat::Docx => {
                "application/vnd.openxmlformats-officedocument.wordprocessingml.document"
            }
            DocumentFormat::Pdf => "application/pdf",
        }
    }

    fn tool(self) -> &'static str {
        match self {
            DocumentFormat::Docx => "cortex docx-rs",
            DocumentFormat::Pdf => "cortex lopdf",
        }
    }
}

/// What the window is told after an export.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct DocumentExport {
    /// Characters the PDF's fonts could not show, written as `?`; always 0 for Word.
    #[cfg_attr(feature = "typescript", ts(type = "number"))]
    pub replaced: usize,
}

/// One slide for [`slides_pdf`]: its Markdown (comments already removed) and its look.
pub(in crate::chat::toolkit) struct SlideText<'a> {
    pub markdown: &'a str,
    pub paper: [f32; 3],
    pub ink: [f32; 3],
    /// The number written on the slide (Marp's `paginate`), if any.
    pub number: Option<usize>,
}

/// A presentation's slides as a PDF, one page each, with the PDF writer documents use; returns
/// the file and how many characters its fonts could not show.
pub(in crate::chat::toolkit) fn slides_pdf(
    title: &str,
    slides: &[SlideText],
) -> Result<(Vec<u8>, usize), ChatError> {
    let slides: Vec<pdf::Slide> = slides
        .iter()
        .map(|s| pdf::Slide {
            blocks: blocks::parse(s.markdown),
            paper: s.paper,
            ink: s.ink,
            number: s.number,
        })
        .collect();
    let rendered = pdf::render_slides(title, &slides)?;
    Ok((rendered.bytes, rendered.replaced))
}

fn not_a_document(id: &str) -> ChatError {
    ChatError::Invalid(format!(
        "`{id}` is not a document; only documents export to Word or PDF."
    ))
}

/// The envelope of document `id`; any other artifact is refused.
fn document(store: &ArtifactStore, id: &str) -> Result<Envelope, ChatError> {
    let uuid: Uuid7 = id.parse().map_err(|_| not_a_document(id))?;
    match store.load(&uuid) {
        Ok(e) if e.artifact_type == ArtifactType::Document => Ok(e),
        Ok(_) | Err(StoreError::NotFound { .. }) => Err(not_a_document(id)),
        Err(e) => Err(e.into()),
    }
}

/// The title of document `id`, to name the file in the save dialog.
pub(in crate::chat) fn title(config_dir: &Path, id: &str) -> Result<String, ChatError> {
    Ok(document(&ArtifactStore::local(config_dir), id)?.title)
}

/// Renders the head of document `id` as `format`, writes it to `target` and records the
/// export in the envelope (with a copy in the artifact's `exports/`).
pub(in crate::chat) fn export_to(
    config_dir: &Path,
    id: &str,
    format: DocumentFormat,
    target: &Path,
) -> Result<DocumentExport, ChatError> {
    let store = ArtifactStore::local(config_dir);
    let envelope = document(&store, id)?;
    let head = envelope
        .head_version()
        .ok_or_else(|| ChatError::internal("a document without a head version"))?;
    let markdown = store
        .files(head)?
        .into_iter()
        .find(|(path, _)| path.as_str() == envelope.source.path.as_str())
        .map(|(_, bytes)| String::from_utf8_lossy(&bytes).into_owned())
        .unwrap_or_default();
    let blocks = blocks::parse(&markdown);
    let (bytes, replaced) = match format {
        DocumentFormat::Docx => (docx::render(&blocks)?, 0),
        DocumentFormat::Pdf => {
            let rendered = pdf::render(&envelope.title, &blocks)?;
            (rendered.bytes, rendered.replaced)
        }
    };
    // The person chose to take the file out of the store: written as it is.
    crate::chat::at_rest::write(target, &bytes).map_err(|e| {
        ChatError::Invalid(format!("{} could not be written: {e}", target.display()))
    })?;
    let ext = format.extension();
    let recorded = store.record_export(
        &envelope.id,
        NewExport {
            format: Slug::try_from(ext).map_err(ChatError::internal)?,
            path: ExportPath::try_from(format!("exports/document.{ext}").as_str())
                .map_err(ChatError::internal)?,
            media_type: MediaType::try_from(format.media_type()).map_err(ChatError::internal)?,
            bytes,
            tool: Some(format.tool().into()),
            from_version: head.id,
        },
    )?;
    crate::chat::project_folder::copy_artifact(config_dir, &recorded);
    Ok(DocumentExport { replaced })
}

/// A name for a text that has no title of its own: its first line with words, without Markdown
/// marks, short enough for a file.
pub(in crate::chat) fn text_title(markdown: &str) -> String {
    markdown
        .lines()
        .map(|line| {
            line.trim_start_matches(['#', '>', '-', ' '])
                .replace(['*', '_', '`'], "")
        })
        .map(|line| line.trim().to_string())
        .find(|line| !line.is_empty())
        .map_or_else(
            || "Text".to_string(),
            |line| crate::support::text::clip(&line, 60).trim_end().to_string(),
        )
}

/// Writes a text the reply set apart to `target`: as Word, as PDF, or as it is (`None`, Markdown).
/// Nothing is kept in the app: it is the person's file.
pub(in crate::chat) fn text_to(
    markdown: &str,
    format: Option<DocumentFormat>,
    target: &Path,
) -> Result<DocumentExport, ChatError> {
    let (bytes, replaced) = match format {
        None => (markdown.as_bytes().to_vec(), 0),
        Some(DocumentFormat::Docx) => (docx::render(&blocks::parse(markdown))?, 0),
        Some(DocumentFormat::Pdf) => {
            let rendered = pdf::render(&text_title(markdown), &blocks::parse(markdown))?;
            (rendered.bytes, rendered.replaced)
        }
    };
    crate::chat::at_rest::write(target, &bytes).map_err(|e| {
        ChatError::Invalid(format!("{} could not be written: {e}", target.display()))
    })?;
    Ok(DocumentExport { replaced })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::canvas;

    #[test]
    fn a_set_apart_text_is_written_as_word_pdf_or_markdown_and_named_by_its_first_line() {
        let out = tempfile::tempdir().unwrap();
        let text = "\n# **Regulamento** da festa\n\nOlá a todos.";
        assert_eq!(text_title(text), "Regulamento da festa");
        assert_eq!(text_title("  \n"), "Text");
        let path = |name: &str| out.path().join(name);
        text_to(text, None, &path("a.md")).unwrap();
        assert_eq!(std::fs::read_to_string(path("a.md")).unwrap(), text);
        text_to(text, Some(DocumentFormat::Pdf), &path("a.pdf")).unwrap();
        assert!(std::fs::read(path("a.pdf")).unwrap().starts_with(b"%PDF-"));
        text_to(text, Some(DocumentFormat::Docx), &path("a.docx")).unwrap();
        assert!(std::fs::read(path("a.docx")).unwrap().starts_with(b"PK"));
    }

    #[test]
    fn an_export_is_recorded_and_goes_out_of_date_after_an_edit() {
        let dir = tempfile::tempdir().unwrap();
        let out = tempfile::tempdir().unwrap();
        let doc = canvas::write(
            dir.path(),
            "c",
            None,
            Some("Plano"),
            blocks::RICH,
            "assistant",
        )
        .unwrap();
        let target = out.path().join("plano.pdf");
        let done = export_to(dir.path(), &doc.id, DocumentFormat::Pdf, &target).unwrap();
        assert_eq!(done.replaced, 0);
        assert!(std::fs::read(&target).unwrap().starts_with(b"%PDF-"));
        let store = ArtifactStore::local(dir.path());
        let envelope = store.load(&doc.id.parse().unwrap()).unwrap();
        let export = envelope.exports.clone().unwrap().remove(0);
        assert_eq!(export.format.as_str(), "pdf");
        assert_eq!(export.path.as_str(), "exports/document.pdf");
        assert_eq!(export.media_type.as_str(), "application/pdf");
        assert_eq!(export.from_version, envelope.head);
        assert!(!envelope.is_out_of_date(&export));

        // Word beside it: two exports, one per format.
        let docx = out.path().join("plano.docx");
        export_to(dir.path(), &doc.id, DocumentFormat::Docx, &docx).unwrap();
        assert!(std::fs::read(&docx).unwrap().starts_with(b"PK"));
        assert_eq!(store.load(&envelope.id).unwrap().exports.unwrap().len(), 2);

        canvas::write(
            dir.path(),
            "c",
            Some(&doc.id),
            None,
            "# Plano\n\nOutro texto.",
            "user",
        )
        .unwrap();
        let edited = store.load(&envelope.id).unwrap();
        for export in edited.exports.as_ref().unwrap() {
            assert_eq!(export.from_version, envelope.head);
            assert!(edited.is_out_of_date(export));
        }
    }

    #[test]
    fn only_documents_export() {
        let dir = tempfile::tempdir().unwrap();
        let sheet = canvas::write_kind(
            dir.path(),
            "c",
            None,
            Some("T"),
            "a,b\n1,2",
            "assistant",
            Some("sheet"),
        )
        .unwrap();
        let target = dir.path().join("x.docx");
        assert!(export_to(dir.path(), &sheet.id, DocumentFormat::Docx, &target).is_err());
        assert!(export_to(dir.path(), "not-an-id", DocumentFormat::Pdf, &target).is_err());
        assert!(!target.exists());
    }
}
