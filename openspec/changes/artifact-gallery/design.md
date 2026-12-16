# Design: artifact-gallery

## Context

See proposal.md for why. Current behaviour, `master` at `e5e0bdb` (R2.10 `library-page` merged, not archived; R2.11, R2.13, R2.15, R2.16 archived):

- `cortex-store::artifacts::ArtifactStore` (sealed at `chat/artifact-store/`): `create`, `save`, `record_export`, `load`, `list`, `manifests`, `tree`, `files`. No delete. Blobs (`blobs/sha256/…`) are shared between artifacts by hash.
- `toolkit/canvas.rs` reads store artifacts of the canvas kinds (`kind_of`: document, sheet, app, diagram, slides, code, image) as `Canvas`; `chat_get_canvas` returns one with every version. Canvases record only `origin.chatId`.
- `toolkit/outputs.rs → all/for_conversation` (`chat_outputs`) mixes store canvases (images left out) with files of each chat's sandbox workspace. The chat's Outputs panel (`canvas/outputs.ts → openOutputsPanel`) and the Library's Resources tab (`ResourcesPage`) show it; `pages/apps.ts → AppsPage` (`chat_list_apps`, `chat_list_canvases`) shows live app tiles and a list of documents and sheets. Both are mounted only by `pages/library.ts` (source check in `core/library.test.ts`).
- `core/library.ts`: sections `… 'resources' | 'apps' …`, `ARTIFACT_SECTIONS = ['resources', 'apps']`, both of level `content` (simple mode shows them only when the user has some).
- `canvas/artifact-panel.ts → openArtifact(id)` draws into the side panel, whose host only a chat registers (`setPanelHost` in `chat/chat-view.ts`, never cleared); `exportMenu` and `runExport` are private to the panel. The Export lists are per type in `canvas/artifact-model.ts` (`exportsFor`, `addExport`; Word/PDF from `document-export.ts`, the presentation's from `presentation.ts`).
- `cortex-traces::registry::track` gives each stored artifact a row of use counts.

## Goals / Non-Goals

**Goals:** one gallery of the store in the Library, replacing Resources and Apps; cards with type, title, source, date and a cheap preview; filter by type, search, sort by date; open in the artifact panel; export with the panel's lists; delete with confirmation, removing the content from disk; a Create menu; empty state; shown in simple mode; one entry point.

**Non-Goals:** see proposal, Out of scope.

## Decisions

### D1. Deleting in the store (`cortex-store::artifacts`, layer: store crate)

`ArtifactStore::delete(&self, id) -> Result<(), StoreError>`:

1. Under the manifest's `file_lock` and a store-wide blob lock (`file_lock::hold(<root>/blobs)`), read the envelope, collect the blob hashes it uses: every version's tree hash and the files of each tree it can read.
2. Remove the artifact's folder (`remove_dir_all`: manifest, `source/`, `assets/`, `exports/`).
3. Sweep: read every remaining artifact's versions' trees and drop from the candidates every hash still used; remove the candidates' blob files. If any remaining tree cannot be read the sweep stops and removes no blob (a blob kept by mistake costs space; one removed by mistake loses another artifact's content); it is logged.

`create` and `save` take the same blob lock (after the manifest lock, the order delete uses too) from the first blob write to the manifest write, so a sweep never sees blobs written for a manifest not yet on disk. `NotFound` when the id names nothing. The folder is found as `load` finds it, so sealed and plain stores both work.

Why remove blobs: the store is the only copy of the content, sealed; "delete" in the window must mean the text is no longer on the disk, not only unlisted. Shared blobs stay because another artifact (a duplicate, an identical image) still reads them.

`cortex-traces::registry::untrack(config_dir, kind, id)` deletes the artifact's use row, so the registry lists nothing that is gone.

### D2. Listing and the commands (`toolkit/gallery.rs`, layer: chat toolkit)

```rust
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct GalleryItem {
    id: String, artifact_type: ArtifactType, title: String,
    chat_id: Option<String>, project_id: Option<String>,
    created: Timestamp, modified: Timestamp,
    versions: usize, bytes: u64,
    /// The first characters of the head's source text, for documents, presentations, sheets,
    /// diagrams and code; empty for apps, images and files over 256 KB.
    excerpt: String,
}
```

`list(config_dir) -> Vec<GalleryItem>`: every envelope of `ArtifactStore::local` whose type is of the user group (`TypeGroup::User`: internal types such as skills or memories belong to their own Library tabs), newest `modified` first. Size from the head's tree; the excerpt from the head's source blob (one decrypt and inflate per text artifact, capped at 256 KB, cut to 240 characters with Markdown marks and runs of space folded). `delete(config_dir, id)`: parses the id, refuses a type outside the user group, calls `ArtifactStore::delete` and `untrack`.

Commands in `commands/canvases_commands.rs`, thin: `chat_artifacts() -> Vec<GalleryItem>` and `chat_delete_artifact(id)`, both on `spawn_blocking`. No tool of the model reaches `delete`.

### D3. The pure model (`canvas/gallery-model.ts`, layer: canvas, no DOM)

- `GALLERY_KINDS`: per artifact type shown, its label ("Document", "Presentation", "Sheet", "App", "Image", "Diagram", "Code", then later user types with a generic label), plural label for the chip, and icon. `kindLabel(type)`.
- `kindCounts(items)` → the chips: `all`, then each type present, in `GALLERY_KINDS` order, with counts.
- `filterGallery(items, { kind, query, sort, sourceOf })`: by type; by every word of the query (case- and accent-insensitive, same folding as the Library's search) over title, excerpt and source label; sorted by `modified`, newest or oldest first (ties by title).
- `sourceLabel(item, chats, projects)` → "From the chat {0}" / "From the chat {0}, in {1}" / "From a deleted chat" / "" when no origin.
- `CREATE_TYPES` and `createTypes(advanced)`: Document, Presentation, Sheet, App, Image; with advanced options also Diagram and Code (report 09 §9.5; the other "advanced" types of the report do not exist yet). Each has the composer option it turns on (`canvas` or `image`) and a first sentence to finish ("Write a document about ").
- `deleteQuestion(title, versions)` → the confirmation sentence with `plural()` ("Delete “{1}” and its {0} versions? …").

### D4. The tab (`canvas/gallery.ts → GalleryPage`, layer: canvas)

Mounted by `pages/library.ts` as the `artifacts` section, like the other kinds' pages.

- Head: a toolbar with the search box, a sort select (Newest first / Oldest first), and the Create menu button; chips by type with counts.
- A grid of cards (`.gallery-card`): preview (image: `<img loading=lazy>` from the app protocol's current-version URL; text types: the excerpt in a clipped block; app and others: the type's icon), title, a line "Type · source · date" (`timeLabel`), and buttons Open, Export, more (Open its chat, Delete). Click on the card opens.
- **Open**: the gallery registers itself as the side-panel host while mounted (`setPanelHost`, cleared on `dispose`), so `openArtifact(id)` opens the R2.13 panel beside the grid, with everything the panel does in a chat. The panel host is a column of the gallery, collapsing the grid to fewer columns. `ChatView` sets its own host on creation, after the Library is disposed, so nothing is shared.
- **Export**: `artifact-panel.ts` exports `exportMenuFor(trigger, id)`, which loads the artifact (`chat_get_canvas`) and shows the same per-type entries through the same `runExport`, leaving out the entries that need a drawn frame (SVG/PNG of a diagram), which stay in the panel.
- **Delete**: `confirmDialog` with `deleteQuestion`, danger style; on yes `chat_delete_artifact`, close the panel if it shows it, drop the card, toast "Artifact deleted."; errors through `reportError`.
- **Empty**: no artifacts → `emptyState` with the report's sentence and the Create menu; filters with no match → "No artifact matches."
- A footnote: "Files your chats saved, such as code results, are in each chat's Outputs panel." (where the non-artifacts are).
- **Create**: a popover menu of `createTypes(showAdvanced)`; choosing one calls `newChat()` semantics: `navigate({ kind: 'home' })`, sets the composer's canvas option (or image mode) and its text to the translated first sentence, and focuses it. The Library does not create anything by itself; the model creates the artifact when the person sends.

### D5. The Library (`core/library.ts`, `pages/library.ts`)

`LibrarySection` loses `resources` and `apps` and gains `artifacts` (label "Artifacts", icon `grid`, level `basic`, description "Documents, presentations, sheets, apps and images made in your chats.", empty state with the report's text and no add button, since one is made by asking in a chat). `ARTIFACT_SECTIONS` goes; the tabs draw a separator before `artifacts` (the slot) as before. `loadItems` reads `chat_gallery` for the search and count (title, detail = type label and excerpt). The source check is updated: `ResourcesPage` and `AppsPage` no longer exist, `GalleryPage` is built only in `pages/library.ts`, and no file names the removed tabs (`'resources'`, `'apps'` as Library tabs) or `chat_list_apps`.

`shell/search.ts`: Ctrl+K "Apps" becomes "Artifacts" → `openLibrary('artifacts')`.

### D6. What goes, and where non-artifacts are

- `pages/apps.ts` (AppsPage) is deleted, and with it the command `chat_list_apps`, which nothing else calls (its `canvas::list_apps` stays for the canvas tests only; this also keeps the public functions of `chat` under the 400 that `measure-plan.py` allows, with the two new commands). The window no longer calls `chat_outputs` without a chat id; that form is left for a later clean-up (`outputs::all` is covered by an existing test).
- `ResourcesPage` is removed from `canvas/outputs.ts`; `chat_outputs` and `openOutputsPanel` stay: a chat's Outputs panel lists its artifacts and its workspace files (code results, generated images, videos).
- Uploaded files stay under Settings → Privacy & permissions (unchanged).

### D7. Tests

- Rust, `cortex-store/src/artifacts/tests.rs`: `deleting_removes_the_folder_and_unshared_blobs` (two artifacts sharing one file blob: deleting one removes its folder and private blobs, keeps the shared blob, the other still reads back), `deleting_an_unknown_id_is_not_found`, `a_deleted_artifact_is_not_listed`.
- Rust, `toolkit/gallery.rs`: `list` returns user types only, newest first, with chat origin, version count, size and a folded excerpt; images have no excerpt; `delete` removes it from `list` and from `chat_get_canvas`, and refuses an unknown id.
- TypeScript, `canvas/gallery-model.test.ts`: kinds and labels for every canvas kind; chips only for present types with counts; filter by type; search by title, excerpt and source, case and accents, every word; sort newest and oldest; source labels (chat, chat in a project, deleted chat); `createTypes` simple (5) and advanced (7); the delete question in both plural forms.
- `core/library.test.ts`: sections now `… workflows, artifacts, sources`; Artifacts shows in simple mode with nothing; source checks as in D5, and that `pages/apps.ts` is gone and `ResourcesPage` is not exported.

### D8. Strings

New: the gallery's labels, chips, sort, Create menu and its first sentences, card actions, the empty state (report 09's sentence), the footnote, the delete question (`plural`), toasts, "Artifacts" and its description. European Portuguese with "tu": "Artefactos", "Criar", "Ainda não tens artefactos. Pede um documento, uma folha ou uma aplicação num chat e ele aparece aqui."

### Approval and sandboxing

Nothing here runs commands or lets a model act. Deleting is only the person's action, after a confirmation that names the artifact; the model has no tool to delete. Opening reuses the panel, whose apps run in the existing sandboxed frame. Exports reuse the existing commands, which write only where the person picks in the save dialog.

### Platforms

Linux, macOS and Windows alike: the store paths are joined per platform as before (`under`), and image previews use the app protocol URL that already differs on Windows (`appUrl`).

## Risks / Trade-offs

- **The sweep reads every tree.** Deleting reads one tree blob per version of every remaining artifact: fine for hundreds of artifacts (milliseconds each), slow only for a store with tens of thousands of versions; deletes are rare and run off the window's thread. A reference count could replace it later.
- **Sync.** A deleted artifact's files are removed locally and the sync's tombstones remove them elsewhere; a blob shared with an artifact that exists only on another device would be removed here and come back from that device's next sync, since sync copies files by path.
- **The excerpt reads content** (one blob per text artifact on each opening of the tab). Capped by size; measured in the app check.
- **Panel beside the gallery.** The panel host was only ever a chat; registering it from the Library means a panel action that assumes a chat (none found: the panel uses only the artifact id) would run without one.
