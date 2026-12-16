# Design: document-editor

## Context

See proposal.md for why. What exists, `master` at `b470810`:

- Documents are artifacts in the store (R2.11) with Markdown as their only source file; the IPC
  shape is `Canvas { id, conversationId, title, kind, versions[{content, author, at}] }`.
  `chat_save_canvas(id, title, content)` saves one version authored by the user.
- R2.13's artifact panel (`canvas/artifact-panel.ts`) opens every artifact with one header
  (title, type, "Version N of M", View/Source, Export) and draws a document's View with
  `ui/markdown.ts` in the page itself; only Marp decks and Mermaid diagrams draw in a sandboxed
  frame (`canvas/diagrams.ts`, the `/_diagram` page in `toolkit/canvas.rs`), which loads Mermaid
  and Marp from `cortexapp:/_vendor/<name>` (built by `scripts/build-webview.mjs`, served by
  `canvas::serve_library`), with no network (R1.7).
- A document is edited from its card ("Edit") in a modal: a Markdown text area, the Markdown
  toolbar (`ui/mdformat.ts`), a live preview and "Improve writing".
- The model changes documents with whole rewrites or targeted edits (R1.5) on the Markdown; the
  current text rides in the system prompt.

## Goals / Non-Goals

**Goals:** a person who does not know Markdown formats a document (bold, headings, lists,
links, quotes, code, tables) from a toolbar or the usual shortcuts; the stored source stays
Markdown, so the store, export and the model's edits are untouched; the editor's third-party code
runs isolated and offline; saving makes exactly one version by the person.

**Non-Goals:** see the proposal's "Out of scope".

## Decisions

### D1. Tiptap 3 with the official Markdown extension, MIT packages only

`@tiptap/core`, `@tiptap/pm`, `@tiptap/starter-kit` (paragraphs, headings, bold, italic,
strike, code, code blocks, lists, quotes, links, horizontal rule, hard break, undo history,
list keymap), `@tiptap/extension-list` (check lists, through the starter kit's dependency),
`@tiptap/extension-table` (GFM tables) and `@tiptap/extension-image` (images already in a
document), and `@tiptap/markdown` (Markdown ⇄ Tiptap JSON through `marked`), all version 3.35.2,
pinned, MIT, with MIT dependencies (ProseMirror, `marked`, `linkifyjs`). No Tiptap Pro or
cloud package. `@tiptap/markdown` replaces the community `tiptap-markdown` (v2 only).

Alternatives: keep the text area with a toolbar (rejected by B9: whoever does not know Markdown
still sees it); Milkdown or a hand-written ProseMirror schema (more code to own for the same
result); `contenteditable` with `execCommand` (deprecated, no Markdown model).

### D2. The editor runs in a sandboxed frame, loaded on demand

New page `/_editor/` under the app protocol, served by `toolkit/canvas` like `/_diagram`, with
its own policy:

```
default-src 'none'; script-src cortexapp: http://cortexapp.localhost 'unsafe-inline';
style-src 'unsafe-inline'; img-src cortexapp: http://cortexapp.localhost data: blob:;
font-src data:; connect-src 'none'; form-action 'none'; base-uri 'none'; frame-src 'none'
```

The frame is `sandbox="allow-scripts"` (opaque origin, no IPC, no storage, no popups, no
top navigation). Its HTML loads the classic script `/_vendor/editor.js` (global
`cortexEditor`, the same pattern as Mermaid and Marp, for the same CORS reason) and calls
`cortexEditor.start()`. The bundle is written by `scripts/build-webview.mjs` from
`webview/pages/app/canvas/editor/frame.ts`, so it is only fetched when a document is edited;
the main window's bundle does not grow. `LIBRARIES` gains `editor.js`. Remote images in a
document are kept in the Markdown but not loaded in the editor (no network), so editing never
contacts a server the person did not choose.

Why a frame rather than Tiptap in the page: the document is model output; ProseMirror builds
DOM from it. In the frame, nothing it builds can reach the app's IPC, and the page keeps the
rule that model output reaches the page only through `ui/markdown.ts`. It also keeps Tiptap's
~500 KiB out of the main bundle (report 09 §9.4: renderers load on demand, inside the frame).

The frame and its policy move with the diagram frame into a new module
`toolkit/canvas/frames.rs` (layer 1, `toolkit`), because `canvas.rs` is at 760 of the 800 lines
the improvement plan allows; `canvas.rs` keeps re-exporting `LIB_PREFIX`, `serve_library` and the
page names, so `app.rs` does not change.

### D3. The toolbar lives in the page; the frame is only the editing surface

The toolbar, Save and Cancel are drawn by the page (`canvas/document-editor.ts`), so they are
translated by the page's translation layer like every other button and take the app's theme.
The frame posts and receives plain messages (`canvas/editor/protocol.ts`, types shared by both
sides):

| From | Message | Meaning |
|---|---|---|
| frame | `ready` | the script started; send the document |
| page | `load { markdown, theme, dir }` | the draft to edit, the colours (CSS variables of the app), the text direction |
| frame | `loaded { lossless }` | parsed; whether the round trip keeps the structure (D5) |
| page | `command { id, href? }` | run a toolbar command |
| frame | `state { active[], can[] }` | which commands are active and possible at the selection, for the toolbar |
| frame | `change { markdown }` | the document changed (debounced 150 ms), as Markdown |
| frame | `save`, `link` | Ctrl+S and Ctrl+K pressed inside the frame |

Every message carries the frame's key (from its URL fragment). The page accepts a message only
when `event.source` is that frame's window and the key matches; the frame accepts one only from
`parent`. No message carries code or HTML, only Markdown text, command ids, an `http(s)`/`mailto`
link and colours; the frame checks a link's scheme again before setting it (Tiptap's Link
`isAllowedUri`), and colours are taken only if they look like colours.

The commands (`canvas/editor/commands.ts`) are one table: id, label, icon/text, shortcut, the
Tiptap chain it runs, and how its active state is read. The toolbar draws from the table and the
frame runs from it, so the two cannot disagree; the table is unit-tested on a headless editor
(D7). Shortcuts are Tiptap's own (Ctrl/⌘+B, I, Shift+S for strike, E for code, Alt+1–3 for
headings, Shift+7/8/9 for lists, Shift+B for quote, Alt+C for code block, Z/Shift+Z) plus Ctrl+K
(link, asks the page for the address) and Ctrl+S (save).

Links: Ctrl+K or the link button opens a small popover in the page with an address field
(prefilled with the current link) and Remove; the page sends `command { id: 'link', href }`.
Links do not open on click inside the editor (`openOnClick: false`).

Tables: the table button inserts a 3×2 table with a header row; inside a table the toolbar shows
add row, add column, delete row, delete column and delete table. Cells hold text with marks only
(Markdown tables cannot hold blocks).

### D4. Edit mode in the artifact panel; one draft, two views

`openArtifact(id, { edit: true })` and an "Edit" button in the panel header (documents only,
current version, not in review) switch the panel to edit mode: the header keeps title, type and
version and shows View/Source, **Cancel** and **Save** instead of Export; the body is the
toolbar and the frame. View/Source in edit mode switches between the formatted editor and a
Markdown text area with the existing Markdown toolbar (`ui/mdformat.ts`) and "Improve writing";
both edit one draft held by the page (`DocumentDraft`, `canvas/editor/draft.ts`), so switching
keeps the edits. The card's
"Edit" opens the panel in edit mode; with no panel (no chat on screen) it falls back to the
existing Markdown modal.

The page keeps the latest Markdown it received, so when the side panel moves the frame (tabs,
split), which reloads it, the frame asks again (`ready`) and gets the draft, not the saved
version.

Saving: `Save` or Ctrl+S calls `chat_save_canvas(id, title, draft)` once, which stores one
version authored by the user, then leaves edit mode on the new version. If the draft equals the
version it started from, Save does nothing and closes edit mode, so opening and closing the
editor never makes a version or normalises the text. Cancel with changes asks to discard them.
If the model saved a newer version while the person was editing, Save still saves the person's
draft as the newest version and says so ("The assistant changed this document while you were
editing; its version is in the history"), so nothing is lost. A model change to a document
being edited with unsaved changes does not replace the editor with the review; a toast says the
assistant changed it.

### D5. Markdown round trip: what is kept, what is normalised, when to warn

`canvas/editor/markdown.ts` (no DOM, shared by the frame and the tests) holds the extension
list, `toMarkdown(fromMarkdown(md))`, and front-matter handling: a leading `---` block is cut
before parsing and put back unchanged on save (Marp decks keep their settings).

Kept as structure: headings 1–6, paragraphs, bold, italic, strikethrough, inline code, fenced
code blocks with their language (Mermaid blocks stay code), bulleted, numbered (start number
kept) and check lists with nesting, quotes, links with titles, images, horizontal rules, hard
breaks, GFM tables with alignment, inline `$math$` (as text).

Normalised (same structure, different spelling): `_x_` → `*x*`, `__x__` → `**x**`, `*`/`+`
bullets → `-`, Setext headings → `#` headings, table cells re-padded with a blank line around
the table, reference links → inline links, list numbering rewritten from the start number,
blank lines collapsed, trailing spaces trimmed except hard breaks, characters that would read as
Markdown escaped.

Kept as text, as the app shows them today: footnote marks and definitions (`[^1]`, escaped as
`\[^1\]`), display math (`$$…$$`). Loose lists (blank lines between items) become tight.

Not kept: raw HTML and HTML comments (they become visible text), link reference definitions
without a use, `javascript:` links. Rather than list every case, `lossless(original)` compares
the structure: it renders the original and its round trip to HTML with `marked` (the same
parser `@tiptap/markdown` uses, with its plain lexer) and compares them after collapsing
whitespace and list looseness. When they differ, the editor shows a notice above the toolbar:
"Some parts of this document, such as HTML, change when edited here. To keep them, edit the
source." with a button to Source; the
person can still edit. Because Save does nothing when nothing changed, a lossy document is only
rewritten when the person saves an edit.

### D6. Translations

The toolbar labels and titles, Edit/Save/Cancel, the link popover, the notice, the discard
question and the toasts are written as whole sentences in the page and collected by
`node scripts/ui-strings.mjs`; their translations go in `src-tauri/i18n/{pt,es,fr,de,ar}.json`
(pt-PT with "tu"). Command ids are kebab-case (`add-row`) and `scripts/ui-strings.mjs` treats
Tiptap's `isActive('bulletList')` and `mailto:` addresses as code, so none of them enter the
catalog. The frame shows no interface text of its own (an empty document shows an
empty line, no placeholder), so nothing in it needs translating. Arabic sets `dir="rtl"` in the
frame.

### D7. Tests

- `canvas/editor/markdown.test.ts`: a rich sample (every construct in D5) survives the round
  trip with its structure (`lossless` true, and specific lines checked), the documented
  normalisations happen, a second round trip is stable, front matter is kept byte for byte, raw
  HTML and comments make `lossless` false, footnotes and display math stay as text.
- `canvas/editor/commands.test.ts`: on a headless Tiptap editor (Tiptap 3 runs without a
  window when its content is JSON and `element` is null), each toolbar command produces the
  Markdown it should (bold → `**x**`, heading 2 → `## x`, lists, quote, code block, link, table)
  and its active state reads back (undo and redo need a mounted view: tried in the app); the
  protocol drops unsafe links, unknown commands, other keys and non-colour theme values.
- `canvas/editor/draft.test.ts` (`DocumentDraft`, in `editor/draft.ts` so it needs no DOM):
  Save calls the save function once with the draft, does nothing when unchanged (also when the
  draft is only the editor's normalisation of it), reports a newer version, ignores a second
  save while one runs.
- Rust (`toolkit/canvas/tests.rs`): `/_editor` is served with its closed policy and loads
  `/_vendor/editor.js`; `serve_library("editor.js")` serves a bundle starting with
  `var cortexEditor=`.
- In the app: make a heading and bold text with the toolbar, save, see one new version by you
  in the history and Markdown in Source; light and dark.

### D8. Platforms

The frame, the protocol and the bundle are the same on Linux (WebKitGTK), macOS (WKWebView)
and Windows (WebView2, where the app protocol is `http://cortexapp.localhost`, already in the
policy). Shortcuts use Ctrl, or ⌘ on macOS (Tiptap's `Mod`); the toolbar titles name Ctrl, and
"Ctrl" is the word users on macOS also recognise from the existing Markdown toolbar.

### D9. Approval and sandboxing

The change runs no commands, reads no files and gives the model no new action. The person's
explicit Save is the only write, through the existing command. The third-party code runs in the
sandboxed, network-less frame described in D2.

## Risks / Trade-offs

- **Normalisation on save** rewrites the spelling of the whole document the first time a person
  saves from the editor; the model's next targeted edits anchor on the new text, which it sees
  in its prompt. Mitigated by the lossless check and by never saving an unchanged draft.
- **Bundle size**: `vendor/editor.js` is 517 KiB minified (163 KiB gzip), Tiptap, ProseMirror,
  `marked` 17 and `linkifyjs`; it is loaded only when editing, and the main bundle does not grow.
- **A frame reload loses the undo history** (tab switch, split); the text is kept (D4).

## Migration Plan

None (project rule: no migrations before the first public release; no stored format changes).

## Open Questions

None.
