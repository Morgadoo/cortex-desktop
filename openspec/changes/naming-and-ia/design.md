## Context

The audit of 18/12 found the same concept named several ways and the first screens unclear about where data goes (proposal). The canon (`docs/reports/VISAO-CANONICA.md`) already fixes most names; what was missing was a single source and a check that keeps it.

## Goals / Non-Goals

**Goals:** one name per concept in six languages, enforced; the screens the audit listed (agent page, Ligações, welcome, mode pill, Library) fixed with small changes.

**Non-Goals:** merging the machine mechanisms (browser profile, files and packages, the agent's machine); German formal address; new features; renaming setting ids, commands or stored data.

## Decisions

### D1. The glossary is data, checked with the strings

`src-tauri/i18n/glossary.json` holds, per language, the concepts' names and the forbidden patterns (regular expressions matched as whole words, case-insensitive, Arabic without word boundaries), plus exceptions keyed by English string with a reason. `scripts/i18n-glossary.mjs` checks English source strings and each translation of a catalogued string; `check:i18n` reports every hit. Settings' search keywords are skipped (old words help people find things). An exception without a reason is itself an error. Alternative considered: a lint over the source code; rejected because translations are where most drift happened.

### D2. The names

| Concept | en | pt-PT | Why |
|---|---|---|---|
| a chat | chat | chat | the canon; "conversa" and "sessão" removed |
| a chat with a working folder | Code chat | chat de código | "session" was Claude Code's word |
| work on a repository | code task | tarefa de código | canon |
| a project's to-do | task | tarefa | canon (R4.9) |
| an agent's scheduled or triggered job | routine | rotina | covers schedules and triggers; distinct from Tarefa; used by Google Assistant and Claude; "agendamento" reads as a booking |
| the thinking level | Direct answer · Think a little · Think · Think harder | Resposta direta · Pensar um pouco · Pensar · Pensar com mais afinco | "Rápido" stays the model profile only; a test keeps the two apart |
| an agent's computer | machine | máquina | canon; Ambiente and Navegador become rows of the Machine card ("Files and packages", "Web sign-ins") |
| an outside service | connection | ligação | canon |

Sign-in phrases ("Inicia sessão", "terminar sessão") and "environment variables" are allowed by the patterns. Claude Code / Codex session imports, Slack's "Workspace" and ChatGPT's `conversations.json` are exceptions with reasons.

### D3. A chat outside Code asks before acting (setting, per the owner's rule)

The kernel's default is Ask; the webview stored "auto" for every chat. Now the pill and Shift+Tab are Code's (`modePillShown`), and a send outside Code uses `approvalNow`, which returns the Chat setting `chat-approval` (default "ask"). Doubt about the right default for everyone became a setting: "Act on its own" in Settings → Privacy, behind advanced options, in five languages. Built-in tools never asked and still do not; a connection's changing tool asks in Ask; risky calls ask always. A Code chat keeps its pill and its remembered mode.

### D4. Shell off on a new profile, by absence of the file

`ConnectorState::for_new_profile()` disables `bash`. It applies only when `connector_state.json` does not exist, so an existing profile keeps what it had, with no migration. Resetting tools and connections deletes the file and therefore turns the shell off too, which matches its text ("forgets … the shell access you allowed").

### D5. Simple-mode Ligações as one rule

`advancedParts(advanced)` (core) says what shows only with advanced options on: "Add MCP server" and the Custom tab, the search, and the engine facts (`facts(s, advanced)`). Custom stays reachable from Ctrl+K and the settings search. A built-in connection that needs setup shows "Set up", which opens the setting (`privacy/files`, `tools/terminal`) or else expands the card.

### D6. The welcome

`INITIAL_WHERE` is empty: nothing is chosen, and the foot's button is "Continue". "On this computer" comes first; its panel shows `thisComputerCard({ compact: true })`, the profiles this computer can run with their Download, and the full catalogue only with advanced options on. Choosing a service shows `cloudNotice(label)`. The per-step Skip is removed; "Skip setup" and Escape remain.

### D7. Leftover English is split, not glued

A sentence glued to a date or a connector name never matches the catalogue (spec `i18n/app-content`), so the decision byline, the date and the pending status's action and ellipsis render as separate text nodes. The folder dialog's title goes through `ui_text`.

## Layers

All rules that tests cover live in `core/` or `chat/composer/modes.ts` (no DOM); pages only draw them. Rust changes stay in the settings schema, `cortex-tools` state and the folder command; no new commands, permissions or statics.

## Risks / Trade-offs

- A forbidden pattern can catch a legitimate phrase → an exception with a reason, reviewed in the JSON.
- People used to "Faz tudo" in Chat now get approval cards for changing connection tools → the advanced setting restores it.
- Translations of the renamed strings were rewritten by hand and by helpers; a native reviewer may still prefer other words → the glossary is the single place to change them.
