# Tasks: all-models-list

## 1. The folded list (pure)

- [x] 1.1 Add `webview/pages/app/core/model-list.ts` (`versionOf`, `readableName`, `modelGroups`) as in design D1–D5
- [x] 1.2 Add `webview/pages/app/core/model-list.test.ts`: duplicates listed once; dated (`-2025-04-14`, `-20250514`, `-2512`) and `-latest` ids folded under the base with the undated/newest first; non-dates (`-4-5`, `-0-8`, `-8b`) not folded; readable names (`claude-sonnet-5-5` → "Claude Sonnet 5.5", `gpt-5-mini` → "GPT-5 mini", catalogue names without "(latest)"); the active model's group and row first, an active older version opens its row; search over ids opens the row; the same id in two providers stays two rows; profiles skipped

## 2. The picker

- [x] 2.1 `renderAll` in `chat/composer/pickers.ts` draws `modelGroups(...)`: primary row with tooltip id, "Other versions (n)" expander with `aria-expanded`, version rows, check on the active model, reposition on open
- [x] 2.2 Styles for the expander and version rows in `webview/styles/app/ui/menus-dialogs.css` (light and dark through existing tokens)

## 3. Translations

- [x] 3.1 Run `node scripts/ui-strings.mjs`; add the new strings to `src-tauri/i18n/{pt,es,fr,de,ar}.json` (European Portuguese with "tu"); verify `npm run check:i18n`

## 4. Verification in the app

- [x] 4.1 On :99 with advanced options on, open "See all models": screenshots in light and dark, with an expander open; put the advanced switch and theme back as they were (done on Linux with the owner's gateway: the model in use, Claude Sonnet 5.5, first; GPT-4.1 and GPT-4o folded with "Outras versões (1)/(2)"; searching `2024-08` leaves GPT-4o with its versions open; the version rows needed two-class selectors because `t3-code-control.css` sets `.menu-item` padding after `menus-dialogs.css`; advanced switch off and theme Sistema again)

## 5. Checks

- [ ] 5.1 Run the checks in CONTRIBUTING.md "Before you push" (`npm run typecheck && npm run lint && npm run build:webview && npm run check:i18n && npm test`; in `src-tauri` `cargo fmt --all --check`, `cargo clippy --workspace --features cortex/test-utils --all-targets -- -D warnings`, `cargo test --workspace --features cortex/test-utils`; `python3 scripts/check-layers.py`, `check-statics.py`, `measure-plan.py --check`, `generate-commands.py --check`) and `bash scripts/openspec.sh validate all-models-list --strict`; all pass
