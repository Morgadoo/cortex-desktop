## Context

R8.2 deletes six features that report 02 §4.3 marks "remover" and decision A3 confirms. The plan row names four modules (`pages/agent-market.ts`, `models/arena.rs`, `multimedia/hex.rs`, `integrations/api_server/`); an inventory of the code on master 70a9efb6 (December 2026) maps each name to what it is today and to what depends on it:

| Feature | Code | Who uses it |
|---|---|---|
| Agent market | `chat/automation/agent_market.rs` (335 lines), `pages/agent-market.ts`, `chat_agent_market`, `chat_install_market_agent` | The "Browse community agents" button on Agentes; a `agentMarketSource` text preference nothing sets |
| Skills catalogue | `chat/automation/skill_catalog.rs` (532), `pages/skill-catalog.ts`, 4 browse/install commands and `chat_export_skill_catalog` | "Browse skill catalogues…" in Competências' add menu; the export dialog lives inside the catalogue dialog |
| Claude plugin import | `chat/automation/plugins.rs` (964), `chat_import_plugin`, `chat_plugin_marketplace`, `hooks::from_claude` | Two "Claude plugin…" items in Competências' add menu |
| Arena | `chat/models/arena.rs` (128), `chat_arena_{record,board,reset}` | `compare-view.ts` (records the kept answer, leaderboard dialog, blind toggle), the `/leaderboard` slash command |
| Website widget | `api_server/widget.rs` (162), `widget.js` (151), two routes, `WidgetSettings`, the `api-widget` key | The "Website widget" section of the local API card (Settings → Developer) |
| Hex | `chat/multimedia/hex.rs` (701), `chat_hex_status` | The `hex` speech-to-text engine in `audio.rs`, Settings → Audio, `voice/live.ts` |

## Goals / Non-Goals

**Goals:** delete these features with their commands, permissions, settings, strings, CSS, tests of the deleted code and docs mentions, and leave no dead route, menu item or setting.

**Non-Goals:** the local API server itself; local skills and `SKILL.md` import; comparing models; deleting files or keychain entries these features left behind; the other R8a cuts.

## Decisions

### D1. The local API server stays; only the widget goes

`integrations/api_server/` is far more than the widget: it is the OpenAI-compatible API (`/v1/chat/completions`, `/v1/models`, `/v1/responses`), Anthropic's `/v1/messages`, Ollama's `/api/*`, the MCP server at `/mcp` and the scheduled-task webhooks (`/v1/tasks`). Other code depends on it: the request log in Settings, the Privado rule that another app's request runs on this computer or not at all (R5.8), the `cortex config` CLI's schema, the diagnostics export (`localApi`, `localApiRecent`) and the errand tests that read its source. Report 02 §4.3 names only `api_server/widget.rs` ("Widget web … remover"). So `widget.rs`, `widget.js`, the `/widget.js` and `/widget/chat` routes, `WidgetSettings` with its origin check, `widget_token`, `WIDGET_SECRET`, the `widget` field of the server's context, the `widgetToken` of the Settings view, the `regenerateWidgetToken` argument and the "Website widget" section go. The server again sends no CORS headers at all, as its module comment already promised for every other route.

### D2. The skills catalogue goes; local skills and imports stay

R8.25 made skills artifacts with a manifest, and R6.17 (assistant-migrate) will import another assistant's `SKILL.md` files through the same skills module. Only the remote catalogue goes: browsing GitHub repositories listed in `.claude-plugin/marketplace.json`, adding and removing catalogues, installing from one, and "Publish as a catalogue" (it writes the catalogue format, for pushing to GitHub, and lives inside the catalogue dialog). Kept: the skills list and editor, "Import a SKILL.md" (`chat_import_skill`) and "From a link (GitHub)" (`chat_import_skill_url`, one skill from a link the user types: a network call the user asked for), which live in `skills.rs` and do not use `skill_catalog.rs`.

### D3. Plugin import goes whole

Plugin import read a Claude plugin or a marketplace of them, from a folder or a GitHub ZIP, and turned skills and slash commands into skills, subagents into agents, `.mcp.json` servers into tool servers and `hooks.json` into hooks. None of these is something only plugin import can bring in: a `SKILL.md` is imported by D2's kept import, agents are made on Agentes or imported from an agent file, tool servers are added in Ligações and hooks are written in Settings. The plan keeps none of the rest (Claude subagent Markdown, Claude hook JSON). So `plugins.rs`, its two commands, the two menu items, the marketplace picker and `hooks::from_claude` (with its test) go. Tool servers and hooks a past import added stay in the user's settings, and the plugin files they run stay in `chat/plugins/` (D8).

### D4. The agent market goes

`agent_market.rs` fetched LobeHub's public agent index (or another with its layout). The two commands, `pages/agent-market.ts`, the "Browse community agents" button, the `agentMarketSource` preference and the `.market-*` rules go. "Import" (an agent file) and "New agent" stay.

### D5. The arena goes; the comparison stays

`arena.rs` kept Elo ratings of the answers kept in comparisons. Deleted: the three commands, `openLeaderboard`, the "Leaderboard" header button, the `/leaderboard` slash command, the `.leaderboard` rules, and blind comparison (its toggle, `blindCompare`/`setBlindCompare` and the `cortex.blindCompare` flag), which existed to rate models without bias for the arena ("an arena, as in Open WebUI"). Comparing 2–3 models side by side, "Keep this answer" and "Discard all" stay.

### D6. Hex goes; a stored `hex` engine reads as the built-in Whisper

`hex.rs` talked to the Hex dictation app's local API. With it go `chat_hex_status`, the `hex` arm of `transcribe`, `with_hex`, the engine in `normalize` and `live_capable`, the "Hex (on this computer)" option, its model picker and hint in Settings → Audio, and `hex` in `voice/audio.ts` and `voice/live.ts`. A settings file that still says `hex` would otherwise fail with "Unknown speech-to-text engine": `load` reads it as `builtin` with no model, which is what Hex itself fell back to when it was closed, and which keeps the voice on this computer (falling back to `provider` could send audio to the cloud the user did not choose). This is a read-time fallback, like R8.1's `nebula` backdrop, not a migration: the file is rewritten only when the user saves Settings → Audio.

### D7. "N variantes" needs nothing

The roadmap's interim answer (DECISOES, "O que depende do dono") is that "N variantes" becomes N code tasks in parallel, without the arena. The archived R3.10 change (`2026-12-16-external-agents-per-task`) left N variants out and says nothing there depends on the arena; a search of the code finds no use of `arena` outside `compare-view.ts` and its commands. N code tasks in parallel (each with its own branch and worktree, under R3.3's limit) are already supported on the Código board, so no option is added or removed.

### D8. User data stays on disk

No migrations before the first release (goal.md), and deleting user data is the owner's call. These files stay where they are, unread: `chat/agent-market.json` (market cache), `chat/skill-catalogs.json` (catalogue list and cache), `chat/arena.json` (ratings), `chat/plugins/<name>/` (files of imported plugins, which tool servers and hooks may still run), the `widget` object inside `chat/api-server.json` (serde ignores it; dropped at the next save) and the `api-widget` keychain entry. Skills, agents, tool servers and hooks that the catalogue, the market or plugin import created are the user's own and stay.

### D9. Strings, CSS and generated files

Run `node scripts/ui-strings.mjs` and delete the dropped keys from pt, es, fr, de and ar; `--check` lists no orphans. Remove the `.market-*`, `.catalog-sources`, `.leaderboard` and `.widget-settings` rules only these features used (the `.catalog-*` rules of Ligações stay). Regenerate commands (`scripts/generate-commands.py`) and types (`LC_ALL=C bash scripts/generate-types.sh`). Drop "website widget embed page chat bubble intranet snippet" from the API server's settings search keywords.

### D10. Dependencies

No crate or npm package was used only by these features: `zip` is also used by `grounding/libraries`, `axum` by the API server, `reqwest`, `tokio`, `chrono` and `uuid` everywhere. `cargo tree -i` and `npm ls` confirm; THIRD-PARTY-NOTICES needs no change.

## Layers

No new module. Deleted: `chat/automation/{agent_market,skill_catalog,plugins}.rs` (automation layer), `chat/models/arena.rs` (models), `chat/multimedia/hex.rs` (multimedia), `chat/integrations/api_server/widget.rs` (integrations), `pages/agent-market.ts`, `pages/skill-catalog.ts`. `scripts/check-layers.py` is unchanged.

## Approval and sandboxing

Nothing new runs commands, reads files or lets a model act. The change removes three outgoing network paths the user never configured by default (LobeHub's agent index, GitHub skill catalogues and plugin ZIPs) and the widget route, the only one of the local API server that answered web pages.

## Risks / Trade-offs

- Someone used the market or plugin import to get agents and skills quickly → accepted by A3; making an agent, importing a `SKILL.md` or a skill from a link remain.
- A stored `hex` engine silently becomes the built-in Whisper; with no Whisper downloaded, dictation says to download one, as Hex's fallback already did.
- Another agent's branch may still touch `agents.ts` (R6.18) → this change edits only the "Browse community agents" lines there.

## Platforms

Linux, macOS and Windows alike: every deleted piece was cross-platform code, and nothing left behind is platform-specific.
