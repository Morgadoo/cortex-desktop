# Proposal: library-project-scope

## Why

Roadmap phase **R4 (Projetos)**, package R4.8. Source: report 04 L3 ("Conhecimento unificado": one page with filters and the scope "tudo / este projeto"); report 04 §6.4 puts the Library itself in R2 (done in R2.10) and the "this project" scope in R4. Row R4.8 of `docs/plano-de-implementacao.md`: "O filtro mostra só o que é do projeto".

Since R4.1 a project has a page and its own knowledge: facts scoped to it (`project:<id>`), a file library (`Project.libraryId`), instructions, and the artifacts made in its chats. The Library shows all of it mixed with everything else, and there is no way to see one project's knowledge in one place beside the Library's search and counts.

## What Changes

- **A scope control on the Library page**: "Everything" or one project, picked from the user's projects. It shows only when the user has a project (or a project scope is in use).
- **With a project picked**, each tab shows only that project's items:
  - **Memories**: the facts that apply only in that project; a fact added there is scoped to it.
  - **File libraries**: the project's library, or, when it has none, a way to add files on the project page.
  - **Instructions**: the project's instructions, with a way to edit them on the project page.
  - **Artifacts**: the artifacts made in the project or in its chats.
  - **Pages, Skills and Workflows** have no project scope: their tab and their card in All say so in a whole sentence and offer to show everything. Nothing is hidden silently.
  - Counts and search follow the scope.
- **The choice is remembered** (a per-device preference), so the Library opens with the last scope the user picked; a remembered project that no longer exists reads as Everything.
- **"View in Library"** on the project page opens the Library with that project's scope.
- Back and Forward walk scope changes as they walk tabs.
- New strings in five languages (European Portuguese with "tu"); styles on tokens only.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `shell/library`: adds the scope "Everything / a project", what each kind shows in a project scope, that the choice is remembered, and the way in from a project page.

## Impact

- Webview: `core/library.ts` (scope, which kinds have a project scope, scoped items, view and key) and its tests; `core/state.ts` (`View` gains `scope`); `pages/library.ts` (the control, scoped counts, search and sections); `pages/knowledge.ts` (Memories for one project); `pages/libraries.ts` (one library only); `pages/instructions.ts` (a project's instructions); `canvas/gallery.ts` (one project's artifacts); `pages/project-home.ts` ("View in Library"); `shell/main.ts` (key and view); styles in `webview/styles/app/pages/knowledge-pages.css`.
- `e2e/user-journeys/projects.py`: steps for the scope.
- `src-tauri/i18n/{pt,es,fr,de,ar}.json` and `catalog.json`.
- Rust: `chat_create_from_template` and `chat_import_office` take an optional project, so a template or an import made in a project scope belongs to it (`toolkit/canvas/versions.rs`, `toolkit/office_import.rs`, tested). No stored format change (the artifact origin already has `projectId`), no network call. Linux, macOS and Windows alike.

## Out of scope

- Giving pages, skills or workflows a project scope (they stay global; a later change may add one).
- Merging the Library's tabs into one filtered list (report 04 L3's further idea): the tabs stay as R2.10 made them.
- The project page's own tabs: they keep showing the project's chats, memories and files as R4.1 made them.
- No data or settings migration (project rule).
