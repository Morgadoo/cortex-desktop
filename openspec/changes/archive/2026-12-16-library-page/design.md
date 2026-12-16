# Design: library-page

## Context

See proposal.md for why. Current behaviour, `master` at `6171cf1` (R2.6 `pillar-sidebar` merged, not archived):

- `core/state.ts`: `Page` has `knowledge`, `skills`, `libraries`, `workflows`, `resources` and `apps`, each a page of its own. `core/pillars.ts → LIBRARY_PAGES` lists them and `isLibraryPage` marks Biblioteca current in the sidebar; `shell/library-tabs.ts` draws a tab row above them (plus an Instructions button that opens the dialog), placed by `shell/main.ts → renderMain`.
- `pages/knowledge.ts → KnowledgePage` holds two kinds behind its own Pages/Facts tabs: knowledge pages (`chat_knowledge_pages`) and memories (`api.memories()`), with the "Use knowledge", "Save new facts", "Keep sensitive data out" switches and the learning rows (`pages/learning.ts`).
- `pages/libraries.ts → LibrariesPage` (`chat_list_libraries`), `pages/skills.ts → SkillsPage` (`api.skills()`), `pages/workflows.ts → WorkflowsPage` (`chat_workflows`), `canvas/outputs.ts → ResourcesPage` (`chat_outputs`), `pages/apps.ts → AppsPage` (`chat_list_apps`): each a full page with its header and actions.
- `pages/instructions.ts → openInstructions()` is a dialog; it is opened from the interim tab row and from `pages/connections.ts → PlaceholderPage`, a fallback page `renderMain` builds for a `Page` it has no class for (none is left: every `Page` has its own class).
- Other ways into knowledge: `shell/sidebar.ts` (Biblioteca → Knowledge), `shell/search.ts` (Ctrl+K: Skills, Library, Knowledge, Libraries, Workflows, Apps), `chat/composer/plus-menu.ts` ("New skill", "Open Knowledge", "Manage libraries", "Manage workflows"), `chat/transcript.ts` (a knowledge pill), `chat/searchmode.ts` (search results of kind knowledge or library).
- Settings hold no knowledge items: the profile's name is also in the Instructions dialog, and the "Search and documents" settings say how libraries are read (embedding, extraction), not what is in them; they stay in Settings.

## Goals / Non-Goals

**Goals:** one Biblioteca page for every kind of knowledge outside a project, with counts, search across kinds and an empty state per kind that says how to add one; a reserved Sources tab and a clear slot for R2.12's Artefactos; one way in (`openLibrary`), pinned by a test; simple mode shows the essentials.

**Non-Goals:** see proposal, Out of scope.

## Decisions

### D1. A pure model: `core/library.ts` (layer: core, no DOM)

- `type LibrarySection = 'memories' | 'pages' | 'files' | 'instructions' | 'skills' | 'workflows' | 'resources' | 'apps' | 'sources'` and `type LibraryTab = 'all' | LibrarySection`.
- `LIBRARY_SECTIONS`: one entry per section, in tab order, with its label, icon, one-line description, `level` and empty state (title, how to add one, and the label of the button that adds one):
  - `basic`: memories, pages, files, instructions: always shown.
  - `content`: skills, workflows, resources, apps: shown in simple mode when the user has at least one (report 04 §3.2: few entries in simple mode, more when the user already has content there), always in advanced.
  - `reserved`: sources, shown in advanced mode only, disabled, with "Coming soon".
- `ARTIFACT_SECTIONS = ['resources', 'apps']`: the Artefactos slot. R2.12 replaces these two entries by one `artifacts` section; the page draws the slot after a separator so the gallery has an obvious place.
- `visibleTabs({ advanced, counts, current })` → the tabs to draw: `all`, then each section by the rule above; the tab in use always shows (as the Code entry does while in use), so a link to Skills in simple mode works.
- `LibraryItem { section, id, title, detail }` and `searchLibrary(items, query)` → the items whose title or detail holds every word of the query (case- and accent-insensitive), in section order and, within a section, titles that match first; `groupBySection(items)` → `[section, items][]` in tab order. Instructions are one item (the name, tone and custom text) when any is set.
- `countsOf(items)` → `Record<LibrarySection, number>`; the page counts what it loaded with it.
- `libraryView(tab?)` → `{ kind: 'page', page: 'library', tab }`, and `openLibrary(tab?)` = `navigate(libraryView(tab))`: the one function every other module calls.

Why a module of its own: which tabs show, what counts, and what search finds are the rules the tests must pin; none needs a window.

### D2. View and routing

`Page` loses `knowledge`, `skills`, `libraries`, `workflows`, `resources`, `apps` and gains `library`; the page view gains `tab?: LibraryTab`. `shell/main.ts → viewKey` gives `page:library:<tab>`, so a tab change builds the tab's content afresh and back/forward walk tabs; `renderMain` builds `LibraryPage(tab)` and stops drawing `libraryTabs`. `core/pillars.ts`: `LIBRARY_PAGES` goes, `isLibraryPage(view)` is `view.page === 'library'` (the sidebar marks Biblioteca current with it, unchanged), and Library still keeps the pillar in use. `renderMain` becomes a `switch` over `Page` with no fallback, so `PlaceholderPage` and its strings are deleted from `pages/connections.ts`.

No stored format holds a page name (views are not persisted), so nothing else changes.

### D3. The page: `pages/library.ts → LibraryPage` (layer: pages)

- Header: "Library", a one-line subtitle, and a search box (`type=search`, "Search the library").
- Tab row (`role="tablist"`): each visible tab with its count; the Artefactos slot (Resources, Apps) after a thin separator; Sources disabled (`aria-disabled`, not focusable) with a "Coming soon" badge. ←/→ move between enabled tabs.
- On open it loads every kind once, in parallel, each failure counted as zero (one unavailable store must not blank the page): memories, knowledge pages, libraries, skills, workflows, outputs, apps, and `state.instructions`. These are reads the separate pages already made; nothing new leaves the computer.
- Body:
  - **Search** (non-empty query, any tab): results grouped by section with a heading and count, each a row (icon, title, a short detail) that opens its section's tab; "Nothing in the library matches." when none.
  - **All**: a grid of cards, one per visible section (Sources included, disabled, in advanced): icon, label, count, description; an empty section shows its "how to add" text and button. A card opens its tab.
  - **A section**: the kind's existing page component, mounted inside the Biblioteca (`.library-section`, which drops the inner page's own padding and scroll and shrinks its heading). Memories and Pages are `KnowledgePage` with a new `only: 'facts' | 'pages'` option that hides its own Pages/Facts tabs and shows the matching actions (New page for Pages; Delete all and the knowledge switches for Memories). Instructions is a new `instructionsPanel()` in `pages/instructions.ts`: the name, tone and custom text as they are, with "Edit instructions" (the dialog). Skills, File libraries, Workflows, Resources and Apps reuse their pages as they are. When a section is empty the page's own empty state shows; Instructions, Pages and Memories gain or keep one that says how to add one.
- The "add" buttons in the empty states open the same editors as the pages do (new knowledge page, add a fact by focusing its field, new library, Edit instructions, new skill, new workflow); for Resources and Apps the text says to ask for one in a chat.
- `update()` and `dispose()` pass to the mounted section.

### D4. One way in

Every module that opened a knowledge page calls `openLibrary(tab)`: sidebar → `openLibrary()` (All); + menu "Open Knowledge" → `memories`, "Manage libraries" → `files`, "Manage workflows" → `workflows`, "New skill" → `skills`; knowledge pill → `memories`; search-mode results: knowledge → `pages`, library → `files`; Ctrl+K "Library", "Memories", "Skills", "File libraries", "Workflows", "Apps" → their tabs ("Knowledge" becomes "Memories"). `openInstructions` is imported only by `pages/instructions.ts` itself and `pages/library.ts`. A source test pins this (D6).

### D5. Simple and advanced

`visibleTabs` reads `prefs.showAdvanced` (the same switch as Settings and the sidebar); turning it redraws through `changed()`, which already re-renders the main view; the page re-reads it in `update()`. The All grid follows the same tabs.

### D6. Tests

`core/library.test.ts`:
- every kind of the canonical vision (memories, pages, file libraries, instructions, skills, workflows) is a section with a label, an icon and an empty state that names how to add one;
- `visibleTabs`: simple mode with nothing → All and the four basic tabs; simple with skills → adds Skills; advanced → every section with Sources last; Sources is `reserved` (disabled) and never searchable; the tab in use always shows;
- the Artefactos slot is Resources and Apps, together, before Sources;
- `searchLibrary` finds items of several sections from one query, ignores case and accents, needs every word, and `groupBySection` keeps tab order;
- `openLibrary` navigates to the Library view and keeps the pillar.

Source checks (in the same file): no module outside `core/library.ts` writes `page: 'library'`; no module navigates to the removed pages; `KnowledgePage`, `SkillsPage`, `LibrariesPage`, `WorkflowsPage`, `ResourcesPage`, `AppsPage` are constructed only in `pages/library.ts`; `openInstructions` is called only from `pages/instructions.ts` and `pages/library.ts`; `shell/library-tabs.ts` is gone.

`core/pillars.test.ts`: its "Library holds the former Context pages" test is rewritten for one Library page (`isLibraryPage` on `library` with any tab, not on Connections or home); the navigation test opens `library` instead of `knowledge`.

### D7. Strings

New: the tab and card labels not yet in the catalog ("Memories", "File libraries"), the descriptions and empty states, "Search the library", "Nothing in the library matches.", "Coming soon" (exists), "Edit instructions", the instructions panel's texts, Ctrl+K labels. European Portuguese addresses the user as "tu"; "Biblioteca", "Fontes", "Competências" as in the canon.

### Approval and sandboxing

Nothing here runs commands, reads files or lets a model act. The page only calls read commands the separate pages already call; edits go through the existing editors and their existing confirmations.

### Platforms

Webview only; Linux, macOS and Windows alike.

## Risks / Trade-offs

- **Eight reads on open.** Each is a local file read the old pages made one at a time; they run in parallel and the page draws as each arrives. Measured in the app check; if slow, counts could come from one command later.
- **Nested pages.** The kinds' pages keep their own headers inside the Biblioteca (smaller), so their actions stay where users found them; the cost is a second, smaller heading. R2.12 and later changes can fold them into the Biblioteca's header one by one.
- **Hidden tabs in simple mode.** A user with no skills does not see Skills until advanced options are on or they add one from the + menu ("New skill" opens the tab, which then shows because it is in use).
- **Search is by words, not meaning.** It searches what the page loaded (titles, descriptions, fact text, page bodies, document names), not library passages; "search inside documents" stays in the File libraries tab.
