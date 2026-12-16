# Tasks: project-page

## 1. Model and view

- [x] 1.1 `core/project-page.ts`: `ProjectTab`, `PROJECT_TABS`, `DEFAULT_PROJECT_TAB`, `projectView`, `openProject`, `projectChats`, `projectScope`, `projectMemories`, `nextTab`, `isProjectShown` (design D1); `View` gains `project` in `core/state.ts`, `pillarOf` returns Projects for it (D2). Verify: `npm run typecheck`
- [x] 1.2 Tests `core/project-page.test.ts` and `core/pillars.test.ts` (design D10): tab order, default tab, history and Back/Forward over tabs, only the project's chats, memories by scope, keys, source checks. Verify: `node scripts/test-webview.mjs project-page pillars`

## 2. Backend: a fact added in a project

- [x] 2.1 `memory::add_in_project` with tests, and `chat_add_memory(text, project_id)` (design D8); `api.addMemory(text, projectId?)`. Verify: `cargo test -p cortex memory` (filtered)

## 3. The page

- [x] 3.1 `pages/project-settings.ts`: the reduced settings dialog moved out of `shell/projects.ts` (design D6)
- [x] 3.2 `pages/project-home.ts → ProjectHome`: header, editable instructions, tab row with ARIA and keys, panel, `update()`, the `PANELS`/`COUNTS` registry (design D3, D4)
- [x] 3.3 `pages/project-panels.ts`: Chats, Memories, Files, Notebook and Decisions panels (design D5)
- [x] 3.4 Routing and opening: `shell/main.ts` (key and view), `pages/projects.ts` (`newProject` opens the page; rows), `shell/projects.ts` (rows, active mark, delete goes to Projects), `chat/chat-view.ts` (crumb) (design D2, D7)
- [x] 3.5 Styles `webview/styles/app/pages/project-page.css` in `order.txt`, tokens only, focus ring, narrow window (design D9). Verify: `npm run check:tokens`

## 4. Translations

- [x] 4.1 Run `node scripts/ui-strings.mjs`; add the new strings to `src-tauri/i18n/{pt,es,fr,de,ar}.json` (European Portuguese with "tu"); counts through `plural()`. Verify: `npm run check:i18n`

## 5. User journey

- [x] 5.1 `e2e/user-journeys/projects.py` (offline: create opens the page, tabs by click and keyboard, Back over tabs, instructions saved, Chats lists only the project's chats, a project memory, the sidebar row), `run.sh projects`, README row (design D10). Verify: run it, or record why not (ran `e2e/user-journeys/run.sh projects`: 9 of 9 pass)

## 6. Verification in the app

- [x] 6.1 On :99 with a fresh test profile: create a project, edit its instructions, every tab, keyboard, Back/Forward, New chat; screenshots light, dark and a narrow window; the instance stopped by pid (also checked in Portuguese)

## 7. Checks

- [x] 7.1 Run CONTRIBUTING.md "Before you push" (typecheck, lint, build:webview, check:i18n, test, cargo fmt/clippy/test, check-layers, check-statics, measure-plan, generate-commands) and `bash scripts/openspec.sh validate project-page --strict`; all pass
