# Tasks: connections-center

## 1. Schema

- [ ] 1.1 `schema.rs`: remove the `Connections` section and its seven settings (design D3); the basic count test unchanged
- [ ] 1.2 Rust test `no_setting_configures_a_connection` (ids and labels)
- [ ] 1.3 Regenerate `core/generated/{ipc,settings}.ts` with `LC_ALL=C bash scripts/generate-types.sh`

## 2. The Ligações page

- [ ] 2.1 `core/connections.ts`: `ConnectionGroup`, `connectionsView`, `openConnections`, `connectionGroupFor`; `core/state.ts`: `Page` `connections`, page view with optional `group`
- [ ] 2.2 Move the cards to `pages/connections/` (`web-search.ts`, `calendars.ts`, `messengers.ts`, `custom.ts`) and out of `settings/{models,providers,permissions,integrations,general}.ts`
- [ ] 2.3 `pages/connectors.ts` → `pages/connections.ts`: groups as tabs (Apps with Yours / Enabled / Catalog and calendars; Web search; Messengers; Custom, advanced or asked for), "Add MCP server" opens Custom, `update()` follows the view's group
- [ ] 2.4 Reserved Hub type: `connector-catalog.{json,ts}` (`reserved`, category `hub`, `type`, `availability`), `static/images/connectors/hub.svg`, drawn disabled with "Coming soon"
- [ ] 2.5 Styles for the group tabs and the reserved card (`webview/styles/app/pages/`), light and dark through existing tokens

## 3. Entry points

- [ ] 3.1 Sidebar, Ctrl+K (four actions), composer + menu, home view, Libraries page open Ligações through `openConnections` (design D2)
- [ ] 3.2 Settings search: the "Set up in Connections" row from `connectionGroupFor` (design D4)
- [ ] 3.3 Rust help texts: bots' pairing replies and the OpenAPI error name Connections (design D6), with their tests

## 4. Tests

- [ ] 4.1 `core/connections.test.ts`: only the Ligações page calls connection commands; `CARDS` has no connection id; no navigation to `'connectors'`; entry points call `openConnections`; `openConnections` sets the view and group; `connectionGroupFor` finds each group and nothing for unrelated words; the catalogue has the reserved Hub entry, disabled, and its text matches the page's constants
- [ ] 4.2 `settings/schema.test.ts` still passes with the Connections section gone (advanced sections listed)

## 5. Translations

- [ ] 5.1 Run `node scripts/ui-strings.mjs`; add the new strings to `src-tauri/i18n/{pt,es,fr,de,ar}.json` ("Ligações" in Portuguese, with "tu"); `npm run check:i18n`

## 6. Verification in the app

- [ ] 6.1 On :99: open Ligações from the sidebar and Ctrl+K, see each group (Custom with "Add MCP server", the Hub "Coming soon"); Settings with advanced options on has no Connections section; searching "mcp" in Settings offers Ligações; screenshots light and dark; the owner's connections untouched

## 7. Checks

- [ ] 7.1 Run the checks in CONTRIBUTING.md "Before you push" (`npm run typecheck && npm run lint && npm run build:webview && npm run check:i18n && npm test`; in `src-tauri` `cargo fmt --all --check`, `cargo clippy --workspace --features cortex/test-utils --all-targets -- -D warnings`, `cargo test --workspace --features cortex/test-utils`; `python3 scripts/check-layers.py`, `check-statics.py`, `measure-plan.py --check`, `generate-commands.py --check`), `LC_ALL=C bash scripts/generate-types.sh --check` and `bash scripts/openspec.sh validate connections-center --strict`; all pass
