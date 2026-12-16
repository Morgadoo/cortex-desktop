# Proposal

## Why

A Documento is kept as Markdown (report 09 §12: "formatos abertos como verdade"), but the
people it is written for (Ana's boss, a client, a teacher) open Word files and PDFs. Today the
document card offers only "Download as Markdown", so a person who wants to send a document
copies it into a word processor by hand and loses headings, lists and tables on the way. Report
09 §12 fixes DOCX and PDF as the formats a document leaves in ("Sai: DOCX, ODT, PDF, HTML,
EPUB"), and decision B10 (DECISOES, report 09 §15 item 10) chose `docx-rs`, with no external
dependency, for the simple case. The envelope already has a place for exports (`exports[]`,
with `fromVersion`, so an export made before a later edit shows as out of date), but nothing
writes it yet.

Roadmap phase: **R2**, package R2.15 `document-export` of `docs/plano-de-implementacao.md`.
Source: report 09 §12 (Office compatibility: DOCX and PDF out), §15 item 10 (decision B10:
`docx-rs` first, Pandoc later as an option); the envelope spec (`artifacts/envelope`,
"Exports record the version they came from") and the artifact store (R2.11).

## What Changes

- A document artifact (Markdown source) can be exported to **Word** (`.docx`, written with
  `docx-rs`) and to **PDF** (written in Rust with `lopdf`, which the app already builds for
  reading PDFs). Both keep headings, paragraphs, bold, italic, inline code, strikethrough,
  links, bullet and numbered lists (nested), tables, block quotes, code blocks and horizontal
  rules; images that are inside the document (a `data:` PNG or JPEG) are embedded, and images
  at an address are written as their description linked to the address (no download).
- The export is an explicit action: the person picks "Word" or "PDF" in the document card's
  export menu and chooses where to save the file. Nothing runs outside the app, nothing is
  downloaded, no program needs to be installed.
- Each export is recorded in the artifact's envelope (`exports[]`: format, `exports/` path,
  media type, the version it was made from, its hash, the tool, when), and a copy is kept,
  sealed like the rest of the store, in the artifact's `exports/` folder. A later edit makes
  the record out of date, as the envelope spec says. Exporting again in the same format
  replaces the record and the copy.
- The document card's "Download as Markdown" button becomes an export menu with three entries:
  Markdown (as today), Word and PDF. New strings in the five languages.

## Capabilities

### New Capabilities

- `artifacts/document-export`: exporting a Documento to Word and PDF, what each keeps, and how
  the export is recorded in the envelope.

### Modified Capabilities

(none: `artifacts/envelope` already requires exports to record their version; this change is
the first writer.)

## Out of scope

- ODT, HTML, EPUB and Pandoc as an option (B10: later); importing DOCX or PDF (report 09 §12,
  rules 1 to 3).
- Organisation templates (a reference DOCX or theme, report 09 §6.6): exports use one built-in
  look.
- Showing the export list and its "out of date" state in the panel: the common panel header
  (R2.13) owns the panel's Exportar menu and will read `exports[]`; this change adds only the
  entries to the existing document card.
- Non-Latin scripts in the PDF (Arabic, Greek, Cyrillic, CJK): the PDF uses the standard PDF
  fonts, which cover Western European languages; characters outside them are replaced and the
  person is told to use Word instead (design D4). The Word export has no such limit.
- Footnotes, maths and task-list checkboxes beyond their plain text; sheets, apps and
  presentations (R2.16 has its own PDF).
- A model tool that exports: exporting is a person's action.
