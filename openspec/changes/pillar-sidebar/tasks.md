# Tasks: pillar-sidebar

## 1. Navigation model

- [x] 1.1 `core/pillars.ts`: `Pillar`, `PILLARS`, `codeVisible`, `navEntries`, `pillarOf`, `pillarView`, `LIBRARY_PAGES`, `isLibraryPage` (design D1)
- [x] 1.2 Tests `core/pillars.test.ts`: entries per condition (fresh install, advanced, programmer, a Code session, current pillar Code), `pillarOf` for each view kind, `pillarView` round-trips through `pillarOf`, and a source check that no module reads `state.mode` or `contextOpen` and the sidebar has no `mode-switch` or `subnav`

## 2. State follows the view

- [x] 2.1 `core/state.ts`: `pillar` replaces `mode` and `contextOpen`; `navigate`/`back`/`forward` set it through `pillarOf`; home view gets `code?` (design D2)
- [x] 2.2 `home-view.ts`, `send.ts`, `composer/menus.ts`, `main.ts` (view key, links) read `view.code`; drop `state.mode = 'agents'` in `conversation-menu.ts`, `composer/menus.ts`, `search.ts`
- [x] 2.3 Tests in `core/pillars.test.ts`: navigating to a Code chat selects Code, to Connections keeps the pillar, back restores it

## 3. Sidebar, pages and keys

- [x] 3.1 `shell/nav.ts → openPillar`; `shell/sidebar.ts`: navigation, per-pillar list, hubs, folded icons, `aria-current` (design D3)
- [x] 3.2 `shell/chat-list.ts` takes the list kind; `shell/projects.ts` and new `pages/projects.ts` (design D5); route `projects` in `main.ts`
- [x] 3.3 `shell/library-tabs.ts` above Library pages (design D4)
- [x] 3.4 Keys: ↑/↓/Home/End in the navigation; `core/shortcuts.ts` pillar actions on Mod+Shift+1…4; Ctrl+K pillar actions and the advanced switch (design D6)
- [x] 3.5 `webview/styles/app/shell/sidebar.css`: remove the mode switch and subnav rules, style the hubs, the folded icons and the Library tabs; light and dark through existing tokens

## 4. Translations

- [x] 4.1 Run `node scripts/ui-strings.mjs`; add the new strings to `src-tauri/i18n/{pt,es,fr,de,ar}.json` (European Portuguese with "tu"; "Chat" and "Novo chat"); `npm run check:i18n` passes

## 5. User journeys

- [x] 5.1 `e2e/user-journeys/checklist.py`: a navigation step through the pillars and hubs; `adapt.py` reaches Knowledge through Library and Agents through its pillar; README updated (written, not run: tauri-driver is not installed here)

## 6. Verification in the app

- [x] 6.1 On :99: each pillar and hub; with an empty test HOME, the fresh-install sidebar has no Code; in the owner's profile, Code appears with advanced on; keys; screenshots light and dark; settings put back (done on Linux in Portuguese: fresh profile shows Chat, Projetos, Agentes and Biblioteca, Ligações, Definições, no Código; Ctrl+Shift+3 opens Código and shows its entry while there; ↑ from Ligações and Enter keep the focus on the chosen entry; Library tabs reach Skills; folded icons. The owner's profile already has Code sessions, so Código shows with advanced off and on; a Code chat opened from Ctrl+K selects Código; advanced and the System theme put back)

## 7. Checks

- [x] 7.1 Run the checks in CONTRIBUTING.md "Before you push" (`npm run typecheck && npm run lint && npm run build:webview && npm run check:i18n && npm test`; in `src-tauri` `cargo fmt --all --check`, `cargo clippy --workspace --features cortex/test-utils --all-targets -- -D warnings`, `cargo test --workspace --features cortex/test-utils`; `python3 scripts/check-layers.py`, `check-statics.py`, `measure-plan.py --check`, `generate-commands.py --check`), `LC_ALL=C bash scripts/generate-types.sh --check` and `bash scripts/openspec.sh validate pillar-sidebar --strict`; all pass
