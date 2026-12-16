//! Presentations (R2.16, design of `presentation-artifact`): a canvas of kind `slides` whose
//! source is Marp Markdown. This module reads a deck the way Marp does (its slides and the
//! directives that colour and number them), exports it to PDF (one page per slide, with the
//! document export's PDF writer) or Markdown, records each export in the envelope, and serves the
//! frame the window shows one slide at a time in.

mod frame;

use std::path::Path;

use cortex_artifacts::{ArtifactType, Envelope, ExportPath, MediaType, Slug, Uuid7};
use pulldown_cmark::{Event, Options, Parser};
use serde::{Deserialize, Serialize};

use crate::chat::artifacts::{ArtifactStore, NewExport};
use crate::chat::document_export::{slides_pdf, SlideText};
use crate::chat::error::ChatError;
use crate::support::error::StoreError;

pub(in crate::chat::toolkit) use frame::{SLIDES_HTML, SLIDES_PAGE};

/// The formats a presentation exports to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum PresentationFormat {
    Pdf,
    Markdown,
}

impl PresentationFormat {
    pub(in crate::chat) fn extension(self) -> &'static str {
        match self {
            PresentationFormat::Pdf => "pdf",
            PresentationFormat::Markdown => "md",
        }
    }

    /// The save dialog's filter name.
    pub(in crate::chat) fn filter(self) -> &'static str {
        match self {
            PresentationFormat::Pdf => "PDF",
            PresentationFormat::Markdown => "Markdown",
        }
    }

    /// The envelope's name for the format.
    fn slug(self) -> &'static str {
        match self {
            PresentationFormat::Pdf => "pdf",
            PresentationFormat::Markdown => "markdown",
        }
    }

    fn media_type(self) -> &'static str {
        match self {
            PresentationFormat::Pdf => "application/pdf",
            PresentationFormat::Markdown => "text/markdown",
        }
    }

    fn tool(self) -> &'static str {
        match self {
            PresentationFormat::Pdf => "cortex lopdf",
            PresentationFormat::Markdown => "cortex",
        }
    }
}

/// What the window is told after an export.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct PresentationExport {
    /// Characters the PDF's fonts could not show, written as `?`; always 0 for Markdown.
    #[cfg_attr(feature = "typescript", ts(type = "number"))]
    pub replaced: usize,
}

/// How a slide looks: the Marp directives the PDF keeps.
#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::chat) struct Look {
    pub background: Option<[f32; 3]>,
    pub color: Option<[f32; 3]>,
    /// Marp's `invert` class: a dark slide.
    pub invert: bool,
    pub paginate: bool,
}

/// Marp's default theme's text, and its `invert` colours.
const INK: [f32; 3] = [0.13, 0.13, 0.16];
const PAPER: [f32; 3] = [1.0, 1.0, 1.0];
const DARK_PAPER: [f32; 3] = [0.13, 0.13, 0.16];
const DARK_INK: [f32; 3] = [1.0, 1.0, 1.0];

impl Look {
    fn paper(&self) -> [f32; 3] {
        self.background
            .unwrap_or(if self.invert { DARK_PAPER } else { PAPER })
    }

    fn ink(&self) -> [f32; 3] {
        self.color
            .unwrap_or(if self.invert { DARK_INK } else { INK })
    }

    /// Applies one directive; unknown ones (theme, size…) are Marp's business, not the PDF's.
    fn set(&mut self, key: &str, value: &str) {
        let value = value.trim().trim_matches(['"', '\'']).trim();
        match key {
            "backgroundColor" => self.background = colour(value),
            "color" => self.color = colour(value),
            "paginate" => self.paginate = value.eq_ignore_ascii_case("true"),
            "class" => self.invert = value.split_whitespace().any(|c| c == "invert"),
            _ => {}
        }
    }
}

/// A CSS colour the PDF can use: `#rgb`, `#rrggbb`, `white` or `black`; anything else is left to
/// the default.
fn colour(value: &str) -> Option<[f32; 3]> {
    match value.to_ascii_lowercase().as_str() {
        "white" => return Some([1.0; 3]),
        "black" => return Some([0.0; 3]),
        _ => {}
    }
    let hex = value.strip_prefix('#')?;
    let digits: Vec<u8> = match hex.len() {
        3 => hex
            .chars()
            .map(|c| c.to_digit(16).map(|d| (d * 17) as u8))
            .collect::<Option<_>>()?,
        6 => (0..3)
            .map(|i| u8::from_str_radix(hex.get(i * 2..i * 2 + 2)?, 16).ok())
            .collect::<Option<_>>()?,
        _ => return None,
    };
    Some([0, 1, 2].map(|i| f32::from(digits[i]) / 255.0))
}

/// One slide: its Markdown without HTML comments, and its look.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::chat) struct Slide {
    pub markdown: String,
    pub look: Look,
}

/// A deck's front matter (the text between a first line `---` and the next `---` line) and the
/// rest; no front matter when the first line is not `---` or the block is not closed.
fn front_matter(markdown: &str) -> (Option<&str>, &str) {
    let mut lines = markdown.split_inclusive('\n');
    let Some(first) = lines.next() else {
        return (None, markdown);
    };
    if first.trim() != "---" {
        return (None, markdown);
    }
    let mut at = first.len();
    for line in lines {
        if line.trim() == "---" {
            return (
                Some(&markdown[first.len()..at]),
                &markdown[at + line.len()..],
            );
        }
        at += line.len();
    }
    (None, markdown)
}

/// The `key: value` lines of a front matter block or a comment.
fn directives(text: &str) -> impl Iterator<Item = (&str, &str)> {
    text.lines().filter_map(|line| {
        let (key, value) = line.split_once(':')?;
        let key = key.trim();
        (!key.is_empty() && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
            .then_some((key, value))
    })
}

/// A slide's text without its HTML comments, and the comments' contents.
fn without_comments(text: &str) -> (String, Vec<&str>) {
    let mut out = String::with_capacity(text.len());
    let mut comments = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find("<!--") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 4..];
        match after.find("-->") {
            Some(end) => {
                comments.push(&after[..end]);
                rest = &after[end + 3..];
            }
            None => {
                rest = "";
            }
        }
    }
    out.push_str(rest);
    (out, comments)
}

/// A deck's slides, split as Marp splits them (design D3): after the front matter, at every
/// top-level thematic break. A directive in the front matter applies to every slide; one in a
/// slide's comment applies from that slide on, or to that slide only when it starts with `_`.
pub(in crate::chat) fn split(markdown: &str) -> Vec<Slide> {
    let (head, body) = front_matter(markdown);
    let mut look = Look::default();
    for (key, value) in head.into_iter().flat_map(directives) {
        look.set(key, value);
    }
    // Top-level thematic breaks: the event comes between blocks, never inside one.
    let mut cuts = Vec::new();
    let mut depth = 0usize;
    let options = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH;
    for (event, range) in Parser::new_ext(body, options).into_offset_iter() {
        match event {
            Event::Start(_) => depth += 1,
            Event::End(_) => depth = depth.saturating_sub(1),
            Event::Rule if depth == 0 => cuts.push(range),
            _ => {}
        }
    }
    let mut parts = Vec::with_capacity(cuts.len() + 1);
    let mut from = 0;
    for cut in cuts {
        parts.push(&body[from..cut.start]);
        from = cut.end;
    }
    parts.push(&body[from..]);
    parts
        .into_iter()
        .map(|part| {
            let (text, comments) = without_comments(part);
            let mut this = look.clone();
            for (key, value) in comments.iter().flat_map(|c| directives(c)) {
                match key.strip_prefix('_') {
                    Some(local) => this.set(local, value),
                    None => {
                        look.set(key, value);
                        this.set(key, value);
                    }
                }
            }
            Slide {
                markdown: text.trim().to_string(),
                look: this,
            }
        })
        .collect()
}

/// The deck as a Markdown file Marp's own tools open as a deck: `marp: true` in its front
/// matter, added when missing.
pub(in crate::chat) fn marp_markdown(markdown: &str) -> String {
    match front_matter(markdown) {
        (Some(head), _) if directives(head).any(|(k, _)| k == "marp") => markdown.to_string(),
        (Some(_), _) => {
            let first = markdown.find('\n').map_or(markdown.len(), |i| i + 1);
            format!("{}marp: true\n{}", &markdown[..first], &markdown[first..])
        }
        (None, _) => format!("---\nmarp: true\n---\n\n{markdown}"),
    }
}

fn not_a_presentation(id: &str) -> ChatError {
    ChatError::Invalid(format!("`{id}` is not a presentation."))
}

/// The envelope of presentation `id`; any other artifact is refused.
fn presentation(store: &ArtifactStore, id: &str) -> Result<Envelope, ChatError> {
    let uuid: Uuid7 = id.parse().map_err(|_| not_a_presentation(id))?;
    match store.load(&uuid) {
        Ok(e) if e.artifact_type == ArtifactType::Slides => Ok(e),
        Ok(_) | Err(StoreError::NotFound { .. }) => Err(not_a_presentation(id)),
        Err(e) => Err(e.into()),
    }
}

/// The title of presentation `id`, to name the file in the save dialog.
pub(in crate::chat) fn title(config_dir: &Path, id: &str) -> Result<String, ChatError> {
    Ok(presentation(&ArtifactStore::local(config_dir), id)?.title)
}

/// Renders the head of presentation `id` as `format`, writes it to `target` and records the
/// export in the envelope, with a copy in the artifact's `exports/` (design D5).
pub(in crate::chat) fn export_to(
    config_dir: &Path,
    id: &str,
    format: PresentationFormat,
    target: &Path,
) -> Result<PresentationExport, ChatError> {
    let store = ArtifactStore::local(config_dir);
    let envelope = presentation(&store, id)?;
    let head = envelope
        .head_version()
        .ok_or_else(|| ChatError::internal("a presentation without a head version"))?;
    let markdown = store
        .files(head)?
        .into_iter()
        .find(|(path, _)| path.as_str() == envelope.source.path.as_str())
        .map(|(_, bytes)| String::from_utf8_lossy(&bytes).into_owned())
        .unwrap_or_default();
    let (bytes, replaced) = match format {
        PresentationFormat::Pdf => {
            let slides = split(&markdown);
            let pages: Vec<SlideText> = slides
                .iter()
                .enumerate()
                .map(|(i, s)| SlideText {
                    markdown: &s.markdown,
                    paper: s.look.paper(),
                    ink: s.look.ink(),
                    number: s.look.paginate.then_some(i + 1),
                })
                .collect();
            slides_pdf(&envelope.title, &pages)?
        }
        PresentationFormat::Markdown => (marp_markdown(&markdown).into_bytes(), 0),
    };
    // The person chose to take the file out of the store: written as it is.
    crate::chat::at_rest::write(target, &bytes).map_err(|e| {
        ChatError::Invalid(format!("{} could not be written: {e}", target.display()))
    })?;
    let recorded = store.record_export(
        &envelope.id,
        NewExport {
            format: Slug::try_from(format.slug()).map_err(ChatError::internal)?,
            path: ExportPath::try_from(format!("exports/slides.{}", format.extension()).as_str())
                .map_err(ChatError::internal)?,
            media_type: MediaType::try_from(format.media_type()).map_err(ChatError::internal)?,
            bytes,
            tool: Some(format.tool().into()),
            from_version: head.id,
        },
    )?;
    crate::chat::project_folder::copy_artifact(config_dir, &recorded);
    Ok(PresentationExport { replaced })
}

#[cfg(test)]
mod tests;
