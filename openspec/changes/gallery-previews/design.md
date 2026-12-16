# Design: gallery-previews

## Context

See proposal.md for why. Current behaviour, `master` at `f197abbe` (R2.12 `artifact-gallery`, R2.11 `artifact-store`, R2.16 presentations and R1.7 offline Mermaid archived):

- `toolkit/gallery.rs → list` returns one `GalleryItem` per user-type artifact with a 240-character plain `excerpt` of text types; `canvas/gallery.ts` shows it in a grey box, an image's thumbnail (`imageUrl`, served by the app protocol), or the type's icon. The header has a "Create" button (menu of `createTypes(advanced)`); then a toolbar (search, Origin, sort), the type chips, a count and the grid.
- The store (`cortex-store::artifacts`, `chat/artifact-store/`) is sealed by default (B5): every file goes through `at_rest::write`; reads through `at_rest::read`.
- Renderers that exist: `ui/markdown.ts → markdown()` (the only HTML sink: DOMPurify, then hooks that turn Mermaid and Marp code blocks into frames and add favicons to citations); `canvas/diagrams.ts → diagramFrame(code, 'mermaid' | 'marp')`, a frame at `cortexapp://localhost/_diagram` that draws with the bundled Mermaid or Marp under `DIAGRAM_CSP` (no network, scripts only from the app) and can return its SVG (`exportKey`); `canvas/presentation.ts` (`/_slides`, one slide at a time); `canvas/artifact-panel.ts → sheetView` (tables from `splitSheets`). Apps are served at `cortexapp://localhost/<id>/` under `APP_CSP`, which allows three CDNs for scripts, styles and fonts.
- `grounding/preview.rs` (`chat/previews/`) caches link previews of web pages as plain JSON: it fetches the network and writes to disk, so it is not reused here (no network, nothing on disk).
- Nothing records when an artifact was opened.

## Goals / Non-Goals

**Goals:** miniatures per type drawn from the stored content without network or the artifact's scripts; cached without plaintext on disk; title and a time line by last open or edit; a Create row; one controls row with a remembered grid/list switch; smooth with 100 artifacts.

**Non-Goals:** see proposal, Out of scope.

## Decisions

### D1. Preview kinds (`canvas/gallery-model.ts`, layer: canvas, pure)

`previewKind(type, source)` decides what a card draws:

| Type | Kind | Drawn from |
|---|---|---|
| document | `page` | the head's Markdown, first 8 KB |
| slides | `slide` | the head's Markdown, first 64 KB (Marp draws the deck; the first slide is kept) |
| diagram | `diagram` | the head's Mermaid, first 64 KB |
| sheet | `grid` | the head's CSV, first 16 KB: first 8 rows × 6 columns of the first sheet |
| code | `code` | the head's text, first 4 KB: first 18 lines |
| app | `snapshot` when the source says its page shows something without scripts, else `placeholder` | the snapshot address (D4) |
| image | `image` | `imageUrl(id)`, as today |
| any other | `icon` | — |

A text type whose source could not be read falls back to `icon`. The kind is pure so it is unit-tested per type.

### D2. Cache: in memory only, nothing on disk

The previews are rendered live from the decrypted content and cached in memory, not as sealed thumbnails on disk. Why:

- The source is what a thumbnail would be made from, and reading it is one decrypt and inflate of a few KB per card (the gallery listing already does it for the excerpt). A sealed thumbnail costs the same decrypt to show, plus writing, invalidating on each version, deleting with the artifact (the delete sweep would grow), and a second copy of the content to keep sealed and to wipe.
- Rasterising in the window is not possible for the cases that cost most: a frame's drawing with HTML labels (Mermaid's `foreignObject`, Marp's sections) taints a canvas, so it cannot become a PNG to store anyway.
- Nothing new can leak: no file is written. The WebView's own HTTP cache does not keep them either: the snapshot address answers `Cache-Control: no-store`, and SVGs are `data:` URLs.

The cache (`canvas/gallery-previews.ts`) is a `Map` in the page, keyed `id:versions:theme`, of at most 300 entries (oldest dropped first): the source payload of each artifact and, for diagrams and slides, the drawn SVG. A new version changes `versions`, so it is drawn again; a theme change draws diagrams again (Mermaid's colours follow the theme). Closing the window empties it.

### D3. Sources in batches (`toolkit/gallery.rs`, layer: chat toolkit)

```rust
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct PreviewSource { id: String, text: Option<String>, snapshot: bool }
pub(crate) fn preview_sources(config_dir, ids: &[String]) -> Vec<PreviewSource>
```

For each id (at most 48 per call; unknown or internal ids are left out), reads the head's source file once, cut at a line end to the type's cap (D1) and to a character boundary; an app gets `snapshot` (D4) and no text; an image or other type gets neither. Read only: nothing is written. Command `chat_gallery_previews(ids)` on `spawn_blocking`.

The page asks for the cards that come within 600 px of the viewport (an `IntersectionObserver`), gathered for one frame, so scrolling a 100-card gallery asks a dozen ids at a time and never all at once.

### D4. App snapshots (`toolkit/canvas/snapshot.rs`, layer: chat toolkit; route in `canvas.rs → serve`)

`cortexapp://localhost/snapshot/<id>/` serves the app's entry page (`/snapshot/<id>/<file>` its other files, for a stylesheet or an image) with:

- `SNAPSHOT_CSP`: `default-src 'none'; script-src 'none'; style-src cortexapp: http://cortexapp.localhost 'unsafe-inline'; img-src cortexapp: http://cortexapp.localhost data: blob:; font-src cortexapp: http://cortexapp.localhost data:; media-src 'none'; connect-src 'none'; frame-src 'none'; form-action 'none'; base-uri 'none'`: no script, no network (the CDNs `APP_CSP` allows are not here);
- every `<script>…</script>` element removed from the HTML before it is served (a second guard), and `Cache-Control: no-store`;
- a JavaScript file asked for under the snapshot address is refused (404).

The card frames it as `<iframe sandbox="" tabindex="-1" aria-hidden="true">` (no `allow-scripts`: a third guard), drawn at 1280×800 and scaled down, `pointer-events: none`. A frame exists only while its card is within reach of the viewport (D3's observer) and is removed past it, so a long gallery holds a few live frames at most.

`worth_snapshot(html)`: the entry page shows something without scripts — after removing `script`, `style`, `noscript` and `template` elements and every tag, at least 12 characters of text remain in the body. Otherwise the card shows the placeholder "Runs when opened" with the app icon: a page that builds itself with JavaScript would snapshot as a blank frame, which reads as broken.

### D5. Diagrams and slides drawn once (`canvas/diagrams.ts`, layer: canvas)

`snapshotSvg(code, kind, theme): Promise<string | null>` makes a `_diagram` frame (the R1.7 one: bundled Mermaid and Marp, `DIAGRAM_CSP`, sandboxed), off screen at 1280 px wide, waits for its first height report (sent after drawing), asks for its SVG with `standalone: true`, removes the frame and resolves (null after 8 s or on a drawing error). At most two run at once; the rest queue.

For Marp, `standalone` makes the frame return the first slide alone as a self-contained SVG: the slide's `svg` wrapped in an outer SVG whose `foreignObject` holds the deck's CSS in a CDATA `<style>` and the `marpit` container its selectors expect; `snapshot=1` skips Marp's WebKit polyfill (it would bake the frame's scale into the slide). For Mermaid, the SVG as exported today (its styles are inside it).

The card shows the SVG as `<img src="data:image/svg+xml,…">`: an SVG image never runs script nor loads anything. The slide is drawn at its natural 1280×720 inside a stage scaled by CSS (D9), because WebKit does not scale a `foreignObject` with its SVG's `viewBox`.

### D6. The Create row replaces the Create button

"Create something new" sits between the gallery's header and the controls row: one tile per `createTypes(showAdvanced)` entry (icon on a tinted square in the type's colour, label under it), then "+". A tile starts the same new chat the menu did (`newChatFor(starter, mode)`); "+" starts a chat with the canvas option on and an empty message box ("Something else").

It replaces the button rather than sitting beside it: both would offer the same five or seven choices twice, one of them behind a click; the tiles are one click, show what can be made before anything exists, and the empty gallery needs nothing else (its sentence stays, the row above it is the way to act). The tiles are buttons in a `role="group"` labelled "Create something new"; Tab reaches each.

Colours: new tokens `--kind-document`, `--kind-slides`, `--kind-sheet`, `--kind-app`, `--kind-image`, `--kind-diagram`, `--kind-code` in `tokens.css`, a light and a dark value each, picked from hues the app already uses (accent teal, info blue, merged purple, warning amber, danger rose, success green); the tile is the colour mixed 18% into `--bg-elevated` with the icon in the colour itself, so both themes keep contrast. Not the reference's colours.

### D7. The time line (`gallery-model.ts → timeLine`)

`timeLine(item, now)`: the later of `opened` and `modified` decides the verb, Opened or Edited (a tie reads Edited). Then, from `now`:

| Age | Text |
|---|---|
| under a minute | "Opened just now" |
| under an hour | "Opened {0} min ago" |
| same calendar day, or under 24 h | "Opened {0} h ago" (`plural`) |
| the calendar day before | "Opened yesterday" |
| under 7 days | "Opened {0} days ago" (`plural`) |
| else | "Opened on {0}", the date in the interface language (day and short month, the year when it is not this year's) |

Each is a whole sentence per verb (twelve strings), so every language keeps its own word order; European Portuguese reads "Aberto há 2 h", "Editado ontem".

### D8. Recording an open (`cortex-store::artifacts`, layer: store crate)

`ArtifactStore::mark_opened(id)` writes `<root>/opened.json`, `{ "<id>": "<RFC 3339>" }`, through the same sealed atomic write as manifests (`blobs::write_atomically(path, bytes, sealed)`), under a file lock; `opened()` reads it (an unreadable file reads as empty, logged); `delete` removes the id. The file holds ids and times only, and is sealed with the rest of the store.

`chat_artifact_opened(id)` calls it; `canvas/artifact-panel.ts → openArtifact` calls the command without waiting (a failure is logged, never shown) — so opening from a chat counts too. `GalleryItem` gains `opened: Option<Timestamp>`.

### D9. Layout, controls and the list (`canvas/gallery.ts`, `gallery.css`, layer: canvas)

- **Controls row**: one compact row of 32 px controls. On the left a Type select ("All types · 12", "Documents · 4", ...: only the types the user has, each with its count, as the filter by type already required), Origin (when shown) and the sort select; on the right a search field (icon, 200 px) and a two-button segmented switch Grid | List (`aria-pressed`, titles "Grid view", "List view"). It wraps on a narrow window. The count stays under it. *Why a select and not the former chips*: in the app check the seven type chips took two lines and pushed the other controls to a third, so the row was not one row; a select keeps the same filter, counts and keyboard reach in one control.
- **View preference**: `choice('cortex.gallery.view', ['grid', 'list'], 'grid')` in `core/prefs.ts`'s style, kept in local storage (a per-device convenience, like a sort order).
- **Grid card**: the preview frame (16:10, framed with `--border`, radius `--radius-lg`, background `--bg-hover`), the type badge in its bottom-left corner (icon, `title` and `aria-label` the type), Export and More in its top-right corner (opacity 0 until the card is hovered or has focus within, so keyboard users see them); under it the title (one line, ellipsis) and the time line (muted, `--fs-xs`). The card's `aria-describedby` points to a visually hidden line with type and source.
- **List row**: a 40 px type tile (the image itself for images), title, then a muted line with type · source · time line; Export and More at the end, always shown.
- **Scaling**: one `ResizeObserver` on the grid writes the preview width as `--thumb-w` (unitless px); each stage is drawn at its natural width (page 640, slide 1280, app 1280, grid 640) and scaled with `transform: scale(calc(var(--thumb-w) / <natural>))`, so typography is real, only smaller.
- **Document page**: the page (`--bg-elevated` with `--border`, `--shadow-sm`) holds the title as `h3`, the date (created) muted, then the body through `inertMarkdown()` (D10), clipped with a fade.
- **Lazy drawing**: every card is cheap DOM (title, time, an empty frame); the observer of D3 fills the frame when the card comes near, and `content-visibility: auto` with an intrinsic size lets the browser skip cards far off screen. Diagrams and slides show the type icon until their SVG arrives.

### D10. No script in a preview

- Documents: `ui/markdown.ts → inertMarkdown(text)`: the same DOMPurify pass as `markdown()`, plus `img`, `video`, `audio`, `source`, `picture`, `svg`, `math`, `a` forbidden (links unwrapped to text, so nothing loads and nothing is clickable inside a card), and none of the hooks (no diagram frames, no favicon look-ups, no code-block buttons). It stays in the one HTML-sink module.
- Diagrams and slides: drawn in the sandboxed offline frame (D5) and shown as SVG images.
- Apps: D4's three guards.
- Images: the stored image, as today.
- Sheets and code: text nodes built with `h()`.

The previews container is also `inert`, so nothing in it takes focus or a click; the card's own buttons do.

### D11. Performance measure

With `cortex.perf` = `1`, the gallery logs (`logInfo`) the time to draw the cards, each previews batch (ids, ms) and each snapshot (ms). A Rust test `previews_for_a_hundred_artifacts_are_quick` creates 100 mixed artifacts and checks `list` plus `preview_sources` for 12 ids stay under a generous bound; the app check measures a 100-artifact gallery in the window (first draw, scroll to the end) and the numbers go in the change's report.

## Risks / Trade-offs

- Each session draws diagrams and slides again (about 100–300 ms each, two at a time, only for cards on screen). Accepted for nothing on disk; the in-memory cache keeps them while the window is open.
- A static snapshot of an app can differ from the running app (state set by scripts is missing). The placeholder covers apps that would be blank; the card still opens the live app.
- WebKit's `foreignObject` handling in SVG images varies; if a slide draws badly as an image the card falls back to the deck's title on a 16:9 stage (checked in the app on Linux; macOS uses WebKit too, Windows' WebView2 handles `foreignObject` in images).
