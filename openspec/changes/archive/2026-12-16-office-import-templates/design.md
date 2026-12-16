# Design: office-import-templates

## Context

See proposal.md for why. What exists, `master` at `28873b5e`:

- The artifact store (`cortex-store::artifacts`, re-exported as `chat::artifacts`): `create`,
  `save`, `delete`, blobs at `blobs/sha256/<2>/<64>` sealed by default. `delete` removes every
  blob of the artifact's versions that no other artifact's versions use.
- Canvases (`toolkit/canvas.rs`, `canvas/stored.rs`): a document is `source/document.md`, a
  presentation `source/slides.md` (Marp), a sheet `source/sheet.csv` whose content may hold
  several sheets as `## Sheet: Name` blocks (`toolkit/sheets.rs::split_sheets`, the grid in
  `webview/pages/app/canvas/sheet.ts`). Before this change `write` refused a canvas without a chat
  (no `origin.chatId`) to everyone; this change lets the person save one (`write` with an empty
  conversation id, as the gallery's panel calls it) while still refusing every chat's model.
- The envelope's `provenance.sources[]` (`SourceRef { kind: file|web|connection|library, ref,
  hash?, retrievedAt?, sourceId? }`), whose `hash` is documented as "the copy kept in the blob
  store"; nothing writes it yet.
- Reading Office files for the model: `grounding/libraries/reading.rs::office_text` (text only,
  hand-rolled tag stripping) and `toolkit/sheets.rs::read_workbook` (calamine, values as CSV).
  The composer (`chat/composer/attachments.ts::addFiles`) attaches `.docx`/`.pptx` through
  `chat_read_document` and workbooks through `chat_read_spreadsheet`.
- Exporting (R2.15): `document_export` writes Word with `docx-rs` from Markdown parsed by
  `pulldown-cmark`; the tests use that writer to produce real DOCX files.
- The gallery's "Create something new" row (gallery-previews; `canvas/gallery.ts`, `gallery-model.ts::createTypes`) opens a new
  chat with a starter sentence.

## Goals / Non-Goals

**Goals:** the structure of an ordinary Word document, PowerPoint deck or Excel workbook
becomes an editable Cortex artifact on Linux, macOS and Windows alike (pure Rust, no external
program, no network), with the original kept and a plain report of what was left out; a hostile
file cannot exhaust memory, fetch anything or run code. Four built-in templates.

**Non-Goals:** see the proposal's "Out of scope".

## Decisions

### D1. Modules and layers

| Module | Layer | Holds |
|---|---|---|
| `chat/toolkit/office_import.rs` | 1 (`toolkit/`) | `OfficeFormat`, `LeftOut`, `ImportedFile` (IPC), `import(config_dir, name, bytes, chat)`: detect, convert, create the artifact |
| `chat/toolkit/office_import/package.rs` | 1 | the ZIP package under limits (D3): entries, parts as bytes or text, relationships |
| `chat/toolkit/office_import/xml.rs` | 1 | a small element tree over `quick-xml`, refusing a DOCTYPE, with depth and size limits |
| `chat/toolkit/office_import/markdown.rs` | 1 | runs of text with their marks → Markdown (escaping, merged marks, tables) |
| `chat/toolkit/office_import/docx.rs`, `pptx.rs`, `xlsx.rs` | 1 | one converter per format (D4–D6) |
| `chat/toolkit/canvas/versions.rs`: `create_by_person`, `create_from_template` | 1 | create a document/slides/sheet artifact by the person, of a chat or of none, with an optional kept original; a template's document or deck |
| `cortex-store::artifacts`: `ArtifactStore::create_with_original`, `Original`, `original` | core crate | the original as a blob named in `provenance.sources`; `delete` sweeps it (D2) |
| `commands/canvases_commands.rs`: `chat_import_office`, `chat_create_from_template` | 3 | thin: decode base64, call the layer below in a blocking task |
| `webview/pages/app/canvas/office-import.ts` | window | pick or receive a file, call the import, open the artifact, show the report |
| `webview/pages/app/canvas/templates.ts` (+ `.test.ts`) | window | the four templates, written from translated strings |
| `canvas/gallery.ts`, `gallery-model.ts`, `chat/composer/attachments.ts` | window | the From a template and Import a file tiles, the "Imported from" line, the drop choice, a delete question that names no chat for an artifact of none |

`toolkit/` already holds canvases, sheets and exports and uses `chat::artifacts` (layer 0), so
no layer rule changes. The converters are pure (`&[u8]` → Markdown/CSV + report) and tested
without a window. No new process-wide static. Two new commands (the measure "public functions
in chat" stays under 400).

### D2. The original is a blob named in provenance

The original file is not a file of any version: a canvas save rewrites the version's files
from the canvas text, and every reader of a canvas takes its first file as the content. So it
is kept beside the versions, where the envelope already has a place for it:

- `ArtifactStore::create_with_original(create, Original { name, bytes })` writes the original
  with `blobs::put` (sealed, compressed, named by its SHA-256, written once) under the same
  blob lock as the version, and records `provenance.sources = [{ kind: "file", ref:
  "upload:<name>", hash, retrievedAt: now }]` before the manifest is written.
- `ArtifactStore::original(&envelope)` reads it back through `blobs::read` (hash checked).
- `delete` treats the hashes in the deleted artifact's `provenance.sources` as its blobs, and
  the other artifacts' source hashes as in use, so a shared original stays and an orphan goes.
- A save keeps `provenance` as it is, so the original stays named through every edit.
- The manifest is sealed; the blob's name is a hash: the file name appears in no path.

### D3. Limits on untrusted files

Every import goes through `package::Package::open(bytes, &Limits)`, which reads the whole ZIP
once before any converter runs and keeps every part it needs in memory:

| Limit | Value | Why |
|---|---|---|
| file size | 50 MiB | larger than nearly any document; the window sends the file over IPC as base64 |
| entries | 5 000 | a deck with hundreds of images has a few thousand at most |
| one part, uncompressed | 64 MiB | the largest XML part a big document has, with room |
| all parts, uncompressed | 256 MiB | bounds memory for the whole import |
| compression ratio of a part over 1 MiB | 200 : 1 | ordinary XML compresses 5–30 : 1; zip bombs 1 000 : 1 and more |

Sizes are **counted while decompressing** (each entry is read through `Read::take(limit + 1)`),
so a header that lies about its size gains nothing. Encrypted entries, duplicate names and
names that are absolute or climb with `..` are refused. A file that starts with the OLE
compound-file signature (`D0 CF 11 E0`) is a password-protected Office file or an old binary
`.doc`/`.ppt`/`.xls` and is refused with that message. For XLSX the same pass runs first, then
calamine reads the already-checked bytes.

XML (`xml.rs`) is parsed with `quick-xml`, which never resolves entities beyond the five
predefined ones and numeric references: a `<!DOCTYPE` anywhere refuses the part, so no entity
can be declared, expanded or fetched (no XXE, no "billion laughs"). The tree is bounded too:
depth 256 and 1 000 000 elements per part. Relationships with `TargetMode="External"` are read
as text only: a hyperlink keeps its address as a Markdown link; a linked image is never fetched
and is reported. Targets inside the package are resolved against the part's folder and must
stay inside it. Nothing in the package is executed: `vbaProject.bin` and ActiveX parts are only
noticed, to say that macros were not imported. Macro-enabled extensions are not accepted.

Images are embedded in the Markdown as `data:` URLs (the editor, the panel, Marp and the Word
and PDF exports already read them): PNG, JPEG, GIF and WebP, recognised by their bytes, at most
5 MiB each and 20 MiB per file; others (EMF, WMF, TIFF, SVG) and larger ones are reported. In
the system prompt a `data:` URL is shortened to `data:…` so an image does not fill the canvas's
12 000-character window.

### D4. DOCX → Markdown

`word/document.xml` is walked in order; `word/styles.xml` maps style ids to names (style ids are
localised, "Título1"); `word/numbering.xml` maps `numId` + `ilvl` to bullet or number.

- Heading: a paragraph whose style (or its `basedOn` chain) is "heading N"/"Title", or whose
  `w:outlineLvl` is N−1 → `#`×N (Title → `#`, Heading 1 → `#`… capped at 6).
- List item: `w:numPr` (or a style that has one) → `- ` or `1. `, indented two (bullet) or three
  (number) spaces per level; a numbered list's first item keeps its start.
- Runs: `w:b`, `w:i`, `w:strike`/`w:dstrike` (with `w:val="0"/"false"` meaning off) → `**`,
  `*`, `~~`; adjacent runs with the same marks are merged before writing, and spaces are moved
  outside the marks, so the Markdown is what a person would type. Text is escaped where
  Markdown would read it as syntax. `w:tab` → a space, `w:br` → a line break.
- `w:hyperlink r:id` → `[text](address)` for `http(s):`/`mailto:` addresses; others stay text.
- Tables → a GitHub table whose first row is the header; a cell's paragraphs are joined with
  `<br>` and pipes escaped; merged cells repeat nothing (empty cells). Nested tables flatten to
  their text.
- `w:ins` text is kept, `w:del` text dropped (accepted view), counted for the report.
- Images: `a:blip r:embed` → the media part, embedded (D3) with `wp:docPr/@descr` as alt text.
- Counted, not imported: comments (`word/comments.xml`), footnotes and endnotes (beyond the
  separators), headers and footers (any `word/header*.xml`/`footer*.xml` with text), charts and
  embedded objects (`c:chart`, `w:object`), macros.
- Title: `docProps/core.xml` `dc:title`, else the file name without its extension.

The DOCX writer of R2.15 gives the round-trip test: Markdown → Word (`docx-rs`) → import → the
same headings, lists, table, links and marks.

### D5. PPTX → Marp

- Slide order from `ppt/presentation.xml` `p:sldIdLst` through `presentation.xml.rels`.
- Each slide: the title placeholder (`p:ph type="title"|"ctrTitle"`) → `# ` on a title slide
  (`ctrTitle`), `## ` otherwise; a subtitle → a paragraph; other text shapes, in document order
  → paragraphs, with `a:pPr lvl` and bullets (`a:buChar`/`a:buAutoNum`, or a body placeholder,
  which is bulleted by default unless `a:buNone`) as `- `/`1. ` nested by level; runs with
  `b="1"`, `i="1"`, `strike` → marks; `a:hlinkClick` → links. Group shapes are walked.
- Tables (`a:tbl` in a graphic frame) → GitHub tables; pictures (`p:pic`) → embedded images.
- Speaker notes (`notesSlide` through the slide's relationships, body placeholder) → an HTML
  comment after the slide's content, which Marp reads as notes and the panel does not show.
- The deck starts with front matter `marp: true`; slides are joined by `---`. A text line that
  would read as a slide break is escaped.
- Charts, video and audio (`p:graphicFrame` with a chart, `a:videoFile`, `a:audioFile`) are
  counted; slides past 500 are left out and reported.
- Title: `dc:title`, else the first slide's title, else the file name.

### D6. XLSX → sheet

The existing `sheet` artifact type is used (no new type): its content is CSV, and several
worksheets are `## Sheet: Name` blocks, which the grid already shows as tabs and the XLSX
export already writes back. calamine (already a dependency) reads values; a number is written
as calamine shows it (integers without `.0`), dates as calamine's ISO text, errors as their
text (`#DIV/0!`). Formulas are not evaluated: their last saved values are imported and the
number of formulas reported (calamine's `worksheet_formula`). Limits: 50 sheets, 5 000 rows and
200 columns per sheet (the grid's comfort); anything past them is reported. Charts
(`xl/charts/`), pivot tables, external links and macros are noticed and reported. Empty sheets
are skipped. Title: `dc:title`, else the file name.

### D7. Templates are written in the window

Templates live in `webview/pages/app/canvas/templates.ts`: each is an id, a type (`document` or
`slides`), its name, an icon and a function that writes its Markdown from short English strings
passed through `translate()`, so a Portuguese interface gets a Portuguese report ("Resumo",
"Próximos passos"). The strings are in the catalog like any other interface text, and the four
languages besides English are translated with the change. The Portuguese catalog's "Report" was
"Reportar" (a verb) although its one use, a step in a transcript, is a noun; it becomes
"Relatório", which fits both. `chat_create_from_template` receives
the type, title and Markdown and creates the artifact through `create_from_template` (author the
local user, `aiGenerated: none`, no chat, no original). The window opens it in the gallery's
panel; a document opens in edit mode. Sheets, apps and diagrams have no templates yet.

The set:

| Id | Type | Content |
|---|---|---|
| `report` | document | title; Summary; Background; Findings (a two-column table); Recommendations (a list); Next steps (a numbered list) |
| `letter` | document | sender, date, recipient, subject, greeting, body paragraphs, closing, name |
| `meeting` | document | date, participants, agenda (numbered), notes, decisions, action items (a table: action, owner, due) |
| `deck` | slides | a title slide, an agenda, two content slides with bullets, a closing slide |

### D8. Where imports start, and the report

- Gallery: the "Create something new" row of `gallery-previews` (which replaced the Create
  button) gets two tiles of its own after the types and before "+": **From a template**, whose
  click opens a small menu of the four templates (two clicks to a new artifact), and **Import a
  file**, whose click opens the system file picker at once (an `<input type=file
  accept=".docx,.pptx,.xlsx">`). *Why tiles and not entries behind "+"*: "+" opens a chat at
  once and is the row's "anything else"; putting a menu behind it would add a click to that
  path and hide the two ways to make something without a chat. The import reads the file and
  calls `chat_import_office` with no chat; the new artifact opens in the gallery's panel, the
  list reloads, and its card gets a miniature like any other (the import's and the template's
  sources are ordinary Markdown or CSV heads, which `preview_sources` reads).
- Chat: when a `.docx`, `.pptx` or `.xlsx` is dropped on or attached to the message box, a small
  dialog asks "Import as an artifact?" with **Attach as text** (today's behaviour) and
  **Import**. Import calls `chat_import_office` with the open chat's id (no chat on the home
  page), so the artifact belongs to the chat, rides in its system prompt like any canvas and
  opens in the side panel. Each file is asked about once.
- After an import, a toast says `Imported “{0}”.`; when something was left out, a dialog lists
  one whole sentence per `LeftOut` (counts through `plural()`), then "The original file is kept
  with the artifact."

`LeftOut` is `{ what: LeftKind, count }`, with `LeftKind` a closed enum on both sides of IPC:
`comments`, `footnotes`, `headersFooters`, `trackedChanges`, `linkedImages`, `images`,
`objects` (charts, media, embedded objects), `macros`, `formulas`, `truncated`.

### D9. Approval and sandboxing

Nothing here runs commands, lets a model act, or reads files on its own: the person picks or
drops the file, the window passes its bytes, and the parser runs in-process under the limits of
D3 with no network and no file system access besides the store. No new permission prompt is
needed.

### D10. Crates and licences

No crate is added to the build. `quick-xml` 0.42 (MIT), already compiled as a dependency of
calamine, becomes a direct dependency of the app crate (default features off). `zip` 9.9
(MIT), `calamine` 0.40 (MIT), `base64` (MIT or Apache-2.0) and, in tests, `docx-rs` (MIT) and
`rust_xlsxwriter` (MIT or Apache-2.0) are already direct dependencies. All are compatible with
GPL-3.0.

### D11. Platforms

Everything is Rust and TypeScript with no platform code; the file picker is the webview's own
`<input type=file>`, and dropping files on the composer already works on the three systems.

## Risks / Trade-offs

- Conversion loses layout by design (report 09 §12); the kept original and the report make the
  loss visible and recoverable.
- Embedded images make the Markdown large; capped at 20 MiB per import and hidden from the
  prompt (D3).
- calamine parses XLSX itself; our pass bounds the sizes it sees but not its internal choices.
  It is MIT, widely used and already the app's workbook reader.
- Very large legitimate files (over 50 MiB or with highly compressed parts) are refused; the
  person can still attach them as text or analyse them with code.
