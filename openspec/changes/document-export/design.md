# Design: document-export

## Context

See proposal.md for why. What exists, `master` at `b727a99`:

- The artifact store (`cortex-store::artifacts`, re-exported as `chat::artifacts`): `create`,
  `save`, `load`, `list`, `tree`, `files`. A document canvas is an artifact of type
  `document` with one file, `source/document.md` (`markdown`, `text/markdown`). `save` keeps
  the envelope's other fields, `exports` included, so an export recorded before an edit stays
  and its `fromVersion` stops being the head (`Envelope::is_out_of_date`).
- The envelope type `Export { format, path: ExportPath ("exports/…"), media_type,
  from_version, content_hash?, tool?, created }`; validation checks that `fromVersion` names
  a version and that there are at most 1000 exports.
- `chat_export_canvas` (in `commands/exports_commands.rs`) writes a canvas as Markdown, HTML,
  ZIP or XLSX to a file the person picks with the system save dialog. The document card in
  `webview/pages/app/canvas/canvas.ts` calls it from a "Download as Markdown" icon button.
- No Markdown parser in Rust; `lopdf` 0.44 is already built (rig-core's `pdf` feature, for
  reading PDFs); `image` (PNG, JPEG) is a direct dependency.

## Goals / Non-Goals

**Goals:** a faithful Word file and a readable PDF from a document's Markdown, on Linux,
macOS and Windows alike, with no external program, no network and no system package; each
export recorded in the envelope against the version it came from.

**Non-Goals:** see the proposal's "Out of scope".

## Decisions

### D1. Modules and layers

| Module | Layer | Holds |
|---|---|---|
| `chat/toolkit/document_export.rs` | 1 (`toolkit/`) | `DocumentFormat`, `export(config_dir, id, format)`: read the head, render, record |
| `chat/toolkit/document_export/blocks.rs` | 1 | Markdown → a small block model (pulldown-cmark) shared by both writers |
| `chat/toolkit/document_export/docx.rs` | 1 | blocks → `.docx` (docx-rs) |
| `chat/toolkit/document_export/pdf.rs`, `pdf/metrics.rs` | 1 | blocks → PDF: layout, pages, `lopdf` objects; the standard fonts' widths |
| `cortex-store::artifacts::ArtifactStore::record_export` | core crate | writes the sealed copy under `exports/` and the `exports[]` entry |
| `commands/exports_commands.rs`: `chat_export_document` | 3 (`commands/`) | thin: save dialog, call `document_export`, write the file |

`toolkit/` already holds canvases, sheets (with their XLSX writer) and outputs, and uses
`chat::artifacts` from layer 0, so no layer rule changes. The renderers are pure functions
(`&str` → bytes) and are tested without a window. No new process-wide static.

The roadmap row names `toolkit/outputs.rs`; that file lists outputs and does not change: the
exporter is its own module beside it, since `outputs.rs` would otherwise pass 800 lines.

### D2. One block model, two writers

`blocks::parse(markdown) -> Vec<Block>` reads CommonMark with tables and strikethrough
(pulldown-cmark, `ENABLE_TABLES | ENABLE_STRIKETHROUGH | ENABLE_TASKLISTS`):

```rust
enum Block { Heading(u8, Vec<Inline>), Paragraph(Vec<Inline>), Quote(Vec<Block>),
             List { start: Option<u64>, items: Vec<Vec<Block>> }, Code(String),
             Table { head: Vec<Vec<Inline>>, rows: Vec<Vec<Vec<Inline>>> }, Rule,
             Image { alt: String, url: String } }
struct Inline { text: String, style: Style /* bold, italic, code, strike */, link: Option<String> }
// plus Inline breaks and inline images
```

Raw HTML is written as its text, never interpreted (model output). Both writers walk the same
blocks, so a structure supported by one is supported by the other, and the parser is tested
once.

### D3. Word: docx-rs (B10)

- Styles `Heading1`…`Heading6` (named "Heading 1"… so Word's navigation pane and table of
  contents find them), `Quote` (indented, italic), `Code` (Courier New, shaded); body text is
  Calibri 11 pt, A4.
- Lists use Word numbering: one abstract numbering for bullets and one for decimals, nine
  levels each; every list gets its own `w:num` (a numbered list restarts at its own `start`),
  and a nested list is the next `w:ilvl`.
- Tables: a bordered table, the header row bold and shaded, widths split evenly over the text
  width.
- Links are real hyperlinks (`w:hyperlink` with an external relationship), underlined in blue.
- Inline code is a Courier New run; a code block is one `Code` paragraph per line, so Word
  keeps its spacing.
- Images: a `data:image/png` or `data:image/jpeg` image is embedded (JPEG re-encoded as PNG,
  which docx-rs requires), scaled to the text width; any other image is its alt text linked
  to its address. Nothing is fetched.
- `docx-rs` (MIT) is added with default features off (its `image` feature would decode every
  picture twice; the app's own `image` reads the size). It brings `zip` 8 beside the app's
  `zip` 9 (both MIT) and `typed-path` (MIT or Apache-2.0); `quick-xml`, `base64`,
  `crc32fast`, `smallvec` and `thiserror` are already in the lock file. `pulldown-cmark`
  (MIT) is added with default features off. All are compatible with GPL-3.0.

### D4. PDF: lopdf and the standard fonts

Options considered:

1. **The webview's print path** (`window.print()`, as "Print or save as PDF" does for a
   conversation). Renders every script with the system's fonts, but the file is written by the
   system print dialog: the app never sees the bytes or the path, cannot record the export or
   keep a copy, and the dialog differs on each system (and is unreliable on WebKitGTK).
   Rejected.
2. **A PDF crate with embedded fonts** (`printpdf`, `krilla`, `typst`): full Unicode, but a
   large new dependency tree and a font of several hundred kilobytes in the app for each style.
   Rejected for now; it is the path if non-Latin PDFs are needed (follow-up below).
3. **`lopdf`, already built, with the PDF standard fonts** (Helvetica, Helvetica-Bold,
   -Oblique, -BoldOblique, Courier) in WinAnsi encoding. No font file is embedded: every PDF
   reader has these fonts. The app lays the text out itself: words are measured with the
   fonts' published widths (`pdf/metrics.rs`, the Helvetica metrics of the standard 14 fonts;
   Courier is 600/1000 for every glyph) and wrapped to the text width. **Chosen**: no new
   crate, small, the same on the three systems.

Layout: A4, 2 cm margins, body 11 pt with 1.4 line height; headings 20/16/13.5/12/11/11 pt
bold; lists indented 18 pt a level with "•" or "n."; quotes indented with a grey bar; code
blocks in Courier 9.5 pt on a light grey band, lines wrapped at the text width; tables with
even columns, wrapped cells, a bold shaded header, borders, a row never split across pages;
links blue with a URI annotation, so they are clickable; embedded images (D3's `data:` rule)
as image XObjects scaled to the width; page numbers at the foot. The document title is the
PDF's `/Title`, and `/Producer` is "Cortex".

WinAnsi covers the Western European languages the app is used in (Portuguese, Spanish,
French, German, English) and the usual typographic marks (– — ‘ ’ “ ” • … €). Any other
character is written as `?`; the export returns how many were replaced, and the window tells
the person ("Some characters could not be written in the PDF. Export to Word to keep them.").
Text runs right to left are not reordered. This is the stated limit of option 3.

### D5. Recording the export

`ArtifactStore::record_export(id, NewExport { format, file_name, media_type, bytes, tool,
from_version })`:

- under the manifest's `file_lock`, reads the envelope, writes the bytes to
  `<artifact>/exports/<file_name>` through the same sealed, atomic write as the `source/` view,
  and sets the `exports[]` entry for that path: `format` (`docx` or `pdf`), `path`
  (`exports/document.docx` or `exports/document.pdf`: fixed names, so the sealed store shows no
  title), `mediaType`, `fromVersion` = the version that was rendered, `contentHash` = SHA-256 of
  the bytes, `tool` (`cortex docx-rs` or `cortex lopdf`), `created` = now;
- an earlier entry for the same path is replaced, so re-exporting never grows the list;
- validates and writes the manifest. `fromVersion` is the version that was read, not the head at
  the time of writing, so a save that lands between the two leaves the record correctly out of
  date.

`save` already keeps `exports`, and `write_view` touches only `source/` and `assets/`, so an
edit leaves the copy and the record in place with an old `fromVersion`: out of date, as the
envelope spec requires. The copy is a cache of what was given to the person: it can be deleted
and made again (envelope schema), and it travels with sync like the rest of the folder.

### D6. The command and the window

`chat_export_document(id, format: DocumentFormat) -> Option<DocumentExport>`:

1. loads the envelope; refuses anything but a `document` (a sheet or app keeps
   `chat_export_canvas`);
2. opens the save dialog with `<title>.docx` or `<title>.pdf` (the title sanitised as for other
   exports) and the matching filter; cancelled → `None`;
3. on a blocking thread, `document_export::export(config_dir, id, format)` reads the head's
   `source/document.md`, renders, records (D5) and returns the bytes and the count of
   replaced characters; the command writes the bytes to the chosen path (plain: the person
   chose to take the file out of the store) and returns `DocumentExport { replaced }`.

`DocumentFormat` (`docx` | `pdf`) and `DocumentExport` are exported to TypeScript (ts-rs).

Window: a new `webview/pages/app/canvas/document-export.ts` holds the export entries as data
(`{ format, label, run }`: Markdown, Word, PDF) and a small menu button built from them with the
existing `popover`. `canvas.ts` changes in one place: the document card's download icon
becomes that button. The panel header (R2.13) can take the same entries into its data-driven
Exportar menu. Toasts: "Saved as Word.", "Saved as PDF." and the D4 warning.

### D7. Safety and approval

The person starts every export and picks the destination in the system dialog; the model has
no tool for it. The renderers read only the document's own text: no file outside the store is
read (an image path that is not a `data:` URL is never opened) and nothing is fetched, so a
model-written document cannot make an export read local files or call an address. Raw HTML in
the Markdown is text. The copy inside the store is sealed like every store file.

### D8. Platforms

Pure Rust, identical on Linux, macOS and Windows; the save dialog is the one every export uses.
The standard PDF fonts are built into every PDF reader (Acrobat, Preview, Edge, Firefox,
Evince). Word files follow ECMA-376 as written by docx-rs and open in Word, LibreOffice and
Pages.

## Risks / Trade-offs

- [PDFs cannot show Arabic, Greek, Cyrillic or CJK text] → D4: replaced with `?`, the person is
  told and pointed to Word. Follow-up: an embedded-font PDF writer when a user needs it.
- [Hand-made layout is plainer than a word processor's] → the PDF is for reading and sending;
  the Word file is for further editing.
- [Two `zip` versions in the build] → small, MIT; goes away when docx-rs moves to zip 9.
- [LibreOffice is not on the build machine to open the DOCX] → tests check the package
  structurally (zip parts, `document.xml`, `styles.xml`, `numbering.xml`); the file is opened
  in a word processor by hand when one is available.

## Open Questions

(none)
