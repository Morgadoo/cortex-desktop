## 1. Agent market

- [x] 1.1 Delete `chat/automation/agent_market.rs`, `chat_agent_market` and `chat_install_market_agent`; update `chat/automation/mod.rs` (design D4)
- [x] 1.2 Delete `pages/agent-market.ts`, the "Browse community agents" button on Agentes and the `.market-*` CSS

## 2. Skills catalogue and plugin import

- [x] 2.1 Delete `chat/automation/skill_catalog.rs` and its five commands, keeping `chat_import_skill` and `chat_import_skill_url` (design D2)
- [x] 2.2 Delete `chat/automation/plugins.rs`, `chat_import_plugin`, `chat_plugin_marketplace` and `hooks::from_claude` with its test (design D3)
- [x] 2.3 Delete `pages/skill-catalog.ts`, the catalogue and plugin items of Competências' add menu, the marketplace picker and their CSS

## 3. Arena

- [x] 3.1 Delete `chat/models/arena.rs` and its three commands (design D5)
- [x] 3.2 Remove the leaderboard, the `/leaderboard` slash command and blind comparison from `compare-view.ts` and the composer; remove the `.leaderboard` CSS

## 4. Website widget

- [x] 4.1 Delete `api_server/widget.rs` and `widget.js`, the routes, `WidgetSettings`, `widget_token` and `WIDGET_SECRET`; drop `widgetToken`/`regenerateWidgetToken` from the Settings commands; keep the server and its other tests (design D1)
- [x] 4.2 Remove the "Website widget" section from `settings/integrations.ts`, its CSS and the widget search keywords

## 5. Hex

- [x] 5.1 Delete `chat/multimedia/hex.rs` and `chat_hex_status`; drop the `hex` engine from `audio.rs`; `load` reads a stored `hex` as `builtin`; Rust test for that fallback (design D6)
- [x] 5.2 Drop the Hex engine, its model picker and hint from Settings → Audio, and `hex` from `voice/audio.ts` and `voice/live.ts` (+ test)

## 6. Strings, generated files, docs and dependencies

- [x] 6.1 Regenerate commands and types (`python3 scripts/generate-commands.py`, `LC_ALL=C bash scripts/generate-types.sh`); `node scripts/ui-strings.mjs`; delete dropped keys in pt, es, fr, de and ar; `--check` lists no orphans (design D9)
- [x] 6.2 Remove docs mentions of the deleted features; confirm with `cargo tree -i` and `npm ls` that no dependency is left unused (design D10)
- [x] 6.3 Mark R3.10's "N variantes" question answered in the plan (design D7); plan row and track.md

## 7. Checks

- [x] 7.1 Run the checks in CONTRIBUTING.md "Before you push", `LC_ALL=C bash scripts/generate-types.sh --check` and `bash scripts/openspec.sh validate remove-markets-arena --strict`; all pass; measure-plan shows fewer public functions in chat
- [x] 7.2 In the running app, Agentes, Biblioteca, Ligações and Definições (Developer, Audio) show no broken or orphan entries; screenshots
