# Proposal: library-page

## Why

Roadmap phase **R2 (Simples e avançado)**, package R2.10. Sources: report 04 L3 ("Conhecimento unificado": Knowledge, Libraries, Resources and Instructions become one page with filters) and §3.2 (Biblioteca is the only place for knowledge outside a project, with few entries in simple mode); report 03 §5 item 15 (the "Context" submenu becomes "Biblioteca", opened as one page with cards; memory and Instructions together; Workflows beside Skills); report 10 §6.2, row R2 (reserve a "Fontes" tab in the Biblioteca for the Hub); the canonical vision §1 (Biblioteca holds memories, pages, file libraries, instructions, skills and workflows). R2's "Feito quando": no knowledge outside the Biblioteca or a project.

R2.6 (`pillar-sidebar`) put a Biblioteca entry at the foot of the sidebar, but it still opens six separate pages (Knowledge, Skills, Libraries, Workflows, Resources, Apps) under an interim row of tabs, with Instructions as a dialog only reached from that row, and knowledge pages are still opened directly from the composer's + menu, a chat's knowledge pill, search results and Ctrl+K. There is no way to see at a glance what the assistant knows, nor to search across it.

## What Changes

- **One Biblioteca page** (`page: 'library'`) replaces the Knowledge, Skills, Libraries, Workflows, Resources and Apps pages as destinations. It has a header with a search box, a row of tabs with counts, and a body:
  - **All** (the default): one card per kind with its count, what it is, and, when empty, how to add one, with the button that does it.
  - **Memories** (the facts the assistant keeps), **Pages** (knowledge pages), **File libraries**, **Instructions** (a summary of the user's instructions with "Edit instructions"), **Skills**, **Workflows**: each tab shows that kind's existing page inside the Biblioteca, with an empty state that says how to add one.
  - **Resources** and **Apps**: kept as tabs, grouped as the slot where R2.12 puts the single "Artefactos" gallery, which replaces both.
  - **Sources** ("Fontes"): reserved for the Hub (R9.3), shown disabled with "Coming soon".
- **Search across kinds.** Typing in the Biblioteca's search box lists the matching memories, pages, file libraries (by name, description or document), instructions, skills, workflows, resources and apps, grouped by kind with counts; choosing one opens its tab.
- **Simple and advanced.** With advanced options off the tabs are All, Memories, Pages, File libraries and Instructions, plus Skills, Workflows, Resources or Apps when the user already has some (or when one is asked for by a link). Advanced options show every tab, and Sources.
- **One way in.** Every place that opened a knowledge page (the sidebar's Biblioteca entry, the + menu's "Open Knowledge", "Manage libraries", "Manage workflows" and "New skill", a chat's knowledge pill, search-mode results, Ctrl+K) opens the Biblioteca at the right tab through one function, `openLibrary(tab)`. The Instructions dialog is opened only from the Biblioteca. The interim tab row of R2.6 (`shell/library-tabs.ts`) and the dead "placeholder" pages in `pages/connections.ts` (whose Instructions button was another way in) go.
- e2e: the `checklist` navigation step and `adapt` reach Memories through the Biblioteca's tabs.
- New strings in five languages (European Portuguese with "tu").

## Capabilities

### New Capabilities

- `shell/library`: the Biblioteca page: its tabs and what each shows, counts, empty states, search across kinds, the simple and advanced tabs, the reserved Sources tab and the Artefactos slot, and the single way into knowledge.

### Modified Capabilities

- `shell/navigation` (added by `pillar-sidebar`, not yet archived): the requirement "Library holds the former Context items" (tabs above six pages) is removed and replaced by "Library opens one page".

## Impact

- Webview only. New pure module `webview/pages/app/core/library.ts` (tabs, visibility, counts, search) with tests; new `webview/pages/app/pages/library.ts` (the page); `pages/knowledge.ts` (show only memories or only pages), `pages/instructions.ts` (a summary panel); `core/state.ts` (`Page` and `View`), `core/pillars.ts`, `shell/main.ts`, `shell/sidebar.ts`, `shell/search.ts`, `chat/composer/plus-menu.ts`, `chat/transcript.ts`, `chat/searchmode.ts`, `pages/connections.ts`; `shell/library-tabs.ts` deleted; styles in `webview/styles/app/pages/knowledge-pages.css` and `shell/sidebar.css`.
- `e2e/user-journeys/checklist.py`, `adapt.py`.
- `src-tauri/i18n/{pt,es,fr,de,ar}.json` and `catalog.json`.
- No Rust, no stored format, no network call. Linux, macOS and Windows alike.

## Out of scope

- The Artefactos gallery itself and the "Criar" menu (R2.12); Resources and Apps stay as they are until then.
- The Sources tab's content: trust levels, "Validar"/"Contestar" (R9.3), and "Partilhado" (R10).
- The "all / this project" scope filter (R4.8) and the project page's own memories and files (R4.1).
- Merging memories and instructions into one "Memória e preferências" editor, or workflows into skills (report 03 item 15 suggests both): they stay separate kinds, side by side, because their stores and editors differ; a later change may merge them.
- Changes to what each kind's page does (editing, importing, syncing folders): the pages are reused as they are.
- No data or settings migration (project rule).
