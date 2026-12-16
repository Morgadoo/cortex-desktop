# Proposal

## Why

People arrive with work already in Office files: a report in Word, a deck in PowerPoint, a
budget in Excel. Today Cortex reads them only as text attached to a message: the structure is
lost, nothing can be edited beside the chat, and the file is gone after the turn. Report 09 §12
fixes the strategy: open formats are the truth inside Cortex (Markdown for documents, Marp
Markdown for presentations, CSV for sheets) and DOCX, PPTX and XLSX come **in** as new
artifacts that keep the original file, with the app saying what it did not bring. R2 made the
artifacts (store, gallery, panel, editor, exports, presentations); this change lets Office
files become them.

People also start from a blank page every time. Report 09 §6.6 plans templates per type
("Novo documento" offers templates); a small built-in set (a report, a letter, meeting notes, a
simple deck) is the first step and needs no organisation package.

Roadmap phase: **R4 Projetos**, package R4.7 `office-import-templates` of
`docs/plano-de-implementacao.md` ("Importar DOCX, PPTX e XLSX como artefactos; modelos de
documento e de apresentação"). Source: report 09 §14 (row R4), §12 (Office compatibility: what
comes in, rules 1 and 2 of the round trip), §6.6 (templates); the merged specs
`artifacts/store` (R2.11), `artifacts/gallery` (R2.12), `artifacts/panel` (R2.13),
`artifacts/document-editor` (R2.14), `artifacts/document-export` (R2.15) and
`artifacts/presentation` (R2.16).

## What Changes

- **Import.** A `.docx` becomes a Documento (Markdown: headings, paragraphs, bold, italic,
  strikethrough, links, bullet and numbered lists with nesting, tables, and images embedded in
  the file); a `.pptx` becomes an Apresentação in the R2.16 format (Marp Markdown, one slide per
  slide, titles, text and bullets, tables, images and speaker notes); a `.xlsx` becomes a Folha
  (the existing `sheet` artifact: CSV, one `## Sheet:` block per worksheet, values as shown,
  formulas as their last values).
- **The original is kept.** The imported file is stored once in the artifact store's blobs,
  sealed like the rest, and named in the envelope's `provenance.sources` (`kind: file`,
  `ref: upload:<file name>`, its hash), so nothing is lost even when the conversion loses
  something. Deleting the artifact removes it, unless another artifact uses the same file.
- **The app says what it did not bring** (report 09 §12, rule 2): comments, headers and
  footers, footnotes, tracked changes (taken as accepted), images that link to the internet,
  images too large or in formats the window cannot show, charts and embedded media, macros,
  formulas (kept as values), and parts past the size limits.
- **Untrusted files are parsed defensively**: a size limit on the file, limits on the ZIP
  package (entries, each part's size, the total size, the compression ratio, measured while
  reading, not trusted from headers), XML without any document type declaration (so no entity
  can be defined or fetched), relationships that point outside the package are never followed,
  macros are never run, password-protected and old binary files are refused with a clear
  message.
- **Where imports start**: the gallery's "Create something new" row (from gallery-previews) gains an "Import a file" tile; a `.docx`, `.pptx`
  or `.xlsx` dropped on (or attached to) the chat's message box asks whether to attach it as
  text, as today, or import it as an artifact of that chat.
- **Templates**: a "From a template" tile in the same row opens a menu with Report, Letter, Meeting
  notes (documents) and Simple presentation (a five-slide deck). Choosing one creates the artifact, written
  in the interface language, and opens it in the panel ready to edit; no chat and no model are
  involved.
- A gallery card of an imported artifact says "Imported from report.docx".
- New strings in the five interface languages.

## Capabilities

### New Capabilities

- `artifacts/office-import`: importing DOCX, PPTX and XLSX files as artifacts, keeping the
  original, the import report, and the limits on untrusted files.
- `artifacts/templates`: the built-in document and presentation templates and how they create
  artifacts.

### Modified Capabilities

- `artifacts/gallery`: the Create something new row adds the From a template and Import a file tiles; a card says
  when its artifact was imported from a file.

## Out of scope

- ODT, ODP, ODS, legacy `.doc`/`.ppt`/`.xls`, PDF and HTML import (report 09 §12 lists them;
  later), macro-enabled files (`.docm`, `.pptm`, `.xlsm`): refused by extension.
- Footnotes, comments, headers and footers, text boxes' position, styles beyond headings, slide
  layouts, themes and animations, charts, SmartArt, pivot tables, conditional formatting,
  formula evaluation (decision 6 of report 09 §15: IronCalc later), the sheet's
  `datapackage.json`/`formulas.json` layout of report 09 §12.
- Re-importing an edited export and showing a diff against the version it came from (report 09
  §12, rule 3).
- A command or panel entry to download the kept original; it is kept and named in the envelope
  for that later step.
- Organisation templates, "My templates" and templates as `template` artifacts (report 09 §6.6);
  templates for sheets, apps or diagrams.
- A model tool that imports files: importing is the person's action.
- No data or settings migration (the app has no users yet).
