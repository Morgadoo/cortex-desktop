# Tasks: library-project-scope

## 1. Model and view

- [x] 1.1 `core/library.ts`: `LibraryScope`, `PROJECT_SCOPED`, `hasProjectScope`, `unscoped` sentences, `LibraryItem.project`, `scopeItems`, `memoryProject`, `artifactProject`, `libraryScope`, `rememberedScope`, scoped `libraryKey`/`libraryView`/`openLibrary` (design D1); `View` gains `scope`, `shell/main.ts` keys and builds it (D2). Verify: `npm run typecheck`
- [x] 1.2 Tests in `core/library.test.ts` (design D7). Verify: `node scripts/test-webview.mjs library`

## 2. The page

- [x] 2.1 `pages/library.ts`: the scope control, scoped items, counts, search, All's cards and sections (design D3, D4)
- [x] 2.2 The kinds in a project scope: `pages/knowledge.ts`, `pages/libraries.ts`, `pages/instructions.ts`, `canvas/gallery.ts` (design D4)
- [x] 2.3 "View in Library" on the project page (design D5)
- [x] 2.4 Styles in `knowledge-pages.css`, tokens only (design D6). Verify: `npm run check:tokens`

## 3. Translations

- [x] 3.1 Run `node scripts/ui-strings.mjs`; add the new strings to `src-tauri/i18n/{pt,es,fr,de,ar}.json` (European Portuguese with "tu"). Verify: `npm run check:i18n`

## 4. User journey and app check

- [x] 4.1 Steps in `e2e/user-journeys/projects.py` (design D7). Verify: run it, or record why not (ran `e2e/user-journeys/run.sh projects`: 13 of 13 pass)
- [x] 4.2 On :99 with a fresh test profile: the control, each tab in a project scope, Everything, the choice after a reload, "View in Library"; screenshots; the instance stopped by pid (also in Portuguese and the dark theme, and the scope kept after a restart)

## 5. Checks

- [ ] 5.1 Run CONTRIBUTING.md "Before you push" and `bash scripts/openspec.sh validate library-project-scope --strict`; all pass
