# Tasks: i18n-whole-sentences

## 1. Plural forms and whole sentences in the core

- [x] 1.1 `core/plural.ts`: `plural(n, forms, ...args)`, `parsePlural(value)`, `pluralBranch(lang, n, parsed)` (design D1, D2)
- [x] 1.2 `core/i18n.ts`: plural values in `load()`/`translate()` by the page's language; exact `one` keys resolved for 1; `sentence(template, ...nodes)` (design D2, D3)
- [x] 1.3 `core/clock.ts`: whole greetings, `daysAgo()` (design D5)
- [x] 1.4 Rust `keeps_placeholders` understands a plural expression (design D2)
- [x] 1.5 Tests: `core/plural.test.ts` (pt, en, ar at 0, 1, 2, 5, 11, 100), `core/i18n.test.ts` (plural values, `sentence()`, "Version 2 of 3" with pt), `core/clock.test.ts`, Rust placeholder test

## 2. The rule in check-i18n

- [x] 2.1 `scripts/i18n-source.mjs`: the scanner moved from `ui-strings.mjs` (catalog unchanged) and `concatenations(src)` with the five rules and `i18n-ok` (design D6)
- [x] 2.2 `scripts/check-i18n.mjs`: run the rule over the interface's source; check plural pairs and expressions in pt, es, fr, de, ar
- [x] 2.3 Test `core/i18n-rule.test.ts`: a sample of each rule flagged, whole sentences and `plural()` pass, `i18n-ok` needs a reason

## 3. Fix what the rule finds

- [x] 3.1 The activity line ("2 searches · 1 page") as phrases from `plural()`, one element each; the tool run labels and "N results" by `plural()` (design D4)
- [x] 3.2 The home greeting and "Ready for a session in {0}?" (`sentence()`); the `+` menu's recent files by `daysAgo()`
- [x] 3.3 The other findings in chat, canvas, pages and settings rewritten as whole sentences or `plural()`; English sent to models marked `i18n-ok`; in `shell/` only string fixes
- [x] 3.4 `npm run check:i18n` passes with no finding left

## 4. Translations

- [x] 4.1 Run `node scripts/ui-strings.mjs`; add new and changed sentences to `src-tauri/i18n/{pt,es,fr,de,ar}.json` (European Portuguese with "tu"), plural pairs as plural expressions with each language's forms; drop keys no longer in the catalog

## 5. Verification in the app

- [x] 5.1 On :99 in Portuguese: an answer with one tool and one with several shows correct singular and plural in its activity line; Settings → Arabic shows a plural form, then back to Portuguese; screenshots (done on Linux with claude-sonnet-5-5: "1 pesquisa · 1 página", "3 pesquisas", "Pesquisou na Web · 3 consultas"; in Arabic "عملية بحث واحدة · صفحة واحدة" and "3 عمليات بحث"; language put back to Automático, test chat deleted. Found and fixed: a search's "6 results" inside the expanded step stayed in English, now marked `app-text`)

## 6. Checks

- [x] 6.1 Run the checks in CONTRIBUTING.md "Before you push" (`npm run typecheck && npm run lint && npm run build:webview && npm run check:i18n && npm test`; in `src-tauri` `cargo fmt --all --check`, `cargo clippy --workspace --features cortex/test-utils --all-targets -- -D warnings`, `cargo test --workspace --features cortex/test-utils`; `python3 scripts/check-layers.py`, `check-statics.py`, `measure-plan.py --check`, `generate-commands.py --check`), `LC_ALL=C bash scripts/generate-types.sh --check` and `bash scripts/openspec.sh validate i18n-whole-sentences --strict`; all pass
