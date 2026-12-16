# Design: presentation-artifact

## Context

See proposal.md for why. What exists, `master` at `c58bcbe`:

- Canvases are artifacts (`toolkit/canvas.rs`, `canvas/stored.rs`): a kind maps to an envelope
  type and to its files (`document` → `source/document.md`, `diagram` → `source/diagram.mmd`,
  …). `canvas::edit` applies targeted text edits to any one-file text kind; the system prompt
  lists each canvas with its kind and text.
- The envelope type `slides` exists (`ArtifactType::Slides`) but no canvas uses it.
- Marp is bundled (`vendor/marp.js`, global `cortexMarp`) and loaded by the sandboxed diagram
  frame served at `cortexapp://localhost/_diagram` with `DIAGRAM_CSP` (scripts from the app only,
  `connect-src 'none'`). A Markdown document with `marp: true` front matter is drawn there as all
  its slides, one under the other.
- The panel (`artifact-panel.ts`, `artifact-model.ts`) draws a header per type from a list of
  kinds, labels, views and Export entries; `addExport(kind, entry)` adds an entry.
- R2.15 (`toolkit/document_export`): Markdown → blocks (`blocks.rs`, pulldown-cmark) → PDF
  (`pdf.rs`, lopdf, standard fonts, its own layout on A4) and `ArtifactStore::record_export`.

## Goals / Non-Goals

**Goals:** a presentation the model writes and edits like a document, that a person reads slide
by slide, shows full screen and takes away as PDF or Markdown; the same on Linux, macOS and
Windows; no network; exports recorded against their version.

**Non-Goals:** see the proposal's "Out of scope".

## Decisions

### D1. Modules and layers

| Module | Layer | Holds |
|---|---|---|
| `chat/toolkit/presentation.rs` | 1 (`toolkit/`) | `split` (slides of a deck), `Look` (deck directives), `PresentationFormat`, `PresentationExport`, `title`, `export_to` |
| `chat/toolkit/presentation/frame.rs` | 1 | the slide frame's page (`_slides`), served with the other frame pages (`canvas/frames.rs`) under the diagram frame's policy |
| `chat/toolkit/document_export/pdf.rs`, `pdf/sheet.rs`, `pdf/slides.rs` | 1 | the page geometry becomes a value (`Sheet`, its own file) instead of A4 constants; `render_slides` (its own file, so `pdf.rs` stays under 800 lines) |
| `chat/toolkit/document_export.rs` | 1 | `slides_pdf`: the entry `presentation` calls (blocks and pdf stay private to the module) |
| `chat/toolkit/canvas/stored.rs`, `canvas/frames.rs` | 1 | kind `slides` ↔ type `slides`, `source/slides.md`; `_slides` routed |
| `chat/turn/builtins/schemas.rs` | 2 | `kind: slides` in the `canvas` tool |
| `commands/exports_commands.rs`: `chat_export_presentation`; `app_commands.rs`: `chat_set_fullscreen` | 3 | thin: save dialog and call; window full screen |
| `webview/pages/app/canvas/presentation.ts` (+ `presentation-model.ts`, `presentation.css`) | window | slide view, presentation mode, Export entries |

The layer rules do not change: `toolkit/` uses `chat::artifacts` (layer 0) as R2.15 does. No new
process-wide static.

### D2. The kind is `slides`, shown as "Presentation"

The canvas kind takes the envelope type's name (`slides`), as `diagram` and `code` do; the window
labels it "Presentation" (pt "Apresentação", the canonical term). The file is
`source/slides.md`, format `marp`, media type `text/markdown`. Content is stored as the model or
person wrote it; the window draws it with Marp whether or not the front matter says
`marp: true`, since the kind already says it is a deck. Targeted edits need nothing new: the
Markdown is one text file, so `canvas_edits::apply_text` applies, with the same exactly-once
anchors and one version per call. The `canvas` tool's description tells the model to use
`kind: slides` for a presentation and how a deck is written (front matter, `---` between
slides, notes in HTML comments).

### D3. Slides are split the way Marp splits them

`presentation::split(markdown) -> Vec<Slide { markdown, look }>`:

- A front matter block (`---` on the first line, up to the next `---` line) is read for its
  directives and removed.
- The rest is read with pulldown-cmark (offset iterator); every **top-level** thematic break
  (`---`, `***`, `___`) ends a slide, as Marpit splits on `hr` tokens at level 0. A `---` right
  under a line of text is a setext heading in both parsers, not a split; a `---` inside a fenced
  code block or a list is not a split either.
- HTML comments are removed from each slide (Marp reads them as directives or speaker notes,
  never as slide text). The directives the PDF keeps (`backgroundColor`, `color`, `class`,
  `paginate`) follow Marp's rule for local directives: from the front matter they hold for every
  slide, from a slide's comment they hold from that slide on, and with a `_` prefix for that
  slide only.
- An empty deck is one empty slide, as Marp draws it.

The window counts slides from what Marp draws, so the slide counter and the PDF page count agree
whenever Marp's split and this one agree (the cases above). `headingDivider` is not read (out of
scope) and is the known case where they differ.

### D4. PDF: the R2.15 writer, one page per slide

Options considered:

1. **Rasterise each Marp slide in the webview and assemble the images with lopdf.** Marp draws
   every slide as an `<svg>` holding a `<foreignObject>` with HTML. Turning that into pixels means
   drawing the SVG on a `<canvas>`, and WebKit (the webview on Linux and macOS) marks a canvas
   that drew an SVG image containing `<foreignObject>` as tainted, so `toDataURL`/`toBlob` throw.
   It would work on Windows only, and the text would be pictures (not searchable, large files).
   Rejected.
2. **The webview's print path** ("save as PDF" in the system dialog). The app never sees the
   bytes or the path, so it cannot record the export or keep its copy, and the dialog differs on
   each system (R2.15 D4 rejected it for the same reason). Rejected.
3. **The R2.15 PDF writer**, given a slide page. **Chosen.** Pure Rust, the same on the three
   systems, testable without a window, selectable text, small files, recorded like the document
   export. The cost: the PDF is the deck's content laid out by Cortex, not a picture of Marp's
   rendering, and it shares R2.15's character set (WinAnsi; others become `?`, counted, and the
   window says so).

`pdf.rs` change: the A4 constants become a `Sheet` value (page width and height, margins, a
scale for every size, paper and ink colours, whether content may flow onto another page). The
document export passes A4 at scale 1, so its output does not change (its tests stay as they are).

`render_slides(title, slides, look)`:

- Page 960 × 540 pt (Marp's 1280 × 720 px at 0.75 pt/px), 16:9, margins 54 pt × 64 pt.
- Each slide's Markdown is parsed into blocks and laid out at scale 2 (body 22 pt, title 40 pt,
  close to Marp's default theme). If it does not fit one page, it is laid out again at smaller
  scales (1.7, 1.45, 1.25, 1.05, 0.9: down to under half); if it still does not fit, the smallest scale is used and
  what passes the bottom is cut. A slide never spills onto a second page, so N slides give N
  pages.
- The content is centred vertically, as Marp's default theme does.
- Look (per slide, D3): `backgroundColor` and `color` (hex `#rgb` or `#rrggbb`, `white`, `black`) paint the
  page and the text; `class: invert` gives a dark slide (Marp's invert colours); `paginate: true`
  writes the slide number at the bottom right. Shaded bands (code, table headers) are mixed from
  paper and ink so they read on dark slides too.
- Images: as R2.15 (a `data:` PNG/JPEG drawn, anything else its description, nothing fetched).

### D5. Exports and their records

`presentation::export_to(config_dir, id, format, target)` reads the head's `source/slides.md`,
renders, writes to `target` and calls `ArtifactStore::record_export` (R2.15 D5):

| Format | Path | Media type | Tool |
|---|---|---|---|
| `pdf` | `exports/slides.pdf` | `application/pdf` | `cortex lopdf` |
| `markdown` | `exports/slides.md` | `text/markdown` | `cortex` |

The Markdown export is the source with `marp: true` added to the front matter when it is missing
(a front matter is added when there is none), so Marp's own tools open it as a deck. Re-exporting
replaces the entry; a later edit makes it out of date. `chat_export_presentation(id, format)`
is thin: refuse anything but `slides`, show the save dialog with `<title>.pdf` or `<title>.md`,
run `export_to` on a blocking thread, return `PresentationExport { replaced }` or `None` when
cancelled. `PresentationFormat` and `PresentationExport` are exported to TypeScript.

### D6. The window

- **The slide frame.** `cortexapp://localhost/_slides#code=…&key=…&bg=…` draws the deck with the
  bundled Marp (same loader as the diagram frame, same CSP: no network, scripts from the app
  only, `html: false`) and shows one slide, scaled to fit the frame and centred. Marp's inline
  SVG is off there (`inlineSVG: false`) and the frame scales the slide's `<section>` itself:
  WebKit does not scale an SVG's `<foreignObject>` with the SVG, so on Linux and macOS a slide
  drawn as SVG shows at full size, cut. For the same reason the existing diagram frame, which
  draws a deck in a chat card as SVGs, now runs Marp's own browser polyfill (`browser` from
  `@marp-team/marp-core/browser`, added to the bundled `marp.js`). The page tells
  the parent the slide count; the parent tells the frame which slide to show (`postMessage` with
  the frame's key, as the diagram frame does). The frame has `pointer-events: none`, so clicks and
  keys stay with the page.
- **Panel, View** (`presentation.ts`): a 16:9 stage with the frame, and a bar: previous, "Slide N
  of M", next, and "Present". Left/right arrows move when the panel has focus. **Source** is the
  Markdown, as for documents.
- **Present**: an overlay covering the window (black stage, the slide as large as fits, a counter
  "N / M" at the bottom right that fades while idle), and the window made full screen with
  `chat_set_fullscreen(true)` (Tauri's `WebviewWindow::set_fullscreen`; the in-page Fullscreen API
  is not enabled in WKWebView on macOS). Keys: → ↓ Page Down space Enter next; ← ↑ Page Up
  Backspace previous; Home first; End last; Escape leaves and restores the window. A click
  moves on. It starts on the slide shown in the panel and leaves the panel on the slide it
  ended on.
- **Chat card and Outputs**: `textView('slides', …)` draws all slides with the existing Marp
  frame; the card's buttons open the panel.
- **Theme**: the stage, bar and buttons use the app's tokens (light and dark), and the frame is
  repainted when the theme changes while the deck is open; the slides keep
  the deck's own colours (Marp's default is a white slide), so the panel, the full screen and the
  PDF show the same slide. Present mode is black in both themes, as a projector stage.
- **Export entries** (`addExport('slides', …)` from `presentation.ts`; the model's own list for
  the type starts empty): "PDF", "Markdown (.md)" and "Copy text". Toasts: "Saved as PDF.", "Saved as Markdown." and,
  for replaced characters, R2.15's message adapted ("Some characters could not be written in the
  PDF.").

### D7. Safety and approval

No new capability for the model: it writes a presentation with the `canvas` tool, which already
saves versions the person can review, accept or undo (R2.13). The deck is drawn in the sandboxed
frame with no network and Marp's HTML off, so a model-written deck cannot run script or reach an
address. Exports are the person's action, to a place they pick; the renderer reads only the
deck's own text (no file outside the store, nothing fetched). Full screen is a window state the
person enters and leaves; Escape always leaves.

### D8. Platforms

Rust and the bundled Marp: identical on Linux, macOS and Windows. Full screen uses Tauri's window
API, which all three support. The PDF uses the standard fonts every reader has.

## Risks / Trade-offs

- [The PDF does not look exactly like the Marp rendering] → D4: it is the same content, laid out
  plainly with the deck's colours; a picture-perfect PDF needs a rasteriser WebKit does not
  allow here. Follow-up: a print path once Tauri can capture a webview's PDF.
- [Slides too full for one page are cut in the PDF] → shrink first (to under half size); the slide is
  equally overfull in Marp, where it is also cut.
- [Split mismatch with `headingDivider`] → stated; rare in model output.
- [R2.14 changes `canvas/` in parallel] → the presentation lives in its own files; the shared
  panel files gain a few lines only.

## Open Questions

(none)
