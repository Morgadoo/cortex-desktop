# Proposal: artifact-gallery

## Why

Roadmap phase **R2 (Simples e avançado)**, package R2.12. Sources: report 09 §9.2 (one "Artefactos" gallery in the Biblioteca that replaces the "Resources" and "Apps" pages: filters by type, search, cards with a preview, title, type, date and where it came from, actions Abrir, Exportar, Apagar…; the empty-gallery text), §9.5 (the "Criar" menu: five types in simple mode, more with advanced options), §9.1 (a chat's own list stays its Outputs panel; files in the repository or a chat's workspace are not artifacts); report 04 §3.3 ("Aplicações (Pré-visualizar)" moves to Biblioteca → Artefactos); DECISOES B3 (the `artifact.json` envelope), B5 (the store is sealed), B7 (the name "Artefactos" is the recommended one until tested; changing it is translation only); the canonical vision (Biblioteca holds what is not in a project). R2's "Feito quando": a document created in a chat shows in the Artefactos gallery, with versions and origin.

R2.11 (`artifact-store`) keeps every artifact in one sealed store with its envelope; R2.13 (`artifact-panel-header`) opens any of them in one panel; R2.15 (`document-export`) exports documents. But nothing lists the store: the Biblioteca (R2.10, `library-page`) still shows two interim tabs, Resources (store artifacts mixed with files from every chat's workspace) and Apps (live app tiles plus a list of documents and sheets), each with its own way of opening things (a dialog, a modal), and there is no way to delete an artifact.

## What Changes

- **One "Artifacts" tab ("Artefactos") in the Biblioteca** replaces the Resources and Apps tabs. It lists every artifact of the store of a user type (document, presentation, sheet, app, image, diagram, code, and later types as they come), one card each: a small preview (an image's thumbnail; the first lines of a text artifact), the title, the type, where it came from ("From the chat *X*", with the project when the chat is in one) and when it last changed; newest first.
- **Find**: filter chips by type (only types the user has, with counts), a search box over title, text excerpt and source, and a sort switch (newest or oldest first).
- **Act on one**: Open (the artifact panel of R2.13, beside the gallery, with its header, versions, View/Source, editing and Export), Export (the same per-type Export list as the panel, R2.15/R2.16, from the card), Open its chat, and Delete, after a confirmation that names it and says that every version goes and the chat stays.
- **Delete in the store**: `ArtifactStore::delete` removes the artifact's folder (manifest, view files, exports) and the blobs no other artifact uses; a new command `chat_delete_artifact` calls it, only from the person's confirmed action. The model has no tool for it.
- **Listing in the store**: a new command `chat_artifacts` returns one summary per artifact (type, title, origin, dates, version count, size, a short excerpt), read from manifests and the head's source file, sorted newest first.
- **"Create" menu** in the gallery's header (report 09 §9.5): Document, Presentation, Sheet, App and Image; with advanced options also Diagram and Code. Choosing one opens a new chat with the canvas (or image) option on and a first sentence to finish.
- **Empty state**: "You have no artifacts yet. Ask for a document, a sheet or an app in a chat and it shows here.", with the Create menu.
- **Simple mode shows it**: Artifacts is a basic section of the Library, shown always, as Memories or Pages are.
- **One way in**: the Library's `openLibrary('artifacts')` (the All card, the tab, Ctrl+K "Artifacts", which replaces "Apps").
- **What is not an artifact stays reachable**: files a chat's code left in its workspace (CSV results, downloaded files, videos) are listed in that chat's Outputs panel, as now; uploaded files stay under Settings → Privacy & permissions. The gallery says where, in one line.
- New strings in five languages (European Portuguese with "tu"); counts with `plural()`.

## Capabilities

### New Capabilities

- `artifacts/gallery`: the Artefactos gallery: what it lists and how each card reads, filter, search and sort, opening, exporting and deleting an artifact, the Create menu, the empty state, and deletion in the store.

### Modified Capabilities

- `shell/library` (added by `library-page`, not yet archived): the Library's tabs (Artifacts replaces Resources and Apps), what empty kinds say, which tabs simple mode shows (Artifacts always), and the Artefactos slot requirement, which becomes "Artifacts is one tab of the Library".

## Impact

- Rust: `cortex-store::artifacts` (`delete`, a store-wide blob lock), `cortex-traces::registry` (`untrack`), new `src-tauri/src/chat/toolkit/gallery.rs` (listing and deleting), `chat/commands/canvases_commands.rs` (`chat_artifacts`, `chat_delete_artifact`), `handlers.rs`, generated `core/generated/{ipc,commands}.ts`.
- Webview: new `canvas/gallery-model.ts` (pure) with tests and `canvas/gallery.ts` (the tab); `core/library.ts` and `pages/library.ts` (the `artifacts` section), `canvas/artifact-panel.ts` (an Export menu usable from a card), `shell/search.ts`; `pages/apps.ts` and the Resources page in `canvas/outputs.ts` deleted (the chat's Outputs panel stays); styles; `e2e/user-journeys/checklist.py` if it names the removed tabs.
- `src-tauri/i18n/{pt,es,fr,de,ar}.json` and `catalog.json`.
- No network call, no stored format change (deleting removes files only). Linux, macOS and Windows alike.

## Out of scope

- Projects: the "Show also those of projects" switch and the project's Files tab (R4.6, R4.8): the gallery shows every artifact, with its project named on the card.
- Actions of report 09 §9.2 beyond Open, Export, Open its chat and Delete: Continue in a new chat, Duplicate, Share, Move to a project, tags, authors and the origin filters for agents and code tasks (R3.11, R6.8 bring those origins).
- Search inside an artifact's whole content (only the excerpt is searched); thumbnails rendered from documents, slides or apps (a text excerpt or an icon stands in).
- Asking to keep a chat's artifacts when the chat is deleted (§9.2 "Apagar chat"): deleting a chat keeps its artifacts, as now.
- Recovering a deleted artifact ("Recently deleted"): deletion is final after the confirmation.
- No data or settings migration (project rule).
