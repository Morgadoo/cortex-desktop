<p align="center">
  <img src="src-tauri/icons/icon.png" alt="Cortex" width="128" height="128">
</p>

<h1 align="center">Cortex Desktop</h1>

<p align="center">
  An open-source desktop AI workspace, in the spirit of Mistral Vibe: chat, research, code and agents,<br>
  with any model provider. Built in Rust on <a href="https://rig.rs">rig</a> and <a href="https://tauri.app">Tauri</a>.<br>
  macOS · Windows · Linux · GPL-3.0
</p>

<p align="center">
  <img src="docs/screenshots/home.png" alt="The home screen: the pillar sidebar, the message box and four suggestions" width="860">
</p>

---

Cortex Desktop reimplements Mistral Vibe's Work and Code experience as a native, local-first app. Every model call
happens in Rust through rig, so it works with OpenAI, Anthropic, Gemini, Mistral, xAI, DeepSeek, OpenRouter,
Groq, Together, Perplexity, Cohere, Moonshot, Z.ai, local Ollama or llama.cpp, or any OpenAI-compatible
gateway. Conversations, knowledge and settings stay on your computer; API keys live in the OS keychain.

**Values.** Cortex is free software (GPL-3.0) and local-first: your data lives in one folder on your
computer, in documented formats, and needs no account or server of ours. It has no telemetry. It talks only to
the model providers and services you set up, and to the update server unless you turn update checks off.

[docs/feature-parity.md](docs/feature-parity.md) compares it with Mistral Vibe screen by screen, item by item
from Vibe's changelog and documentation, and with Open WebUI, LibreChat, LobeHub, Onyx, Osaurus and OpenBot.

## What it does

**Work, Code and Agents**
- **Work**: chat, research and documents, with Fast or Think, a Claude-style mode menu (Auto, Accept edits,
  Plan, Ask; Shift+Tab), steering while a task runs (Enter) or queueing for after (Alt+Enter), Stop,
  suggested follow-ups, `/` commands, prompt `{{variables}}`, per-chat model settings, and LaTeX.
- **Code**: sessions bound to a folder. The model knows the branch, uncommitted files and `AGENTS.md`; Files,
  Changes (unified or split diff), Terminal (background commands) and Debug panels; commit and open a pull
  request.
- **Agents**: a workforce of agents drafted from one sentence, each with instructions, model and backup model,
  a notebook it keeps itself, tool policies (allowed, ask first, blocked), scheduled tasks, a monthly budget,
  and hand-offs between agents.

**Grounded answers**
- Web search with site favicons, hover cards (image, title, description) and a Sources panel.
- Libraries: keyword (BM25) retrieval, plus semantic search with any OpenAI-compatible embedding model
  (Ollama, LM Studio, OpenAI, Mistral), fused by rank; folders mirrored and kept in sync; photos and scans
  read by your model (OCR); cited with numbered footnotes.
- Web search keyless by default, or through SearXNG, Brave Search or Tavily.
- The assistant searches and reads your earlier chats; any chat can be attached to another as context.
- Knowledge: facts and pages the model saves and recalls when relevant; you can edit both.
- Deep research with parallel sub-agents, whose every step you can open.

**Work products**
- Canvases with versions, a Changes view and restore; mini apps that run sandboxed in a side panel with
  tabs; spreadsheets with several sheets (Excel in and out); Mermaid diagrams and Marp slides; a Preview /
  Code switch on all of them.
- Code interpreter (`run_code`: Python, JavaScript, Bash in a bubblewrap sandbox; code blocks in answers have
  Run and Download buttons), image generation, and voice: dictation, read-aloud and a hands-free voice
  conversation with any OpenAI-compatible, ElevenLabs or xAI speech service, or the system voice.
- On Linux, offline code tasks under bubblewrap can use installed Rust and Node tools, Cargo caches
  and executables from the local bin directory read-only. The personal home, credentials and network
  stay hidden. Foreground commands see Git history and a private index and branch; Cortex saves new
  objects, the index and the task branch after the command, with host hooks disabled. Headless runs
  leave commits on `cortex/headless-…` even when the temporary worktree is removed. Under Advanced
  in each repository, turn off copying ignored dependencies if they contain sensitive local data.

**Context and control**
- Skills (`/` or `@`), Workflows, Projects with shared context, Connectors to any MCP server (tools load on
  demand past 30), OpenAPI tool servers (each operation a tool), Instructions.
- Scheduled tasks on a timer or when new files arrive in a folder, with a calendar of planned and past runs.
- Computer use (off by default): the assistant sees the screen and clicks and types, each action under the
  approval mode.
- A local OpenAI-compatible API (off by default, this computer only, key required) so scripts and other apps
  can use the models set up here.
- Approvals that explain why they ask; hard-to-undo commands always ask; unattended runs cannot change
  anything unless allowed; an optional personal-data filter before cloud models.
- Context engineering: old tool results are cleared, long chats are summarized at 60% of the window, and a
  context view shows what fills it.

**Built to be used for years**
- Search everything ever said (Ctrl+K, which is also a command palette), pinned chats, archive, tags, branches.
- Daily backups, a 30-day trash, damage detection with restore, and an index that keeps a long history fast.
- Import from ChatGPT and Claude; export everything, a chat as Markdown or JSON, or as a single web page.
- Agents export and import as one file with their notebook and skills.
- Drafts stay with their chat across restarts; long pastes become attachments; messages can be deleted.

<p align="center">
  <img src="docs/screenshots/sources-panel.png" alt="Sources panel" width="420">
  <img src="docs/screenshots/agent-page.png" alt="An agent with its budget and notebook" width="420">
</p>

## Keyboard shortcuts

| Keys | Action |
|---|---|
| Ctrl+K | Command palette and search |
| Ctrl+N | New chat |
| Ctrl+1 … 9 | Open the chats in the sidebar |
| Ctrl+Shift+1 / 2 / 3 | Work / Code / Agents |
| Ctrl+B | Toggle the sidebar |
| Ctrl+, | Settings |
| Shift+Tab | Next mode (Auto, Accept edits, Plan, Ask) |
| Up / Down, Ctrl+R | Earlier prompts, search earlier prompts |
| Ctrl+O | Fold or unfold all activity |
| Enter / Alt+Enter while a task runs | Steer it now / queue the message for after |
| `/` | Commands (/new, /temporary, /model, /voice, /fork, /context, /settings, /export) and skills |

## Providers and keys

Add providers in **Settings → Providers & models**: keys go to the OS keychain, or come from the provider's usual
environment variable (`OPENAI_API_KEY`, `XAI_API_KEY`, …). A base URL points a provider at a proxy or compatible
gateway. Speech-to-text and text-to-speech engines are set separately in **Settings → Audio**.

## How it is built

```
webview/pages/app/   TypeScript UI (no framework), in folders: core, ui, shell, chat, canvas, pages, settings
        ↕  Tauri IPC (generated command list, per-file permissions) and chat://event streams
src-tauri/src/chat/  Rust chat engine on rig, in layers: storage → models, grounding, toolkit → turn, automation → commands
src-tauri/crates/    the AI core that needs no window: agent loop, retrieval, traces, WASM sandbox
```

[docs/architecture.md](docs/architecture.md) maps every folder, the layering rule, where each data file
lives, and the steps for adding a command, a tool, a connector or a setting.
[CONTRIBUTING.md](CONTRIBUTING.md) has the checks to run and the conventions reviews hold to.

## Platforms

| Platform | Package |
|---|---|
| macOS | Universal (Apple silicon and Intel) `.dmg` |
| Windows | `.msi` and `-setup.exe` installer |
| Linux | `.deb` and `.rpm` (Ubuntu 24.04+, Fedora 40+), AppImage, and a Flatpak for any distribution |

## Developing

### Prerequisites

| Tool | Version |
|---|---|
| [Node.js](https://nodejs.org/) | 22 |
| [Rust](https://rustup.rs/) | stable (2021 edition) |

You also need the [Tauri prerequisites](https://tauri.app/start/prerequisites/) for your platform (WebKitGTK
on Linux, WebView2 on Windows).

Optionally, enable the pre-push hook (type check and unit tests):

```bash
git config core.hooksPath .githooks
```

### Running

```bash
npm install
npm run dev
```

Cortex needs no account. On first start, add a provider in **Settings → Providers & models**, or download a
built-in model in **Settings → Providers → Built-in models** to run one on this computer.

### Dev loop

- Rust changes hot-restart the app.
- TypeScript changes do not: there is no frontend dev server, and esbuild runs once at startup. After editing a
  `.ts` file, rebuild the bundles with `npm run build:webview` and reload the window.

## Testing

```bash
npm run typecheck && npm run lint && npm test                           # TypeScript
cargo test --manifest-path src-tauri/Cargo.toml --features test-utils   # Rust unit and integration tests
```

[CONTRIBUTING.md](CONTRIBUTING.md) lists every check CI runs.

## Building

On macOS, build an ad-hoc signed app with:

```bash
APPLE_SIGNING_IDENTITY="-" npm run build
```

On Linux and Windows, `npm run build` is enough. For a Flatpak, build the `.deb` and run
`scripts/build-flatpak.sh` on it (docs/releasing.md).

Bundles land in `src-tauri/target/<target>/release/bundle/`. The executable is named `cortex-desktop`
(`cortex-desktop.exe` on Windows); the app's displayed name is `Cortex`.

## Config and data storage

| Platform | Config directory |
|---|---|
| macOS | `~/Library/Application Support/io.github.morgadoo.cortex-desktop/` |
| Windows | `%APPDATA%\io.github.morgadoo.cortex-desktop\` |
| Linux | `~/.config/io.github.morgadoo.cortex-desktop/` |

```
settings.json                            shortcut, launch at startup, settings hotkey
accounts/<UserID>/settings.json          filesystem roots, write flag, shell flag
accounts/<UserID>/mcp_servers.json       MCP server definitions
accounts/<UserID>/connector_state.json   enable flags, per-tool approval policies
accounts/<UserID>/mcp_tools/             cached tool lists per MCP server id
```

The native app keeps its data under `chat/` in the same folder:

```
chat/conversations/        one JSON file per conversation (rig's message history, with a format version)
chat/index/                the search index: sidebar rows and searchable text, rebuilt if deleted
chat/backups/<date>/       each conversation as it was before its first change of the day; 30 days
chat/trash/                deleted conversations, restorable for 30 days
chat/artifact-store/       artifacts (canvases and mini apps): one folder each, versions as blobs
chat/sandbox/              code-run workspaces
chat/agents/<id>/          each agent's notebook
chat/favicons/, previews/  cached site icons and link previews
chat/*.json                projects, knowledge, agents, tasks, providers, audio and other settings
```

Secrets (provider keys, OAuth tokens, API keys, MCP server credentials) are stored in the OS keychain under the
service `io.github.morgadoo.cortex-desktop`.

### Resetting MCP setup

To wipe **all** MCP setup for one Cortex account, quit Cortex first, then:

1. In **Settings → Connectors**, use **Reset** on each catalog MCP server (or **Remove** on custom ones).
2. Delete or empty `accounts/<UserID>/mcp_servers.json`.
3. Optionally, delete `accounts/<UserID>/mcp_tools/` and trim `connector_state.json` for a clean slate.
4. In your keychain (Keychain Access on macOS), search for `io.github.morgadoo.cortex-desktop` and delete entries whose
   account starts with `connector:<UserID>:mcp-`.

The community Zendesk MCP server also stores its **own** OAuth token on disk, outside Cortex's keychain. After
removing the connector, clear those files if you need a full re-login; see
[fruggr/zendesk-mcp-server `OAUTH_TOKEN_FILE`](https://github.com/fruggr/zendesk-mcp-server/blob/main/docs/configuration.md#oauth_token_file).

### Uninstalling

To remove a local install and its data:

```bash
./src-tauri/scripts/uninstall.sh          # --dry-run to preview, --yes to skip the prompt
```

## Releasing

Tagging a version runs the release workflow, which builds, signs and publishes every package; see
[docs/releasing.md](docs/releasing.md).

## License

Cortex is licensed under the [GNU General Public License v3.0](LICENSE). It is not affiliated with Mistral AI or
Proton AG; Mistral Vibe is the design reference, and the project began as a fork of Proton's Lumo Desktop.
[NOTICE](NOTICE) says what Cortex takes from [Lumo Desktop](https://github.com/ProtonLumo/lumo-desktop), when the
changes began and where the source is; the app shows the same notices under About Cortex.
