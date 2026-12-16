# Proposal

## Why

Cortex draws Marp decks that appear in answers, but a presentation is not something a person can
keep, change, show or hand over: the slides live in a message, are drawn one under the other,
and have no presentation mode and no export (report 09 §2.4 item 8: "Diapositivos sem
identidade, sem modo de apresentação e sem exportação — não serve para apresentar nem para
entregar"). The canonical vision lists the Apresentação among the essential types that enter
in R2 to R4, with Marp Markdown as its open source format (report 09 §5.3), and the envelope
already has the type `slides`. The store (R2.11), the common panel header with its per-type
Export list (R2.13), targeted edits (R1.5), the bundled Marp library (R1.7) and the PDF writer
of the document export (R2.15) are all in place; what is missing is the type itself.

Roadmap phase: **R2**, package R2.16 `presentation-artifact` of `docs/plano-de-implementacao.md`.
Source: report 09 §14 (R2: "Apresentação como tipo, com modo de apresentar e PDF"), §2.4 item 8,
§5.3 (Apresentação: Markdown Marp, one slide per `---`, presentation mode in full screen, PDF);
specs `artifacts/envelope`, `artifacts/store`, `artifacts/panel`, `artifacts/canvas-edits`,
`artifacts/app-sandbox`.

## What Changes

- **A new canvas kind `slides`** (envelope type `slides`, shown as "Presentation"): the `canvas`
  tool creates one from Marp Markdown and changes it with the same targeted edits as a document.
  It is kept in the artifact store as `source/slides.md` with every version.
- **The panel** opens a presentation with the common header: View shows one slide at a time with
  previous/next buttons and "Slide N of M", Source shows the Markdown. A "Present" button shows
  the deck full screen: arrow keys, Page Up/Down, space, Home and End move between slides, a
  counter shows where the person is, and Escape leaves. In a chat the card draws the slides as
  before. Both app themes are covered: the stage follows the app's theme; the slides keep the
  deck's own colours, as they will in the PDF and on a projector.
- **Export** (the panel's Export menu for presentations): **PDF**, one page per slide, written by
  the app with the R2.15 PDF writer, and **Markdown (.md)**, the Marp source. Both are recorded
  in the envelope's `exports[]` with the version they came from, with a sealed copy under
  `exports/`. "Copy text" copies the Markdown.
- New strings in the five languages.

## Capabilities

### New Capabilities

- `artifacts/presentation`: the presentation type, its slides, the panel's slide view and
  presentation mode, and its exports.

### Modified Capabilities

(none: the panel, store, envelope and canvas-edit specs already describe what a presentation
reuses; the new capability states what is specific to it.)

## Out of scope

- PowerPoint (PPTX, editable or as images), ODP, HTML export, and importing PPTX (report 09 §12:
  R4 and later).
- Marp themes and per-slide directives in the PDF beyond the deck's background colour, text
  colour, the `invert` class and page numbers (`paginate`); custom theme CSS, background images
  (`![bg]`), `headingDivider`, maths and speaker-note pages. The PDF lays slides out as text
  with the standard PDF fonts (design D4), so it is not a picture of the Marp rendering.
- Speaker notes view, presenter timer, a second screen, transitions and animations.
- Editing slides as slides (reordering, a slide-by-slide editor): a person edits the Markdown.
- Organisation slide templates (report 09 §6.6, R4).
