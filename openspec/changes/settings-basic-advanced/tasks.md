# Tasks: settings-basic-advanced

## 1. The schema

- [ ] 1.1 `schema.rs`: the eleven sections with levels and groups, every setting moved per design D1, the four new settings (`show-advanced-options` with no section, `always-allowed-tools`, `agent-workbench`, `reset`), `section: Option<SettingsSection>`
- [ ] 1.2 Rust tests: basic sections exactly the four, exactly 15 basic settings by id, no basic setting in an advanced section, only the switch without a section, every section used; earlier tests kept
- [ ] 1.3 Export `SettingId` (union of ids) into `core/generated/settings.ts`; run `LC_ALL=C bash scripts/generate-types.sh`

## 2. Cards registry

- [ ] 2.1 Section modules export their cards (`profileCards`, `providerCards`, `audioCards`, `permissionCards`, `generalCards`, `appearanceCards`) instead of `render…` functions; shared data through `ctx.once`
- [ ] 2.2 `settings/cards.ts`: `CARDS: Record<SettingId, Card>`, `drawSettings` (rows grouped into cards, `within` draws nothing)

## 3. Levels in the dialog

- [ ] 3.1 `settings/schema.ts`: `visibleSections`, `sectionSettings`, `hasAdvanced`
- [ ] 3.2 `settings/index.ts`: navigation by level with group headings, "Show advanced options" at the foot, per-section reveal, "Always show advanced options", search hits marked "Advanced", `openSettings(section, focus?)`
- [ ] 3.3 Callers of `openSettings` use the new sections (design D6)
- [ ] 3.4 Styles for the navigation foot, the "Advanced" heading and tag (`webview/styles/app/settings/settings.css`), light and dark through existing tokens
- [ ] 3.5 `settings/schema.test.ts`: Basic count (4 sections, 15 settings with the switch) asserted against the schema, every setting reachable with the switch on, the search across levels, `showAdvanced` default

## 4. Translations

- [ ] 4.1 Run `node scripts/ui-strings.mjs`; add the new strings to `src-tauri/i18n/{pt,es,fr,de,ar}.json` (European Portuguese with "tu", "Ligações" per the canonical vision); verify `npm run check:i18n`

## 5. Verification in the app

- [ ] 5.1 On :99: Settings with the switch off (four sections) and on (all sections), light and dark, screenshots; search for an advanced setting with the switch off and open it; put the switch and theme back as they were

## 6. Checks

- [ ] 6.1 Run the checks in CONTRIBUTING.md "Before you push" (`npm run typecheck && npm run lint && npm run build:webview && npm run check:i18n && npm test`; in `src-tauri` `cargo fmt --all --check`, `cargo clippy --workspace --features cortex/test-utils --all-targets -- -D warnings`, `cargo test --workspace --features cortex/test-utils`; `python3 scripts/check-layers.py`, `check-statics.py`, `measure-plan.py --check`, `generate-commands.py --check`), `LC_ALL=C bash scripts/generate-types.sh --check` and `bash scripts/openspec.sh validate settings-basic-advanced --strict`; all pass
