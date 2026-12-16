# Design: library-project-scope

## Context

See proposal.md for why. Current behaviour, `master` at `2823871f`:

- `core/library.ts` (layer: core) holds the Library's sections, which tabs show, search, `libraryKey(tab)`, `libraryView(tab)` and `openLibrary(tab)`, the one way in. `pages/library.ts → LibraryPage` (layer: pages) draws the tabs, All's cards and the search, and mounts each kind's page: `KnowledgePage('facts' | 'pages')`, `LibrariesPage`, `instructionsPanel`, `SkillsPage`, `WorkflowsPage`, `GalleryPage`.
- What belongs to a project today: a fact whose `scope` is `project:<id>` (`core/project-page.ts → projectScope`); the library `Project.libraryId`; `Project.instructions`; an artifact whose `projectId` is the project or whose chat is in it (`GalleryItem.projectId`, `chatId`). Knowledge pages, skills and workflows have no project field.
- `core/prefs.ts` keeps per-device preferences in local storage.

## Goals / Non-Goals

**Goals:** a scope control on the Library; each kind shows the project's items or says plainly that it has no project scope; counts and search follow; the choice is remembered; the project page links to the Library in its scope; tests pin the rules.

**Non-Goals:** see proposal, Out of scope.

## Decisions

### D1. The scope in the model (`core/library.ts`, layer: core)

- `type LibraryScope = 'all' | string` (a project id).
- `PROJECT_SCOPED: readonly LibrarySection[] = ['memories', 'files', 'instructions', 'artifacts']` and `hasProjectScope(section)`. Each `SectionDef` gains `unscoped: string | null`: the whole sentence a kind without a project scope shows ("Pages are not kept per project: every chat can use them."), `null` for the scoped kinds. A test asks that exactly the kinds outside `PROJECT_SCOPED` have one (Sources is reserved and never shows it).
- `LibraryItem` gains `project?: string | null`: the project it belongs to, when it has one. `scopeItems(items, scope)`: `all` keeps everything; a project keeps the items of scoped kinds whose `project` is that id.
- `memoryProject(scope)` reads `project:<id>`; `artifactProject(item, chats)` is `item.projectId`, else the project of its chat.
- `libraryScope = textPref('cortex.libraryScope')`; `rememberedScope(projects)` is the stored id when that project still exists, else `all`.
- `libraryKey(tab, scope)` = `page:library:<tab>` for `all` and `page:library:<tab>:<id>` for a project, so a scope change builds the page afresh, as a tab change does.
- `libraryView(tab, scope)` leaves `scope` out for `all` (the view R2.10 made is unchanged) and sets it for a project. `openLibrary(tab, scope?)`: with a scope, stores it (the user's choice) and opens it; without one, opens at `rememberedScope(state.projects)`. So every existing way into the Library keeps the remembered scope without a change.

Only an explicit choice writes the preference (the control, "View in Library"): a fallback to `all` because projects have not loaded never overwrites it.

### D2. The view

`View`'s `page` variant gains `scope?: string` (read by the Library only). `shell/main.ts` keys it with `libraryKey(tab, scope)` and builds `new LibraryPage(tab, scope ?? 'all')`. Views are not stored.

### D3. The control (`pages/library.ts`)

Beside the search in the page header: a group labelled "Scope" with a button **Everything** (`aria-pressed`) and a `select` labelled "Project" whose first option is "A project…" and then every project by name. Choosing a project calls `openLibrary(tab, id)`; Everything calls `openLibrary(tab, 'all')`. The selected half carries `.active`. The group is drawn only when the user has a project or the scope is a project (simple by default: a user with no project sees the Library as before). When the page's project is deleted while shown, `update()` replaces the view with `all` without recording it.

### D4. Each kind in a project scope

`LibraryPage.mount(section)` passes the scope on:
- **Memories**: `new KnowledgePage('facts', project)` lists only `projectMemories`; its add field calls `api.addMemory(text, project)`; the knowledge switches and "Delete all" (which act on every fact) are left out, and the header says these facts apply only in the project.
- **File libraries**: with `project.libraryId`, `new LibrariesPage(libraryId)` shows that library only, without "New library"; without one, an empty state ("This project has no files yet") with "Add files on the project page" (`openProject(id, 'files')`), so viewing never creates a library.
- **Instructions**: `projectInstructionsPanel(project)` in `pages/instructions.ts`: the text (plain text) and "Edit on the project page" (`openProject(id)`); none: an empty state with the same button.
- **Artifacts**: `new GalleryPage(changed, project)` keeps the items whose `artifactProject` is the project, at load, so everything the gallery derives from its items (the Type select and its counts, the Origin filter, the count line, the miniatures) follows the scope; its "Create something new" row (gallery-previews) starts the new chat in the project (`newChatFor(starter, mode, projectId)`), and its "From a template" and "Import a file" tiles (R4.7) make the artifact in the project: `chat_create_from_template` and `chat_import_office` take an optional `projectId`, which becomes the artifact's `origin.projectId` (`toolkit/canvas/versions.rs → Owner`, layer: chat toolkit: none, a chat, or a project; a chat wins when both are named; an unknown project is refused rather than filed where no one can open it).
- **Pages, Skills, Workflows**: `emptyState` with the kind's `unscoped` sentence and **Show everything** (`openLibrary(tab, 'all')`).

All's cards: a scoped kind shows the project's count and, when empty, its own empty body; a kind without project scope shows its `unscoped` sentence instead of a count. Tabs of unscoped kinds show no count in a project scope. Which tabs show in simple mode is decided on the counts of everything, so switching scope does not make tabs appear or vanish.

`loadItems(scope)` tags each item with its project (facts by scope, libraries by the project whose `libraryId` they are, artifacts by `artifactProject`) and, in a project scope, adds the project's instructions as the Instructions item in place of the user's own. Counts and search use `scopeItems(items, scope)`.

### D5. "View in Library" (`pages/project-home.ts`)

An icon button in the header beside Project settings, titled "View in Library", calls `openLibrary('all', id)`.

### D6. Styles

`.library-scope` in `webview/styles/app/pages/knowledge-pages.css`: a segmented pair (button and select) on tokens only (`--border`, `--bg-active`, `--radius-*`, `--fs-*`, `--focus-ring`); it wraps under the search on a narrow window.

### D7. Tests

- `core/library.test.ts`: `PROJECT_SCOPED` and the `unscoped` sentences; `scopeItems` keeps only the project's items of scoped kinds, and `all` keeps everything; `artifactProject`; `rememberedScope` (stored, gone, unset); `openLibrary(tab, id)` stores the scope and sets it in the view, `openLibrary(tab)` reopens the remembered scope, `all` leaves the view as before; `libraryKey` differs by scope; a source check that the project page opens the Library with its id.
- User journey `e2e/user-journeys/projects.py`: "View in Library" opens the Library scoped to the project; Memories lists only the project's fact; Everything lists both; the scope is remembered after a reload; Pages says it is not kept per project.

### D8. Approval and sandboxing

Nothing runs commands, reads files, or lets a model act. The preference stays in local storage on the device.

## Risks / Trade-offs

- **Project libraries in Everything**: Everything shows every library, the project's ones included, as today; a project scope narrows, it never moves anything.
- **The project's instructions are read-only here**: editing stays on the project page, the one editor for them (R4.1), so there are not two editors to keep in step.
