# Tasks: home-and-footer-polish

## 1. Footer

- [x] 1.1 New `core/spend.ts` (`monthCost`, `spendLine`) with `core/spend.test.ts`: month boundaries, archived chats count, zero gives no line (design D1)
- [x] 1.2 `shell/footer.ts`: name and spend line, no provider label; footer styles if needed

## 2. Home

- [x] 2.1 `chat/home-view.ts`: the set-up panel with no models (design D2); styles in `webview/styles/app/`
- [x] 2.2 `core/welcome.ts → homeSuggestions(place)`: exactly four; `home-view.ts` draws them, no "Discover more" (design D3); tests in `core/welcome.test.ts`
- [x] 2.3 Test that the sidebar has no Apps entry (Q12, done by R2.6; `core/pillars.test.ts` already asserts it, so no new test)

## 3. Titles in the interface language

- [x] 3.1 `core/i18n.ts → interfaceLanguage()`; `core/api.ts → send` adds `uiLanguage` (design D4)
- [x] 3.2 `TurnRequest.ui_language`; `name_unless`/`name_conversation` take it; `title_language()` and the prompt, with Rust tests

## 4. Translations

- [x] 4.1 Run `node scripts/ui-strings.mjs`; translate new strings in `src-tauri/i18n/{pt,es,fr,de,ar}.json`; drop catalog keys no longer used from the translations; `npm run check:i18n` passes

## 5. Screenshots

- [x] 5.1 `scripts/screenshot-pages.mjs`: views follow the pillar navigation (design D5)
- [x] 5.2 `docs/screenshots/{sources-panel,agent-page}.png` retaken and `home.png` replacing `app-panel.png` (README updated), from a fresh test HOME with sample content; no private data (design D5)

## 6. Verification in the app

- [x] 6.1 On :99 with a fresh test HOME: the no-model panel and its two buttons; after a provider, four suggestions; footer with the name and no spend, then with spend after a priced chat; a chat's title in Portuguese with the interface in Portuguese for an English message (done on Linux, Portuguese then English, light and dark: the panel showed, "Configurar um modelo" opened the welcome at step 2; with the gateway set up in the test profile the home showed four suggestions; the footer showed only the name, and still no spend line after three chats, since the gateway's models have no price, so the spend line is covered by `core/spend.test.ts` only; "How do I boil an egg?" was titled "Como cozer um ovo"; no artifact was created: the store stays locked without a keychain)

## 7. Checks

- [x] 7.1 Run the checks in CONTRIBUTING.md "Before you push", `LC_ALL=C bash scripts/generate-types.sh --check` and `bash scripts/openspec.sh validate home-and-footer-polish --strict`; all pass
