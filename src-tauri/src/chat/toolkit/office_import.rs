//! Importing Word, PowerPoint and Excel files as artifacts (R4.7, report 09 §12; design of
//! `office-import-templates`): a `.docx` becomes a Documento (Markdown), a `.pptx` an
//! Apresentação (Marp Markdown), a `.xlsx` a Folha (CSV, one `## Sheet:` block per worksheet).
//!
//! The file is untrusted: [`package`] reads it under size and ratio limits before anything else
//! looks at it, [`xml`] refuses document type declarations, and nothing in it is fetched or run.
//! The original is kept with the artifact (in the store's blobs, named in its provenance), so
//! nothing is lost even where the conversion loses something, and the import says what it left
//! out ([`LeftOut`]). Importing is the person's action: no model tool calls it.

mod docx;
mod formulas;
mod markdown;
mod package;
mod pptx;
pub(in crate::chat::toolkit) mod xlsx;
mod xml;

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::chat::error::ChatError;
use crate::chat::sheets::Readers;
#[cfg(test)]
use crate::support::archive::zip_of;
use crate::support::archive::Refusal;
use package::{Package, LIMITS};

/// The formats an import reads, by extension. Macro-enabled files (`.docm`, `.pptm`, `.xlsm`)
/// are not among them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OfficeFormat {
    Docx,
    Pptx,
    Xlsx,
}

impl OfficeFormat {
    fn of(name: &str) -> Option<Self> {
        let ext = name.rsplit_once('.')?.1.to_ascii_lowercase();
        match ext.as_str() {
            "docx" => Some(Self::Docx),
            "pptx" => Some(Self::Pptx),
            "xlsx" => Some(Self::Xlsx),
            _ => None,
        }
    }

    /// The canvas kind the file becomes.
    fn kind(self) -> &'static str {
        match self {
            Self::Docx => "document",
            Self::Pptx => "slides",
            Self::Xlsx => "sheet",
        }
    }
}

/// Why a file was not imported; the window says each in a whole sentence.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum ImportRefusal {
    /// Not `.docx`, `.pptx` or `.xlsx`.
    Unsupported,
    /// Larger than the import reads (the file, or what it unpacks to).
    TooLarge,
    /// Not a readable package.
    Damaged,
    /// A workbook that its reader could not open, or that ended it.
    Unreadable,
    /// Protected with a password, or an old binary Office file.
    Protected,
    /// Built to harm a reader: a zip bomb, a document type declaration, paths that climb out.
    Unsafe,
}

impl From<Refusal> for ImportRefusal {
    fn from(refusal: Refusal) -> Self {
        match refusal {
            Refusal::TooLarge | Refusal::Full => Self::TooLarge,
            Refusal::Damaged => Self::Damaged,
            Refusal::Unreadable => Self::Unreadable,
            Refusal::Protected => Self::Protected,
            Refusal::Ratio | Refusal::Overlapping => Self::Unsafe,
        }
    }
}

/// What an import leaves out, by kind (design D8).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum LeftKind {
    Comments,
    Footnotes,
    HeadersFooters,
    /// Imported as accepted; their history is not.
    TrackedChanges,
    /// Images at an address, never downloaded.
    LinkedImages,
    /// Images too large or in a format the window does not show.
    Images,
    /// Charts, video, sound and embedded objects.
    Objects,
    /// Never run.
    Macros,
    /// Those that Cortex does not calculate as the file does, imported as their last values.
    Formulas,
    /// Slides, sheets, rows or columns past the limits.
    Truncated,
    Sheets,
}

/// One kind of thing left out, and how many.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct LeftOut {
    pub what: LeftKind,
    pub count: u32,
}

/// The counts a converter keeps while it reads.
#[derive(Default, Debug, Serialize, Deserialize)]
struct Left(BTreeMap<LeftKind, u32>);

impl Left {
    fn add(&mut self, what: LeftKind, n: u32) {
        if n > 0 {
            *self.0.entry(what).or_default() += n;
        }
    }

    fn list(&self) -> Vec<LeftOut> {
        self.0
            .iter()
            .map(|(&what, &count)| LeftOut { what, count })
            .collect()
    }
}

/// A converter's result: the artifact's content, a title when the file names one, and what it
/// left out.
#[derive(Serialize, Deserialize)]
struct Converted {
    content: String,
    title: Option<String>,
    left: Left,
}

/// An imported file, as the window is told.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct ImportedFile {
    pub id: String,
    pub title: String,
    /// The canvas kind it became: `document`, `slides` or `sheet`.
    pub kind: String,
    pub left: Vec<LeftOut>,
}

/// The result of an import: the artifact, or why the file was refused.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "outcome", rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum ImportOutcome {
    Imported(ImportedFile),
    Refused { reason: ImportRefusal },
}

/// The file's own title (`docProps/core.xml`), when it has one.
fn core_title(package: &Package) -> Option<String> {
    let core = package.xml("docProps/core.xml").ok()??;
    let title = core.child("title")?.text();
    let title = title.trim();
    (!title.is_empty()).then(|| title.to_string())
}

/// Macros a package carries, which an import never runs.
fn count_macros(package: &Package, left: &mut Left) {
    if package
        .names()
        .any(|n| n.ends_with("vbaProject.bin") || n.contains("/activeX/"))
    {
        left.add(LeftKind::Macros, 1);
    }
}

/// `bytes`, the file `name`, converted into the content of its artifact.
fn convert(
    readers: &Readers,
    name: &str,
    bytes: &[u8],
) -> Result<(OfficeFormat, Converted), ImportRefusal> {
    let format = OfficeFormat::of(name).ok_or(ImportRefusal::Unsupported)?;
    let package = Package::open(bytes, &LIMITS)?;
    let mut converted = match format {
        OfficeFormat::Docx => docx::convert(&package)?,
        OfficeFormat::Pptx => pptx::convert(&package)?,
        OfficeFormat::Xlsx => xlsx::convert(readers, &package, bytes)?,
    };
    count_macros(&package, &mut converted.left);
    if let Some(title) = core_title(&package) {
        converted.title = Some(title);
    }
    Ok((format, converted))
}

/// The file's name without its extension, as a title.
fn stem(name: &str) -> String {
    let file = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let stem = file.rsplit_once('.').map_or(file, |(s, _)| s).trim();
    if stem.is_empty() {
        "Imported file".into()
    } else {
        stem.to_string()
    }
}

/// Imports `bytes`, the file `name`, as a new artifact owned by `owner`: a chat (it then rides
/// in that chat's prompt and opens in its panel), a project (R4.8), or neither. The original is
/// kept with it. A file the import does not read gives [`ImportOutcome::Refused`].
pub(in crate::chat) fn import(
    readers: &Readers,
    config_dir: &Path,
    name: &str,
    bytes: Vec<u8>,
    owner: crate::chat::canvas::Owner<'_>,
) -> Result<ImportOutcome, ChatError> {
    let (format, converted) = match convert(readers, name, &bytes) {
        Ok(c) => c,
        Err(reason) => return Ok(ImportOutcome::Refused { reason }),
    };
    let file_name = name.rsplit(['/', '\\']).next().unwrap_or(name).to_string();
    let title = converted.title.unwrap_or_else(|| stem(name));
    let canvas = crate::chat::canvas::create_by_person(
        config_dir,
        owner,
        format.kind(),
        &title,
        &converted.content,
        Some(crate::chat::artifacts::Original {
            name: file_name,
            bytes,
        }),
    )?;
    Ok(ImportOutcome::Imported(ImportedFile {
        id: canvas.id,
        title: canvas.title,
        kind: canvas.kind,
        left: converted.left.list(),
    }))
}

#[cfg(test)]
mod tests;
