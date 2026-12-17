## Why

Roadmap phase **R8 (Emagrecer)**, sub-phase R8a, package R8.2, from report 02 §4.3 (the agent market, the skills catalogue, Claude plugin import, the arena and leaderboard, the website widget and Hex marked "remover") and decision A3 in docs/reports/DECISOES.md (delete the markets, the arena and plugin import). They came from the race to parity with six other apps and serve none of the four pillars (Chat, Projetos, Código, Agentes). Together they are about 4 000 lines, 15 Tauri commands and three network sources the user never set up (LobeHub's agent index, GitHub's skill catalogues, Hex's local API).

## What Changes

- **Agent market:** delete `chat/automation/agent_market.rs`, `pages/agent-market.ts`, the commands `chat_agent_market` and `chat_install_market_agent`, the "Browse community agents" button on Agentes and the `agentMarketSource` preference. Creating an agent and importing an agent file stay.
- **Skills catalogue:** delete `chat/automation/skill_catalog.rs`, `pages/skill-catalog.ts`, the commands `chat_skill_catalog`, `chat_add_skill_catalog`, `chat_delete_skill_catalog`, `chat_install_catalog_skill` and `chat_export_skill_catalog`, and the "Browse skill catalogues…" menu item. Local skills, importing a `SKILL.md` and importing one skill from a link stay (R8.25, R6.17).
- **Claude plugin import:** delete `chat/automation/plugins.rs`, the commands `chat_import_plugin` and `chat_plugin_marketplace`, the two "Claude plugin…" menu items and `hooks::from_claude`, which only plugin import used.
- **Arena:** delete `chat/models/arena.rs`, the commands `chat_arena_record`, `chat_arena_board` and `chat_arena_reset`, the leaderboard dialog, the `/leaderboard` slash command and blind comparison with its `cortex.blindCompare` preference. Comparing models side by side and keeping one answer stay.
- **Website widget:** delete `api_server/widget.rs` and `widget.js`, the `/widget.js` and `/widget/chat` routes, `WidgetSettings`, the widget key and its Settings section. The local API server stays (design D1).
- **Hex:** delete `chat/multimedia/hex.rs`, the command `chat_hex_status` and the "Hex (on this computer)" speech-to-text engine. A stored `hex` engine reads as the built-in Whisper.
- **"N variantes" (R3.10):** nothing to change: R3.10 never used `arena.rs`; N variants are N code tasks in parallel, which the user can already create (design D7).
- Strings only these features used go from the catalogue and the five translations; their CSS, generated types and commands, permissions and docs mentions go too.
- **BREAKING** (no users, no migration): files these features wrote stay on disk unused (design D8).

## Capabilities

### New Capabilities

- `agents/community-sources`: agents come only from the user (made here or imported from a file); there is no community catalogue.
- `chat/model-compare`: comparing models side by side, without a leaderboard or blind mode.
- `settings/local-api`: the local API server serves no web pages.
- `settings/speech-engines`: the speech-to-text engines offered, and what a stored engine that no longer exists becomes.

### Modified Capabilities

- `artifacts/skills`: an added requirement that skills come from the user's own files or one link, with no catalogue or plugin import.

## Impact

- Rust: `chat/automation/{agent_market,skill_catalog,plugins}.rs`, `chat/models/arena.rs`, `chat/multimedia/hex.rs`, `chat/integrations/api_server/widget.{rs,js}` deleted; `chat/automation/mod.rs`, `chat/models/mod.rs`, `chat/multimedia/mod.rs`, `chat.rs`, `chat/integrations/api_server/mod.rs`, `chat/multimedia/audio.rs`, `chat/turn/hooks.rs`, `chat/commands*`, `settings/schema.rs`; generated `handlers.rs`, `permissions/commands.toml`, `core/generated/*.ts`.
- Webview: `pages/agent-market.ts`, `pages/skill-catalog.ts` deleted; `pages/agents.ts`, `pages/skills.ts`, `chat/compare-view.ts`, `chat/composer/{composer,menus}.ts`, `settings/{integrations,audio}.ts`, `voice/{audio,live}.ts`; CSS under `webview/styles/app/`.
- `src-tauri/i18n/*.json`; docs that list these features.
- Fewer network calls: LobeHub's agent index, GitHub skill catalogues and plugin downloads, and the Hex local API go away.

## Out of scope

- The other R8a cuts (Functions, custom tools, the recorder, chat platforms behind a feature: R8.5, R8.6, R8.9, R8.10, R8.28).
- The local API server itself, its OpenAI, Anthropic, Ollama and MCP endpoints and its scheduled-task webhooks.
- Deleting files or keychain entries these features left on disk (no migrations until the first release).
- Importing another assistant's skills, memory and instructions (R6.17).
