# Tasks: code-entry-visibility

## 1. The rule

- [x] 1.1 `core/pillars.ts`: document the three ways on `NavConditions`/`codeVisible`; add `codeSessionCount(chats)` and `palettePillars(conditions, current)` (design D1, D3)
- [x] 1.2 `shell/nav.ts → navConditions()`; `shell/sidebar.ts` uses it (design D2)
- [x] 1.3 Tests in `core/pillars.test.ts`: each of the three conditions alone shows Code; none hides it; archived Code sessions count; the palette offers Code exactly when the sidebar shows it, and while Code is in use

## 2. Ctrl+K

- [x] 2.1 `shell/search.ts`: the pillar actions come from `palettePillars(navConditions(), state.pillar)` (design D3)

## 3. "I'm a programmer" in Settings

- [x] 3.1 `src-tauri/src/settings/schema.rs`: setting `i-m-a-programmer` in Profile, advanced, switch off by default; regenerate `core/generated/settings.ts` (`LC_ALL=C bash scripts/generate-types.sh`)
- [x] 3.2 `settings/profile.ts`: its card, bound to `programmer`, calling `changed()`; `core/prefs.ts` comment updated (design D4)
- [x] 3.3 `settings/schema.test.ts`: the declared default matches `programmer.get()` with nothing stored; the Rust schema tests still pass with fifteen basic settings
- [x] 3.4 Run `node scripts/ui-strings.mjs` and `npm run check:i18n` (no new strings expected; translate any that appear in five languages)
- [x] 3.5 `settings/schema.ts → searchSettings` also matches the translated label and keywords, with a test (design D4; added during the app check)

## 4. Verification in the app

- [x] 4.1 On :99 with a fresh test HOME: no Código in the sidebar or Ctrl+K; turning on "I'm a programmer" in Settings → Profile (shown for the section) shows both; turning it off hides them; advanced on shows them (done on Linux in Portuguese: the search "programador" found nothing until 3.5, then "Sou programador" marked Avançado; on and off showed and hid Código in the sidebar and Ctrl+K; advanced on is covered by the unit tests and R2.6's app check, not repeated)

## 5. Checks

- [x] 5.1 Run the checks in CONTRIBUTING.md "Before you push", `LC_ALL=C bash scripts/generate-types.sh --check` and `bash scripts/openspec.sh validate code-entry-visibility --strict`; all pass
