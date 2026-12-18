## Why

Roadmap phases **R0** (stop the bleeding) and **R2** (first contact), from the critical audit of 18/12 (§2, M2, M3, M6, R1, R7) and the UX synthesis (U1-02, U1-03, U1-07, U3-06, U3-08). The app named one thing several ways and several things one way, and its first screens said too little about where data goes:

- "Rápido" was both a model profile and the composer's thinking level; "Tarefa" meant a project task, a code task and a scheduled agent job; chat, conversa and sessão were mixed; the agent page split its computer into Máquina, Ambiente and Navegador.
- Ligações in simple mode showed MCP, the connection search and the Podman socket path, and a new profile had the shell on.
- The welcome preselected a cloud provider without saying that messages leave the computer, and had two ways to skip.
- The approval-mode pill showed in Chat with developer words ("Faz tudo" by default), so roadmap row R0.8 was marked done when it was not.
- Some text stayed in English: "Suggested by Cortex", "Searched the web…", "Select folder".

## What Changes

- **A glossary as data** (`src-tauri/i18n/glossary.json`): one name per concept in each of the six languages (en, pt, es, fr, de, ar), the words each language must not use, and a short list of exceptions, each with a reason. `npm run check:i18n` fails on a forbidden word; a test plants one to prove it.
- **The names applied** across English source strings and the five translations: chat (never conversa/sessão), Code chat, code task, project task, routine (an agent's scheduled or triggered job), connection, machine; the thinking levels "Direct answer · Think a little · Think · Think harder", never a profile's name. Setting ids, command names and stored data do not change.
- **The agent page** groups its web sign-ins and its files and packages inside the Machine card. The mechanisms stay separate.
- **Ligações in simple mode** hides "Add MCP server", the search and the container engine's technical facts; a built-in connection that needs setup offers "Set up", which opens the setting that sets it up. A new profile starts with the shell off; an existing profile keeps its choice.
- **The welcome** picks nothing for the person, offers "On this computer" first and says nothing leaves it, shows only the local profiles this computer can run (the full list with advanced options on), states in one sentence that what the person writes goes to the chosen service, and keeps one skip ("Skip setup").
- **The mode pill is Code's only.** A chat outside Code sends "ask before acting" (the kernel's Ask), unless the person chooses "Act on its own" in Settings → Privacy, behind advanced options. Shift+Tab cycles modes only in Code. R0.8's plan row is corrected.
- **The Library** lists memories first and groups its tabs (about you, files, abilities, made in chats); the Memories tab shows the memories before the switches.
- **Leftover English**: the decision byline, the pending tool status and the folder dialog's title are translated.

Out of scope: German formal address, the "sandbox" wording, merging the machine mechanisms, new features.

## Capabilities

### New Capabilities

- `i18n/glossary`: one name per concept, enforced by the string check.

### Modified Capabilities

- `onboarding/welcome`: one skip; nothing preselected; local first; the cloud sentence; the compact local list.
- `connections/center`: simple mode hides MCP and the search; "Set up"; the shell off on a new profile.
- `connections/containers`: the rootless flag, the route and the socket only with advanced options on.
- `code/pillar`: the mode pill and Shift+Tab only in Code; a chat elsewhere asks before acting.
- `shell/library`: memories first, grouped tabs.

## Impact

- `src-tauri/i18n/*.json`, `scripts/check-i18n.mjs`, `scripts/i18n-glossary.mjs`.
- Webview: `chat/composer/*`, `chat/send.ts` and the other send sites, `core/state.ts`, `core/welcome.ts`, `core/connections.ts`, `core/containers.ts`, `core/library.ts`, `pages/welcome.ts`, `pages/connections*.ts`, `pages/agentpanel.ts`, `pages/agent-machine.ts`, `pages/library.ts`, `pages/knowledge.ts`, `settings/general.ts`, `settings/this-computer.ts`.
- Rust: `settings/schema.rs` (the `chat-approval` setting), `cortex-tools/src/state.rs` and `tools/connector_state.rs` (the shell off on a new profile), `tools/commands.rs` (the folder dialog's title), a few `ui_text` strings.
- No data migration; no new commands; no new statics.
