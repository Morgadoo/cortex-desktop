# Network

Every place Cortex can reach the network, why, who turns it on, and whether Privado stops it.
The promise is that your data stays on this computer and nothing leaves without you having set
it up. This page is how that promise is checked: `python3 scripts/check-network.py` fails when
the code gains a destination that is not listed here (see "Adding a destination" below).

Cortex sends no telemetry, no crash reports and no usage counts. Logs and diagnostics stay on
this computer until you export them yourself.

"Privado" is the model picker's switch "Privado (no computador)". When it is on, conversations
are answered only by a model on this computer. It is not an offline mode: the "Privado" column
says which connections it stops.

## What the app connects to

| Destination | Why | Who sets it up | Privado |
|---|---|---|---|
| Cloud model services | Chat replies, reading images, checking a key, scheduled agents, the Decisor's and the reviewer's cloud models, evals | You: a key in the welcome or in Settings → Model | Stopped: a model here answers, or nothing does |
| Speech services | Dictation and reading aloud, over HTTP or a WebSocket | You, in Settings → Model | Not stopped |
| Image and video services | Making images and videos, including an image server you run | You, in Settings | Not stopped |
| Embedding and reranking services | Library search with a cloud model instead of the built-in one | You, in Settings | Not stopped |
| Vector database | Keeping library vectors in a Qdrant server | You give its address | Being fixed separately |
| Document extraction server | Reading scans and complex files with a server you run | You give its address | Not stopped |
| Keyless web search: `www.bing.com`, `html.duckduckgo.com` | The `web_search` tool, when no engine is chosen | Default, when web search runs | Not stopped |
| Chosen web search: `api.search.brave.com`, `api.tavily.com`, a SearXNG address | The `web_search` tool | You, in Ligações → Web search | Not stopped |
| Web pages | Reading a page or a source, saving a page to a library, and the icon and preview of an answer's sources | You, or the assistant from a source in a chat | Not stopped |
| `huggingface.co` | Downloading built-in models | You, when you download one | Not stopped; nothing of yours is sent |
| `github.com` (llama.cpp releases) | Downloading the pinned `llama-server` the first time a built-in model runs (not in the Flatpak, which has it) | You, by using a built-in model | Not stopped; nothing of yours is sent |
| `github.com` (Cortex releases) | Looking for a newer version, and downloading it | You: off until you turn it on (the welcome asks once; Settings → Updates), or "Check now" | Automatic checks stopped; a check you ask for runs |
| `raw.githubusercontent.com` | Installing a skill from a GitHub address | You give the address | Not stopped |
| Connectors, such as the catalog's `mcp.atlassian.com`, `mcp.platform.opentargets.org`, `gitea.com`, `codeberg.org`, `homeassistant.local` | Tools of a service you connect (MCP or OpenAPI) | You, in Ligações | Not stopped |
| Email servers | Reading and sending mail (IMAP, SMTP) | You, in Ligações → Email | Not stopped |
| Calendar links | Reading a calendar's ICS link | You give the link | Not stopped |
| Feeds | Reading RSS and Atom feeds | You subscribe; never at startup | Not stopped |
| Webhooks | Posting a task's result to an address | You give the address | Not stopped |
| Chat platforms: `api.telegram.org`, `slack.com`, `discord.com` | Talking to Cortex from Telegram, Slack or Discord, and approvals from Telegram | You, with a bot token | Telegram approvals leave out the content |
| Agent machines | Programs in an agent's machine, through the app's proxy, to the domains on that machine's list (its browser searches with DuckDuckGo); building its image pulls from `registry.fedoraproject.org` and Fedora's mirrors | You turn a machine's network on and list its domains | Not stopped |
| Script tools | A WebAssembly tool's HTTP calls, to the hosts it declares and never to private addresses | You install the tool | Not stopped |
| Programs Cortex starts | A coding agent to its own service, `git` to a repository's remote, `podman` to a registry | You, by setting them up | Not stopped; the program decides |
| DNS | Every name above is looked up with the system's resolver | Follows the rows above | Follows the rows above |

## Links you open

These open in your browser when you click them. The app itself does not connect.

| Destination | Why |
|---|---|
| A provider's key page | "Where do I get a key?" in the welcome and in Settings |
| `sheets.new` | Opening a table in a new online spreadsheet |
| Pull request pages: `github.com`, `bitbucket.org` and your other remotes | "Open a pull request" in Code |
| `github.com` (project pages) | About Cortex |

## This computer and its network

| Destination | Why |
|---|---|
| `localhost`, `127.0.0.1` | Models on this computer (`llama-server`, Ollama, LM Studio), the local API, the agent's live screen, the browser extension |
| This computer's address on your network, port 8485 | Share links: others on your network open a page you shared, while it is shared |

The window itself reaches nothing outside the app: its Content-Security-Policy (`tauri.conf.json`)
allows the app's own pages and `127.0.0.1` only. Mini apps run with no network at all
(`canvas::APP_CSP`): Chart.js and D3 are built in and served by the app, and pages use the
system's fonts.

## Names that are not addresses

Some addresses in the code are never contacted.

| Destination | Why |
|---|---|
| `www.w3.org`, `json-schema.org` | Names of formats (XML namespaces, a JSON Schema version) |
| Example addresses | Placeholders in fields, such as `https://hooks.slack.com/…`, and examples in instructions to the model, such as `www.rust-lang.org` |

## Adding a destination

1. Add a row to the right table above. Name the service the way the app's settings do; for model
   providers, add to "Cloud model services" or the other generic rows rather than one row each.
2. Add each host the code names to `docs/network-hosts.txt`, with the first column of its row.
3. If a new file opens connections itself (an HTTP client, a WebSocket, a socket), add its path to
   `scripts/check-network-clients.txt`.
4. Run `python3 scripts/check-network.py`.

Hosts reserved for examples (`.example`, `.test`, `.invalid`, `example.com`) and this computer
(`localhost`, `127.0.0.1`) need no line. Comments and tests are not checked.
