## Why

Roadmap phase **R8 (Emagrecer)**, package R8.3, from report 02 §4.3 ("Functions (filtros e pipes) — juntar a Hooks"; "Ferramentas próprias (`custom_tools.rs`) — juntar a script tools ou MCP") and §3.2 ("'Functions' vs 'Hooks' vs 'Your tools': três formas de correr código do utilizador — juntar em Hooks + Tools"), under decision A3 in docs/reports/DECISOES.md (delete Functions). Three mechanisms run the user's own code at points of a chat; "Uma ideia, um sítio" wants one for each idea: Hooks for code that runs at points of a reply, script tools for tools.

## What Changes

- **Hooks gain two events** that do what a Function filter did: `before_send` sees the user's message before the model does and `after_answer` sees the finished answer before it is kept. What the hook prints replaces the text; printing nothing keeps it; exit code 2 (or `{"block": "why"}`) refuses it with the reason. Each such hook has an option, **If it fails**: send anyway (default, as filters did) or stop.
- **Functions are removed**: `turn/functions.rs`, `chat/functions.json`, the Functions card in Settings → Developer, its four commands, its strings in the five languages, and **pipes** (`fn/<id>` models in the model menu).
- **Your own tools become script tools**: `toolkit/custom_tools.rs` (Python, JavaScript or Bash tools, `tool__<name>`) and its four commands are removed. The "Your tools" card now writes and lists script tools (`script__<name>`, JavaScript `function main(args)` in the WebAssembly sandbox), the same kind the assistant writes. Saving from the card is the user's approval (they see the script and the network hosts they typed), so the tool is promoted at once. Python, Bash, or anything that needs the computer goes through an MCP server in Ligações, and the card says so.
- Exports, History (versions of tools) and the turn's tool list lose the custom-tool cases.

## Capabilities

### New Capabilities

- `chat/user-code`: where the user's own code runs at points of a chat (hooks, including the message and answer hooks) and how the user's own tools are written (script tools), with no Functions and no pipes.

### Modified Capabilities

None.

## Impact

- Rust: delete `chat/turn/functions.rs`, `chat/toolkit/custom_tools.rs`; change `chat/turn/hooks.rs` (+ tests), `chat/turn/engine.rs`, `engine/turn_parts.rs`, `turn/tools.rs`, `turn/state_cache.rs` (+ tests), `chat.rs`, `commands/tools_commands.rs`, `commands/providers_commands.rs`, `commands/exports_commands.rs`, `automation/history.rs`, `toolkit/script_tools/` (a small `by_hand.rs`), `settings/schema.rs`; regenerated `handlers.rs` and `permissions/commands.toml`.
- Webview: `settings/tools.ts`, `settings/permissions.ts`, `chat/live-turn.ts`.
- `src-tauri/i18n/*.json`; docs: `docs/architecture.md`, `docs/feature-parity.md`, `docs/review-coverage.md`, `docs/agent-kernel-plan.md`, plan row R8.3, `track.md`.
- Stored `chat/functions.json` and `chat/tools/` are left on disk, unread (no migrations until the first release).

## Out of scope

- R8.10 `unify-tool-mechanisms` (OpenAPI, MCP, script tools in one base in Ligações).
- Converting existing Functions or custom tools (no migrations).
- Running hooks in the code sandbox: hooks stay the user's own commands on their computer, as today.
- Claude Code's `UserPromptSubmit` mapping: its output adds context rather than replacing the message, so imported plugins keep skipping it.
