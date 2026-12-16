# Tasks: settings-schema

## 1. The schema in Rust

- [x] 1.1 Add `src-tauri/src/settings/schema.rs` (`SettingsSection`, `SettingLevel`, `SectionDef`, `SettingDef`, `SettingValue`, `SettingsSchema`, `SCHEMA`) with today's six sections and 60 settings in the search index's order, levels per report 04 §1.5/§3.5; declare it in `settings.rs` under `#[cfg(test)]`
- [x] 1.2 Unit tests: sections and levels present, ids and labels unique, keywords present, every section used, choice defaults among options, Rust-owned defaults match the code, 14 basic settings

## 2. Export to the window

- [x] 2.1 Derive ts-rs on the types; add the `export_bindings_settings_schema` test that writes `schema/settings.ts` under `TS_RS_EXPORT_DIR` with unquoted keys
- [x] 2.2 `scripts/generate-types.sh` writes and checks `webview/pages/app/core/generated/settings.ts`; run it with `LC_ALL=C`
- [x] 2.3 `scripts/ui-strings.mjs` reads `core/generated/settings.ts`; verify `node scripts/ui-strings.mjs --check` passes with `catalog.json` unchanged

## 3. The dialog built from the schema

- [x] 3.1 Add `webview/pages/app/settings/schema.ts` (`SECTIONS`, `SETTINGS`, `sectionDef`, `searchSettings`)
- [x] 3.2 `settings/index.ts`: navigation and search from the schema, renderers in a `Record<SettingsSection, …>`, `Section` re-exported; remove `SECTIONS` and `SETTINGS_INDEX`
- [x] 3.3 `settings/schema.test.ts`: each setting found by its label and each keyword, nothing for an unknown word, schema order kept, every section defined, window-owned defaults match their preferences

## 4. Translations

- [x] 4.1 No new strings: run `node scripts/ui-strings.mjs` and verify `npm run check:i18n` with the five translation files unchanged

## 5. Verification in the app

- [x] 5.1 On :99: open Settings in light theme before and after the change; every section looks the same; the search finds a few settings ("theme", "vim", "profiles", "backup") and opening one flashes its card; restore anything changed (done on Linux, light theme: the six sections and the five searches "theme", "vim", "profiles", "backup", "agent" look the same before and after, with the same hits in the same order, and choosing a hit opens the same section; nothing changed)

## 6. Checks

- [x] 6.1 Run the checks in CONTRIBUTING.md "Before you push" (`npm run typecheck && npm run lint && npm run build:webview && npm run check:i18n && npm test`; in `src-tauri` `cargo fmt --all --check`, `cargo clippy --workspace --features cortex/test-utils --all-targets -- -D warnings`, `cargo test --workspace --features cortex/test-utils`; `python3 scripts/check-layers.py`, `check-statics.py`, `measure-plan.py --check`, `generate-commands.py --check`), `LC_ALL=C bash scripts/generate-types.sh --check` and `bash scripts/openspec.sh validate settings-schema --strict`; all pass
