# Proposal: gallery-previews

## Why

Asked for by the owner, as an improvement of R2.12 `artifact-gallery` (archived), run beside roadmap phase **R4**; it belongs to **R2 (Simples e avançado)**, whose gallery it finishes. Sources: report 09 §9.2 ("Cada cartão mostra miniatura, título, tipo, 'há 2 dias', e de onde veio"), §9.5 (the Create menu), DECISOES B5 (the store is sealed), and a screenshot of another app's library the owner sent as the reference for layout (not for branding).

The gallery R2.12 shipped reads as loose text: each card's "preview" is the first 240 characters of the source folded into one paragraph (a Mermaid diagram reads `flowchart LR A[Planear]…`, a deck its front matter), and the app and image types alone get something visual. Creating needs two clicks through a "Create" button; filters, sort and search take three rows; and there is no list view. The owner wants each card to show a real miniature of the artifact, one-click creation tiles, and compact view controls.

## What Changes

- **Real miniatures.** Each card's framed preview draws the artifact itself, from the stored content, with no network and no script of the artifact running:
  - a document is a small rendered page: its title as a heading, its date, and the start of its body in the app's own Markdown typography;
  - a presentation shows its first slide as Marp draws it;
  - a diagram is the Mermaid diagram drawn;
  - a sheet is its grid (the first rows and columns of the first sheet);
  - an app is a static snapshot of its page, scripts off and network off, or a clear "Runs when opened" placeholder when its page has nothing to show without scripts;
  - an image is the image; code is its first lines in monospace; other types keep their icon.
- **Cards like a library.** The miniature sits in a framed area at the top of the card; below it, the title on one line and a quiet time line: "Opened 2 h ago" or "Edited yesterday", by whichever came last, the person opening it or a new version. The type is a labelled badge on the preview; Export and More appear on the card (on hover and keyboard focus); the source moves to the list view and the card's description.
- **When an artifact was last opened** is recorded when the artifact panel opens it (from the gallery or a chat), in one file of the store, sealed like the rest of it.
- **A "Create something new" row** above the grid: one coloured tile per type the Create menu offers (five in simple mode, seven with advanced options), and a "+" tile that opens a new chat with the canvas option on and an empty message box for anything else. It replaces the gallery's "Create" button (see design D6).
- **View controls in one row**: a compact Type select (each type with its count) on the left, and search, Origin (when shown), sort and a grid/list switch on the right, compact. The grid/list choice is remembered on this computer.
- **A list view**: one row per artifact with a small type tile, title, type, source and time line, and the same actions.
- **Cheap and safe**: previews are fetched only for cards on screen or about to be, in batches, drawn from the decrypted content in memory and cached in memory only (no thumbnail is written to disk, sealed or not); diagrams and slides are drawn once in the app's offline sandboxed frame and kept as an SVG image; a gallery of 100 artifacts is measured.
- New strings in five languages (European Portuguese with "tu"); counts and times as whole sentences with `plural()`.

## Capabilities

### Modified Capabilities

- `artifacts/gallery`: cards (miniatures, title, time line, type badge), the Create row in place of the Create menu, the controls row and the list view; new requirements for preview safety, the in-memory cache and lazy drawing.
- `artifacts/store`: the store keeps when each artifact was last opened, sealed, and forgets it when the artifact is deleted.
- `artifacts/app-sandbox`: a static, script-free and network-free snapshot address for an app's page.

## Impact

- Rust: `cortex-store::artifacts` (`mark_opened`, `opened`, `delete` forgets the time); `toolkit/gallery.rs` (`opened` on `GalleryItem`, `preview_sources`); new `toolkit/canvas/snapshot.rs` and the `snapshot/<id>/` route in `toolkit/canvas.rs → serve`; `toolkit/canvas/frames.rs` (the diagram frame can give a standalone first-slide SVG); `commands/canvases_commands.rs` (`chat_gallery_previews`, `chat_artifact_opened`); generated `handlers.rs`, `commands.ts`, `ipc.ts`.
- Webview: `canvas/gallery-model.ts` (preview kinds, time line, view pref) with tests; `canvas/gallery.ts` (row, controls, grid/list, lazy previews); new `canvas/gallery-previews.ts` (drawing and the in-memory cache); `canvas/diagrams.ts` (`snapshotSvg`); `ui/markdown.ts` (`inertMarkdown` for previews); `canvas/artifact-panel.ts` (records an open); `styles/app/canvas/gallery.css`; `static/styles/tokens.css` (the type tiles' colours).
- `src-tauri/i18n/{pt,es,fr,de,ar}.json` and `catalog.json`.
- No network call, no new process-wide static. Linux, macOS and Windows alike (the snapshot address uses `appUrl`, which spells the app protocol per platform).

## Out of scope

- Thumbnails written to disk (sealed or not): previews are drawn in memory each session (design D2).
- Running an app to snapshot it, or snapshots of multi-page apps beyond their entry page.
- Previews for the later types (whiteboard, 3D, audio, video…): they keep their icon until they have a renderer.
- The reference's other tabs (Recents, Chats, Scheduled), its "Anyone" filter and its banner.
- Drag to reorder, pinning, selection of several cards.
- No data or settings migration (project rule).
