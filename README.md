<p align="center">
  <img src="src-tauri/icons/icon.png" alt="Cortex" width="128" height="128">
</p>

<h1 align="center">Cortex Desktop</h1>

<p align="center">
  One free, local-first app to chat with AI, organise your work in projects,<br>
  hand tasks to agents and, if you code, run coding tasks side by side.<br>
  Works with a model on your own computer or any provider you choose.<br>
  Linux · GPL-3.0
</p>

<p align="center">
  <img src="docs/screenshots/home.png" alt="The Today screen in the light and dark themes: the message box, what needs you, what is working, and today's tasks" width="860">
</p>

---

Cortex is a desktop app for everyday work with AI. Ask a question, plan a trip, write a letter, keep a
project's tasks and notes together, or let an agent do a job every morning while you do something else.
It runs a model on your own computer, or talks to the provider you set up: OpenAI, Anthropic, Google
Gemini, Mistral, xAI, DeepSeek, OpenRouter, Groq, Together, Perplexity, Cohere, Moonshot, Z.ai, Ollama, LM
Studio, llama.cpp or any OpenAI-compatible service.

It is simple by default. A new person sees a few clear choices; everything else waits behind
**Show advanced options**.

**Values.** Cortex is free software (GPL-3.0) and local-first: your data lives in folders on your
computer, in documented formats, and needs no account or server of ours. It has no telemetry. It connects to
the model providers and services you set up, and to others only for what you use: web search (Bing, DuckDuckGo
and Wikipedia, unless you choose an engine), the pages it reads, and models you download (Hugging Face). It
looks for updates only if you turn that on or ask. [docs/network.md](docs/network.md) lists every connection.

<p align="center">
  <img src="docs/screenshots/demo.gif" alt="Typing a question on the Today screen; the answer, a table of dinners, streams in" width="760">
</p>

## What you can do

**Chat.** Ask anything and get a clear answer, with tables, lists and formulas. Each chat gets a short
title and a few suggested follow-ups, and you can search every chat later with Ctrl+K. You can stop an
answer, edit your question, or add a message while it is still working.

**Today.** The home screen shows what needs you, what is working, the tasks due today and your active
projects, below the message box.

**Private.** Turn on Private and only a model on this computer answers; the message box names it. If no
local model is ready, your message waits. Turning Private off never sends it for you. Some things can still use
the network, when you choose them: downloading a model, web search if you allow it in Private, **Check now** for
updates, and programs of their own that you connect ([docs/network.md](docs/network.md)).

**Projects.** A project keeps the chats, tasks, notebook, decisions, files and instructions of one piece
of work together. Tasks can have a due date and a reminder, and one of them is the next step. What one
chat decides, the other chats of the project know.

<p align="center">
  <img src="docs/screenshots/chat.png" alt="A chat inside the Lisbon trip project: a three-day plan as a table, with tips" width="860">
</p>

**Documents and other work.** When you ask for a document, a presentation, a sheet, a diagram or a small
app, it opens in a panel beside the chat. You can edit it, go back to an earlier version and export it
(Word, PDF, Markdown). Everything you made is in **Library → Artifacts**.

<p align="center">
  <img src="docs/screenshots/document.png" alt="A packing list written by the assistant, open in the side panel" width="860">
</p>

**Agents and routines.** Describe an agent in one sentence and Cortex sets it up in three steps: what it
does, what it needs, and when it runs. A routine runs on a schedule, and its result arrives as a chat. If
a run fails, it says so and why. An agent can also have its own computer: a desktop in a container on this
PC, whose screen you can watch and take over. **Activity** lists what needs you, what is working and what
ended, including runs started from the terminal.

<p align="center">
  <img src="docs/screenshots/agent-wizard.png" alt="The New agent dialog: describe the agent in one sentence, or start from a ready-made one" width="560">
</p>

**You stay in charge.** Anything that changes your files, runs a command or acts on its own asks first,
in plain words, and says what it can and cannot reach. Hard-to-undo actions always ask. You can allow a
tool once, always, or not at all.

<p align="center">
  <img src="docs/screenshots/approval.png" alt="A card asking to run a command, explaining that it runs in the task's sandbox with no network" width="620">
</p>

### For programmers: Code

Turn on **I'm a programmer** in Settings → Profile (or show advanced options) and Code appears in the
sidebar. Add a repository and start several tasks at once. Each works in its own git worktree and branch,
so tasks never touch each other or your checkout, and their commands run in a sandbox. The board shows
each task as queued, working, needing you, to review or completed. From the task you review the diff,
commit, open a pull request, merge and clean up; restore points let you go back.

On Linux the sandbox is bubblewrap with no network. Inside it a task can build and test with your
installed Rust and Node tools and its copied dependencies, and commit to its own branch; your home,
credentials and other branches stay out of reach, and Cortex checks every commit before taking it.

<p align="center">
  <img src="docs/screenshots/code-board.png" alt="The board of a repository: one task working, one waiting for an approval, one to review" width="860">
</p>

<p align="center">
  <img src="docs/screenshots/code-changes.png" alt="The Changes view of a task: the files changed and a unified diff, with Commit all and Open PR" width="760">
</p>

### And more

- **Models by profile:** Fast, Balanced or Smart, or Automatic, which picks one for each message and says
  why. Built-in models download and run on this computer with the bundled `llama-server`.
- **Grounded answers:** web search (keyless, or SearXNG, Brave or Tavily) with a Sources panel; file
  libraries searched by keyword and by meaning, cited with footnotes; photos and scans read by your model.
- **Memory:** facts and pages the assistant saves and recalls. You can see, edit and delete them in
  **Library → Memories**.
- **Connections:** email, calendars, files, RSS feeds, Home Assistant, Gitea, Forgejo, any MCP server and
  OpenAPI tool servers. Their tools load only when needed.
- **Voice:** dictation, read-aloud and a hands-free conversation, with a local or online speech service.
- **Code interpreter:** Python, JavaScript and Bash in a sandbox, with Run buttons on code in answers.
- **Built to last:** daily backups, a 30-day trash, import from ChatGPT and Claude, and export of your
  chats, projects, agents, tasks, knowledge, skills and libraries. From version 1, a stored format changes
  only with a tested migration ([docs/data-formats.md](docs/data-formats.md)).
- **For other programs:** a command line (below) and an optional local OpenAI-compatible API (off by
  default, this computer only, key required).
- **Comfortable to use:** light, dark or system theme, text size, zoom, high contrast and reduced
  transparency. The interface is in English, Portuguese, Spanish, French, German and Arabic.

[docs/feature-parity.md](docs/feature-parity.md) compares Cortex with Mistral Vibe, its first design
reference, screen by screen, and with Open WebUI, LibreChat, LobeHub, Onyx, Osaurus and OpenBot.

## Keyboard shortcuts

Every shortcut can be changed in **Settings → Shortcuts and keyboard**.

| Keys | Action |
|---|---|
| Ctrl+K | Command palette and search |
| Ctrl+Shift+F | Search everything (libraries, memories, chats, web) |
| Ctrl+N | New chat |
| Ctrl+1 … 9 | Open the chats in the sidebar |
| Ctrl+Shift+1 / 2 / 3 / 4 | Chat / Projects / Code / Agents |
| Ctrl+B | Show or hide the sidebar |
| Ctrl+, | Settings |
| Shift+Tab | Next approval mode, in the message box |
| Ctrl+R | Search earlier prompts, in the message box |
| Ctrl+O | Fold or unfold all activity |
| Enter / Alt+Enter while a task runs | Steer it now / queue the message for after |
| `/` | Commands and skills |

## Command line

The same program answers in a terminal, with no window. Runs started this way show live in the app's
**Activity**.

```bash
cortex-desktop -p "What is on my calendar tomorrow?"      # answer on standard output, then exit
echo "Summarise: …" | cortex-desktop -p - --model openai/gpt-5-mini
cortex-desktop chat                                       # a chat in the terminal
cortex-desktop -p --code ~/src/app --task-file fix.md     # one code task, in a temporary worktree
cortex-desktop config check                               # can every settings file be read?
```

An ordinary print run uses read-only tools and discards its temporary conversation. `--max-turns`, `--max-tokens`,
`--max-price` and `--time-limit` limit it; `--output-dir` writes a report.

Open **Agents → Activity** to stop a terminal run, guide its next step or queue a follow-up
in terminal chat. `--no-record` keeps the run out of Activity. Print runs decline approval
requests by default. Add `--ask` to answer in the app or interactive terminal; the first
answer wins. `--ask-wait 60` changes the default 900-second deadline to one minute.
Turn off **Answer terminal approvals in the app** in advanced settings to answer only in the terminal.

## Providers and keys

Set up a model in **Settings → Model**: download one to run on this computer, or add a provider. Keys go to
the system keyring, or come from the provider's usual environment variable (`OPENAI_API_KEY`,
`XAI_API_KEY`, …). A base URL points a provider at a proxy or a compatible gateway.

## Install

Cortex 1 is for **Linux**: a `.deb` and an `.rpm` (Ubuntu 24.04+, Fedora 40+), an AppImage
(Ubuntu 24.04+, Debian 13+, Fedora 40+, or another with glibc 2.39), and a Flatpak for any distribution. Every package includes `llama-server`, so Private works without a network right after
installing. Windows and macOS builds are not signed yet; they will come later.

The Flatpak does not update by itself. For a new version, download `Cortex.flatpak` from the
[releases page](https://github.com/Morgadoo/cortex-desktop/releases) and install it over the old one, the same
way as the first time: `flatpak install Cortex.flatpak`. Your chats and settings stay.

## Developing

### Prerequisites

| Tool | Version |
|---|---|
| [Node.js](https://nodejs.org/) | 22 |
| [Rust](https://rustup.rs/) | stable |

You also need the [Tauri prerequisites](https://tauri.app/start/prerequisites/) for Linux (WebKitGTK).

Optionally, enable the pre-push hook (type check and unit tests):

```bash
git config core.hooksPath .githooks
```

### Running

```bash
npm install
npm run dev
```

Cortex needs no account. On first start, a short welcome helps you choose a model on this computer or a
service. You can skip it and look around first.

### Dev loop

- Rust changes hot-restart the app.
- TypeScript changes do not: there is no frontend dev server, and esbuild runs once at startup. After editing a
  `.ts` file, rebuild the bundles with `npm run build:webview` and reload the window.

## How it is built

```
webview/pages/app/   TypeScript UI (no framework), in folders: core, ui, shell, chat, canvas, pages, settings
        ↕  Tauri IPC (generated command list, per-file permissions) and chat://event streams
src-tauri/src/chat/  Rust chat engine on rig, in layers: storage → models, grounding, toolkit → turn, automation → commands
src-tauri/crates/    the AI core that needs no window: agent loop, retrieval, artifacts, traces, sandbox
```

Every model call happens in Rust through [rig](https://rig.rs), inside a [Tauri](https://tauri.app) app.
[docs/architecture.md](docs/architecture.md) maps every folder, the layering rule, where each data file
lives, and the steps for adding a command, a tool, a connector or a setting.
[CONTRIBUTING.md](CONTRIBUTING.md) has the checks to run and the conventions reviews hold to.

## Testing

```bash
npm run typecheck && npm run lint && npm test                           # TypeScript
cargo test --manifest-path src-tauri/Cargo.toml --features test-utils   # Rust unit and integration tests
e2e/user-journeys/run.sh ci                                             # the real app, driven like a user
```

The user journeys run the app on a virtual display against a local test model, with no network and no
keys ([e2e/user-journeys/README.md](e2e/user-journeys/README.md)). [CONTRIBUTING.md](CONTRIBUTING.md) lists
every check CI runs.

## Building

```bash
npm run build
```

Bundles land in `src-tauri/target/release/bundle/`. For a Flatpak, build the `.deb` and run
`scripts/build-flatpak.sh` on it ([docs/releasing.md](docs/releasing.md)). The executable is named
`cortex-desktop`; the app's displayed name is `Cortex`.

## Config and data storage

Your chats and settings live in `~/.config/io.github.morgadoo.cortex-desktop/`. Downloaded models and the
working copies of code tasks are in the folder of the same name in `~/.local/share/`, and what can be made again
is in the one in `~/.cache/`. The Flatpak keeps all three in `~/.var/app/io.github.morgadoo.cortex-desktop/`.

In the first folder, each chat is one JSON file under `chat/conversations/`; artifacts, projects, agents,
backups (30 days) and the trash sit beside them.
`data-format.json` records the version of each stored format, and
[docs/data-formats.md](docs/data-formats.md) describes every file.

Secrets (provider keys, OAuth tokens, API keys, MCP server credentials) are stored in the system keyring
under the service `io.github.morgadoo.cortex-desktop`.

### Resetting MCP setup

To wipe **all** MCP setup for one Cortex account:

1. In **Connections**, use **Remove** on each MCP server, then quit Cortex.
2. Delete or empty `accounts/<UserID>/mcp_servers.json`.
3. Optionally, delete `accounts/<UserID>/mcp_tools/` and trim `connector_state.json` for a clean slate.
4. In your keyring (for example GNOME Passwords), search for `io.github.morgadoo.cortex-desktop` and delete
   the entries whose account starts with `connector:<UserID>:mcp-`.

### Uninstalling

First save what you want to keep: **Settings → Profile → Export all data**, and push or commit the work of code
tasks. Then quit Cortex, and remove the app the way you installed it: `sudo apt remove cortex`,
`sudo dnf remove cortex`, `flatpak uninstall io.github.morgadoo.cortex-desktop`, or delete the AppImage.

Your data stays until you delete it. On Linux, this shows the folders and asks before it deletes them, then asks
about the keys in your keyring:

```bash
./src-tauri/scripts/uninstall.sh          # --dry-run only shows what there is
```

Without the repository, delete the folders named in [Config and data storage](#config-and-data-storage), then
search your keyring app for `io.github.morgadoo.cortex-desktop` and delete what it finds. The containers of agents
with a computer of their own, and their volumes, stay until you remove them with Podman or Docker; their names
start with `cortex-agent-`.

## Releasing

Tagging a version runs the release workflow, which builds, signs and publishes the Linux packages; see
[docs/releasing.md](docs/releasing.md).

## License

Cortex is licensed under the [GNU General Public License v3.0](LICENSE). It is not affiliated with Mistral AI or
Proton AG; Mistral Vibe was the first design reference, and the project began as a fork of Proton's Lumo Desktop.
[NOTICE](NOTICE) says what Cortex takes from [Lumo Desktop](https://github.com/ProtonLumo/lumo-desktop), when the
changes began and where the source is; the app shows the same notices under About Cortex.
