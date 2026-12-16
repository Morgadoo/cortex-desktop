# Tasks: library-page

## 1. Library model

- [x] 1.1 `core/library.ts`: `LibrarySection`, `LibraryTab`, `LIBRARY_SECTIONS` (label, icon, description, level, empty state), `ARTIFACT_SECTIONS`, `visibleTabs`, `LibraryItem`, `searchLibrary`, `groupBySection`, `countsOf`, `libraryView`, `openLibrary` (design D1)
- [x] 1.2 Tests `core/library.test.ts`: every canonical kind is a section with an empty state; tabs in simple and advanced mode, with content, and for the tab in use; Sources reserved and never searched; the Artefactos slot; search across sections, case and accents, every word; `openLibrary` keeps the pillar (design D6)

## 2. One page, one way in

- [x] 2.1 `core/state.ts` (`Page`, `View.tab`), `core/pillars.ts` (`isLibraryPage`, no `LIBRARY_PAGES`), `shell/main.ts` (view key, `switch` routing), delete `shell/library-tabs.ts` and `PlaceholderPage`; update `core/pillars.test.ts` (design D2)
- [x] 2.2 `pages/knowledge.ts`: `only: 'facts' | 'pages'`; `pages/instructions.ts`: `instructionsPanel()` (design D3)
- [x] 2.3 `pages/library.ts → LibraryPage`: header and search, tabs with counts, Artefactos slot, Sources disabled, All cards with empty states, search results, mounted sections; styles in `webview/styles/app/pages/knowledge-pages.css`, light and dark through existing tokens (design D3, D5)
- [x] 2.4 Callers use `openLibrary(tab)`: sidebar, + menu, transcript pill, search mode, Ctrl+K (design D4)
- [x] 2.5 Source checks in `core/library.test.ts`: `page: 'library'` only in `core/library.ts`; no removed page names; the kinds' pages built only in `pages/library.ts`; `openInstructions` only from `pages/instructions.ts` and `pages/library.ts`; no `shell/library-tabs.ts` (design D6)

## 3. Translations

- [x] 3.1 Run `node scripts/ui-strings.mjs`; add the new strings to `src-tauri/i18n/{pt,es,fr,de,ar}.json` (European Portuguese with "tu"); `npm run check:i18n` passes

## 4. User journeys

- [x] 4.1 `e2e/user-journeys/checklist.py` (navigation step reaches Skills and Apps through the Library's tabs) and `adapt.py` (Memories through the Library) (written, not run: tauri-driver is not installed here)

## 5. Verification in the app

- [x] 5.1 On :99: open the Library from the sidebar, each tab, search across kinds, simple and advanced mode; screenshots light and dark; no owner's memory, skill or library created, edited or deleted (light and dark, simple and advanced; theme and advanced switch restored)

## 6. Checks

- [ ] 6.1 Run CONTRIBUTING.md "Before you push" (typecheck, lint, build:webview, check:i18n, test, cargo fmt/clippy/test, check-layers, check-statics, measure-plan, generate-commands) and `bash scripts/openspec.sh validate library-page --strict`
