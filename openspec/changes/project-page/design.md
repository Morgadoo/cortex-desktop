# Design: project-page

## Context

See proposal.md for why. Current behaviour, `master` at `28873b5e`:

- `core/state.ts → View` has no project view. A project "opens" as `{ kind: 'home', projectId }`, the new-chat view (`chat/home-view.ts`, "New chat in <name>"), from `shell/projects.ts → renderProjects` (sidebar rows), `pages/projects.ts → ProjectsPage` (rows) and `chat/chat-view.ts` (the project crumb).
- `pages/projects.ts → newProject()` asks for a name, saves, and stays where it was.
- `shell/projects.ts → editProject()` is the "Project settings" dialog: name, icon, tone, instructions, the project's file library (`chat_project_library`, which creates the library on first call, then `chat_add_documents`) and "Use other chats as context" (`shareChats`).
- Memories carry `scope: "project:<id>"` when the `remember` tool saves a fact in a project chat (`turn/builtins/recall.rs`); `chat_add_memory` (the Library's add field) always saves a global fact.
- `shell/main.ts → viewKey` keys a view; a new key builds a new view, the same key calls `update()`.
- R2.6 `shell/navigation`: a page that belongs to a pillar selects it (`core/pillars.ts → pillarOf`); `back()`/`forward()` in `core/state.ts` walk `state.history`/`state.future`, recorded by `navigate`.
- R2.10 Library (`pages/library.ts`): the pattern this change follows for a tab row (`role=tablist`, roving `tabindex`, ←/→/Home/End move the focus, Enter or Space opens), with the tab in the view so Back and Forward walk tabs.

## Goals / Non-Goals

**Goals:** a page per project with the canon's five tabs, the instructions in sight and editable, a New chat button; it opens when a project is created; Chats and Memories work now; Notebook and Decisions are honest about being empty; the tab set is easy for R4.3, R4.4 and R4.6 to fill; keyboard and screen readers work; tests pin the rules.

**Non-Goals:** see proposal, Out of scope.

## Decisions

### D1. A pure model: `core/project-page.ts` (layer: core, no DOM)

- `type ProjectTab = 'notebook' | 'decisions' | 'files' | 'chats' | 'memories'`.
- `PROJECT_TABS: readonly ProjectTabDef[]` in the canon's order, each `{ id, label, icon }`. The order is the canon's; the page draws whatever this list holds.
- `DEFAULT_PROJECT_TAB = 'chats'`: the first tab with content today. R4.3 changes it to `notebook` when the notebook exists (one line).
- `projectView(id, tab?)` → `{ kind: 'project', id, tab }`, and `openProject(id, tab?)` = `navigate(projectView(id, tab))`: the one way every module opens a project.
- `projectChats(conversations, id)`: the project's chats that are not archived, newest first (by `updatedAt`).
- `projectScope(id)` → `project:<id>` and `projectMemories(items, id)`: the facts whose scope is that project, newest first.
- `nextTab(key, at, count)`: the index ←/→ (wrapping), Home and End move the focus to, or `null` for any other key.
- `isProjectShown(view, id)`: the project's page, or a new chat in it, is on screen (the sidebar marks the row).

Why a module of its own: these are the rules the tests pin (tab order, which chats and facts belong to a project, keys, the view), and none needs a window. It imports `navigate` from `core/state.ts`, which imports only its types back (`import type` is erased, so no cycle), as `core/library.ts` does.

### D2. The view

`View` gains `{ kind: 'project'; id: string; tab?: ProjectTab }`. `shell/main.ts`:
- `viewKey` is `project:<id>` without the tab, so switching tabs calls the page's `update()`, which swaps only the tab panel: the header and an instructions edit in progress stay.
- `renderMain` builds `new ProjectHome(id)`.

`core/pillars.ts → pillarOf` returns `projects` for it. Switching tabs calls `openProject(id, tab)`, which records history, so Back and Forward walk tabs (as in the Library). Views are not stored, so no format changes.

### D3. The page: `pages/project-home.ts → ProjectHome` (layer: pages)

```
┌ 📁 Lisbon trip                              [⚙ Project settings] [+ New chat] ┐
│ INSTRUCTIONS                                                         [Edit]   │
│ We are planning a week in Lisbon in May, two adults, mid budget…              │
├ [Notebook] [Decisions] [Files 2] [Chats 3] [Memories 1] ──────────────────────┤
│ (the selected tab's panel)                                                    │
└───────────────────────────────────────────────────────────────────────────────┘
```

- **Header**: the icon (or the folder icon), the name as `h1`, "Project settings" (an icon button, the dialog of D6) and "New chat" (primary): `navigate({ kind: 'home', projectId })` and focus the composer, as `shell/nav.ts → newChat` does.
- **Instructions** (`section`, labelled by its heading): the text as plain text (`textContent`, `white-space: pre-wrap`), at most about six lines with its own scroll; "Edit" turns it into a textarea with Save and Cancel (Ctrl+Enter saves, Escape cancels). Save calls `api.saveProject({ ...project, instructions })`, sets `state.projects` and `changed()`. With no instructions: a muted line saying what they are for and an "Add instructions" button that opens the editor.
- **Tabs**: `role=tablist` labelled "Project sections"; each tab a `button role=tab` with `id`, `aria-selected`, `aria-controls` and roving `tabindex` (0 on the selected one); a count after the label where the panel reports one. ←/→/Home/End move the focus (`nextTab`); Enter or Space (the button's own click) opens the tab. Manual activation, as the Library's tabs: each opening records history, so moving the focus must not.
- **Panel**: one `div role=tabpanel`, `aria-labelledby` the selected tab, `tabindex=0`.
- **`update()`**: if the project is gone (deleted elsewhere), the page shows an empty state with a button to the Projects page; otherwise it redraws the header when the name, icon or instructions changed (not while editing), redraws the tab row when the selected tab or a count changed, and when the tab changed disposes of the old panel and builds the new one; otherwise passes `update()` to the panel.
- Focus: after a tab is opened from the keyboard the focus stays on that tab (the row is redrawn, so the page focuses the new selected tab when the focus was in the row).

### D4. The tab registry: how later packages fill a tab

`pages/project-home.ts` holds one table:

```ts
const PANELS: Record<ProjectTab, (ctx: PanelContext) => ProjectPanel> = {
  notebook: notebookPanel, decisions: decisionsPanel, files: filesPanel, chats: chatsPanel, memories: memoriesPanel,
};
```

- `ProjectPanel = { el: HTMLElement; update?(): void; dispose?(): void }`.
- `PanelContext = { projectId; project(): Project | undefined; setCount(tab, n | null); newChat(): void }`. A panel reports its count with `setCount` (the tab shows it); `null` hides it.
- Counts that the tab row shows before the panel is opened are loaded by the page once, on open, through `COUNTS: Partial<Record<ProjectTab, (ctx) => Promise<number> | number>>` (Chats from `state`, Memories from `api.memories()`, Files from the project's library when it has one; a failure counts as none).
- **To fill a tab** (R4.3 Notebook, R4.4 Decisions, R4.6 Files): write the panel in its own module under `pages/` (for example `pages/project-notebook.ts`) exporting a `(ctx) => ProjectPanel`, put it in `PANELS` (and, if it has a count, in `COUNTS`). To add a tab: add it to `ProjectTab` and `PROJECT_TABS` in `core/project-page.ts`; TypeScript then requires its entry in `PANELS`. The tab row, keys, ARIA, history and counts need no change. The test in `core/project-page.test.ts` pins the canon's order and asks every tab to have a label and icon.

The panels of this change live in `pages/project-panels.ts`.

### D5. The panels now (`pages/project-panels.ts`, layer: pages)

- **Chats**: `projectChats` as rows (`button`): title, preview (one line, muted), `daysAgo(updatedAt)`, an unread dot; one opens the chat. Empty: `emptyState('chat', 'No chats yet', …, New chat)`. Count: the number of rows. It redraws on `update()` only when the list it drew from changed (ids, titles, times, unread).
- **Memories**: loads `api.memories()`; lists `projectMemories` with the same row as the Library's Memories (`memory-row`: who saved it, the text, edit in place, delete), an add field that calls `api.addMemory(text, projectId)`. When memory is off (`enabled: false`) a note says chats do not use these facts and offers "Open Library → Memories" (`openLibrary('memories')`). Empty: says the assistant saves facts here as the user chats in the project, and that the user can add one above. Count: the project's facts.
- **Files**: the project's library documents (only read when `project.libraryId` is set, so viewing never creates a library) and "Add files" (which, like the dialog did, gets or creates the library with `chat_project_library`, then `chat_add_documents`). Empty: says files added here are read by every chat in the project. R4.6 replaces this panel with "Artefactos" and "Ficheiros de referência".
- **Notebook**: `emptyState('book', 'No notebook yet', 'This project does not have a notebook yet. Write what every chat should know in the instructions above.')`.
- **Decisions**: `emptyState('check', 'No decisions recorded', "Cortex does not keep a list of this project's decisions yet. Write the ones every chat must follow in the instructions above.")`.

Both empty states only state what is true today and point to what works now (the instructions); neither says "coming soon".

### D6. The settings dialog (`pages/project-settings.ts`, layer: pages)

`editProject` moves out of `shell/projects.ts` (so `pages/project-home.ts` can open it without a pages → shell import) as `projectSettings(id)`, keeping name, icon, tone and "Use other chats as context". Instructions and files leave it: they are on the page. The sidebar row's menu keeps "Project settings" and opens the same dialog.

### D7. Opening and creating

- `pages/projects.ts → newProject()`: after saving, `openProject(id)`. The sidebar's `+` and the Projects page's button both call it.
- The sidebar's project rows, the Projects page's rows and `chat/chat-view.ts`'s project crumb call `openProject(id)`. The sidebar row is marked active with `isProjectShown`. The composer's "Start this chat in" project picker keeps opening a new chat in the project (that is what it is for).
- Deleting a project from the sidebar menu while its page (or a new chat in it) is shown goes to the Projects page.

### D8. Backend: a fact added in a project (`grounding/memory.rs`, `commands/knowledge_commands.rs`)

`memory::add_in_project(memories, text, project: Option<&str>)` adds a user fact scoped to `project:<id>` (global when `None`), through `add_filed`, so the duplicate, length and size rules are the same. `chat_add_memory(text, project_id: Option<String>)` calls it; the Library's add field sends no `projectId` and is unchanged. No new command, so `generate-commands.py` output is unchanged. The fact never leaves the computer; nothing is sent anywhere.

### D9. Styles

A new `webview/styles/app/pages/project-page.css`, added to `order.txt` after `pages/knowledge-pages.css`. Tokens only (`check:tokens`): `--border`, `--bg-elevated`, `--bg-active`, `--text-*`, `--radius-*`, `--fs-*`, `--focus-ring`. Tabs reuse `.tab` and `.tab-count`; the focus ring is `.project-tabs .tab:focus-visible { box-shadow: var(--focus-ring) }`. The header wraps under 720 px: the buttons go under the name, the tab row scrolls sideways rather than wrapping into two lines.

### D10. Tests

- `core/project-page.test.ts`: the five tabs in the canon's order with labels and icons; the default tab; `projectView`/`openProject` record history and select Projects, and Back/Forward walk tabs; `projectChats` keeps only the project's unarchived chats, newest first; `projectMemories`/`projectScope`; `nextTab` for ←/→ (wrapping), Home, End and other keys; `isProjectShown`; a source check that no module but `core/project-page.ts` builds `kind: 'project'` views, that only the router builds the page, and that the sidebar, the Projects page (rows and `newProject`) and a chat's crumb open a project with `openProject`.
- `core/pillars.test.ts`: the project view belongs to Projects.
- Rust `grounding/memory.rs`: `add_in_project` scopes the fact; `None` (or an empty id) is global. The short `memory::add`, now used only by tests, becomes `#[cfg(test)]`; `recall.rs` builds its scope with the same `project_scope`.
- User journey `e2e/user-journeys/projects.py` (offline, no model; run by `run.sh projects`): creating a project opens its page with the five tabs; ←/→ then Enter switches tabs, and a click does too; Back returns to the previous tab; editing the instructions saves them (read back with `chat_list_projects`) and they show after a reload; the Chats tab of a seeded project lists only its own chats (the profile is seeded with conversations in two projects and one outside); a memory added on the page is scoped to the project; the sidebar row opens the page.

### D11. Approval and sandboxing

Nothing runs commands, reads files the user did not choose, or lets a model act. "Add files" opens the system file picker as before.

## Risks / Trade-offs

- **pt "Chats"**: the existing translation of "Chats" in European Portuguese is "Conversas", used across the app; the tab reuses it rather than adding a second string for the same word. The canon writes the tab as "Chats"; changing the app-wide word is a separate decision.
- **Files before R4.6**: the Files tab shows the project's reference files (what the dialog had), so moving them out of the dialog loses nothing; R4.6 adds artifacts beside them.
- **History per tab** makes Back step through tabs first; this matches the Library and lets Back undo a tab switch.
