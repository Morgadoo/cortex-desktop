# Network

Every place Cortex can reach the network, why, who turns it on, and whether Privado stops it.
The promise is that your data stays on this computer and nothing leaves without you having set
it up. This page is how that promise is checked: `python3 scripts/check-network.py` fails when
the code gains a destination that is not listed here (see "Adding a destination" below).

Cortex sends no telemetry, no crash reports and no usage counts. Logs and diagnostics stay on
this computer until you export them yourself.

"Privado" is the Privacy switch "Privado (no computador)", linked from Model and the model picker. When it is on, nothing leaves
this computer: conversations are answered only by a model here, and what the app itself sends asks
one egress gate (`src-tauri/src/chat/models/egress.rs`) first, which lets through only this
computer (`localhost`, loopback addresses; an address on your network is another machine). A
blocked action says so, "Blocked by Private: …", with a link to the setting. Two exceptions,
both visible: downloading a built-in model, which sends nothing of yours and is how Privado gets
a model; and web search through the engine you chose, only when you turn on Settings → Model →
"In Private, allow internet search" (off by default; the composer's mark then reads "Private +
web search"). `scripts/check-network.py` fails when a file that connects in a way it knows does not ask
the gate. Programs of their own that Cortex starts are in the table.

If the model settings exist and cannot be read (a damaged file, or a missing key for encrypted
data), Privado counts as on: Settings and the composer's mark say so and why. A new profile starts
with it off. Privacy settings that cannot be read count as the stricter ones: the personal-data
filter is on and new artifacts are confidential.

Turning Privado on takes effect for every request that has not begun: one already sent finishes,
and so does a command that is already running with the network. A connection that stays open (live
speech, a messenger, a mail server, the proxy of an agent's machine) carries nothing more from the app, though it can
stay open for a while. The switch answers once the sessions of MCP servers elsewhere are closed. What changes in the
instant between the last look and the sending counts from the next request.

"This computer" is decided by the address a request really goes to. Ollama, LM Studio or
`llama-server` at another machine's address is a model elsewhere, for Privado, confidential
content, the personal-data filter, the activity log and prices alike. A server added as
"OpenAI-compatible" counts as elsewhere for a chat even at an address here, because it may pass
requests on. An address here is never reached through the system's proxy.

A chat that holds or refers to confidential content asks no model elsewhere for anything: not its
answer, nor a completion, a translation, an improvement, a title or the next questions. With no model
here, a message in it is not sent. A chat, a library or an artifact that cannot be read counts as
confidential, and what a request carries is looked up again before each try. A chat counts for what the person
refers to in it and for what its tools read, also when another chat, a search or a project uses it as a
source. What another agent or a worker is told counts for what it was made from. In a chat from before this
version, what the tools read is not known.

A messenger gets no more of the answer of such a chat, but one sentence that says to open it in Cortex. Read
aloud uses a voice of this computer for it. What you say there, and the sound of a file you attach, becomes
text only with a speech model on this computer: the same rule as for a message you write. With no model here,
Cortex keeps the recording and offers the download. The wake word and dictation in other apps belong to no
chat. They follow Privado only: with it off and a speech service elsewhere, what you say goes to it.

With "Hide personal data from cloud models" on, a model elsewhere gets placeholders in a chat's
messages, in the calls it makes to tools, and in what Cortex asks it beside the chat: its summary, its
title, its project card, the checks before an answer ends, a second opinion, a mini app's question and the
preview of your instructions. The setting is read right before each of these requests. The tool itself gets
what you wrote.

The filter does not cover these, which go as they are:

- What tools return, except what a program prints in a chat with attached files.
- The reasoning that a model wrote before the filter was on, when it goes back with the chat.
- What you ask another coding agent, such as Claude Code or Codex.
- Your question and your documents' text, when a search service elsewhere is set.
- The text for speech, images and video made elsewhere: placeholders would be read aloud or drawn.

HTTP requests go through one client (`src-tauri/src/chat/models/egress/send.rs`), or ask the same pass
(MCP). The gate is asked before each request, also for one that waited for a key, another try and every
redirect; mail, WebSockets and the machine's proxy ask before each write. The updater asks before the check
it makes at start. A redirect to another origin (scheme, host and port) is followed only by a read with no
body, no query and no key or header of its own, except the one that asks for part of a file, and no request
tells a server which address it came from.

A key is kept with the server it was given for, and goes nowhere else: over HTTPS, or to this
computer. Changing the address of a service removes its key, and Settings asks for one.

## What the app connects to

| Destination | Why | Who sets it up | Privado |
|---|---|---|---|
| ACP catalogue: `cdn.agentclientprotocol.com`, `github.com`, `release-assets.githubusercontent.com`, `objects.githubusercontent.com` | List agents and fetch verified platform binaries. External npx and uvx launchers may fetch packages when used. | You open the catalogue and separately confirm each agent | Catalogue and downloads stopped; external processes have their own network access |
| Cloud model services | Chat replies, requests other apps make through the local API, reading images, checking a key, scheduled agents, the Decisor's and the reviewer's cloud models, evals; the models a server you added by address lists, and the context size your own Ollama, LM Studio or `llama-server` loaded a model with (asked when you send a message) | You: a key in the welcome or in Settings → Model. In the welcome, Fetch models checks the entered compatible address with a new key, without redirects or fallback. | Stopped: a model here answers, or nothing does; testing one in Settings is refused too |
| Mistral: `api.mistral.ai` | Checking a key or refreshing models retrieves the account model list. Manual dictation, approved audio attachments, preset voice lookup and manual reading can use the same key at the official endpoint. | You verify or refresh in Setup or Settings → Model. Choose voice functions separately in Settings → Voice. | Stopped |
| Speech services | Dictation and reading aloud, over HTTP or a WebSocket | You, in Settings → Voice | Stopped, unless the server is on this computer; the built-in Whisper works, and takes over when it is here |
| Image and video services | Making images and videos, including an image server you run | You, in Settings | Stopped, unless the server is on this computer |
| Animation renderer: `registry.npmjs.org`, `storage.googleapis.com` | Downloading HyperFrames and the Chrome build it draws with, once, into the app's folder; only in a build with `media-extra`. Every package is fixed with its checksum (`src-tauri/assets/animation/package-lock.json`) and npm runs none of their install scripts. The render that follows has no network, with Privado on or off: in the sandbox the page or scene reaches nothing, not even this computer's own servers. Without a sandbox it asks each time and can reach the network | The first HTML animation in a chat | Download stopped; a renderer already here works, in the sandbox only. Without a sandbox nothing is rendered. Settings that cannot be read count as Privado on |
| Packages for isolated commands: `registry.npmjs.org`, `pypi.org`, `files.pythonhosted.org`, `index.crates.io`, `static.crates.io` | The package store fetches what an isolated command asks for: what the registry says of a package, and its files. Each request is made by Cortex, with the name of the package, `Cortex/<version>` and nothing of the command's; a key or password that a tool sends is dropped. Registries see which packages are asked for | Nobody yet: no released build has the store. A debug build has it with `CORTEX_PACKAGE_STORE`, on Linux | Stopped: only stored packages are used, and the command's result says how old the registries' answers are. The same for a chat with confidential content |
| Public video hosts and their media servers | Installed yt-dlp retrieves metadata, subtitles and, if needed, media for video analysis. Speech recognition runs locally. | You approve the URL before retrieval | Stopped |
| Embedding and reranking services | Library search with a cloud model instead of the built-in one; one elsewhere never gets a passage of a confidential library, nor the question of a chat that holds or refers to confidential content; both are found by their words | You, in Settings | Stopped, unless the server is on this computer; the built-in models work |
| Vector database | Keeping library vectors and their text in a Qdrant server; one elsewhere never gets a confidential library, nor the question of a confidential chat, and each copy to it is in the activity log | You give its address, and confirm once that it is elsewhere | Stopped for a Qdrant elsewhere: libraries are searched on this computer; one on this computer keeps working |
| Document extraction server | Reading scans and complex files with a server you run; one elsewhere never gets a document of a confidential library, which this computer reads instead | You give its address | Stopped, unless the server is on this computer |
| Keyless web search: `www.bing.com`, `html.duckduckgo.com` | The `web_search` tool, when no engine is chosen | Default, when web search runs | Stopped, unless "In Private, allow internet search" is on |
| Keyless web search, second try: `*.wikipedia.org` (Wikipedia's Action API, `/w/api.php`) | The words of a `web_search` whose Bing and DuckDuckGo pages gave nothing usable: one edition (the language of the query, else of the interface), then at most one more, one request at a time, identified as `Cortex/<version>` and nothing else | Default, only while no engine is chosen | Never asked while Privado is on, also with "In Private, allow internet search" |
| Chosen web search: `api.search.brave.com`, `api.tavily.com`, a SearXNG address | The `web_search` tool | You, in Ligações → Web search | Stopped, unless "In Private, allow internet search" is on; a SearXNG on this computer works |
| Web pages | Reading a page or a source, saving a page to a library, and the icon and preview of an answer's sources (see "When a site's icon or a page's preview is fetched") | You, or the assistant from a source in a chat | Stopped, also with internet search allowed: a source keeps its letter as icon, and its card says why there is no preview |
| Web pages in your own browser (`browser_view`, `browser_act`) | The assistant opens a page in the Chrome, Chromium, Edge or Brave you have, with that agent's own profile, and reads or uses it. Only `http` and `https` pages, for the first address and each one after it; never a file of this computer | The assistant, in a chat; using a page asks first, and "Always allow" covers that site in that chat (see "What an allowed site or program can still do") | Stopped, unless the page is on this computer. Then the browser itself reaches only this computer, whatever the page asks for, and uses a separate profile without the agent's sign-ins. Settings that cannot be read count as Privado on. If you turn it on while a page is in use, the next address or page outside is refused, but a page of this computer already open keeps its network until that call ends |
| `huggingface.co` | Downloading built-in models | You, when you download one or first start local chat dictation without Whisper installed | Allowed: nothing of yours is sent, and Privado needs a model here |
| `github.com` (llama.cpp releases) | Downloading the pinned `llama-server` the first time a built-in model runs, only when the app has no copy of its own: every package includes it, so this is for a development build or an install that lost it | You, by using a built-in model | Allowed: nothing of yours is sent |
| `github.com` (Cortex releases) | Looking for a newer version, and downloading it. A Flatpak only looks, when you turned the checks on | You: off until you turn it on (the welcome asks once; Settings → Updates), or "Check now" | Automatic checks stopped; a check you ask for runs |
| `raw.githubusercontent.com` | Installing a skill from a GitHub address | You give the address | Stopped |
| Connectors, such as the catalog's `mcp.atlassian.com`, `mcp.platform.opentargets.org`, `gitea.com`, `codeberg.org`, `homeassistant.local` | Tools of a service you connect (MCP or OpenAPI) | You, in Ligações | Stopped, signing in included, unless the server is on this computer. Turning it on closes the open sessions with servers elsewhere, and nothing more is sent over them; a local (stdio) MCP server is a program here (see "Programs Cortex starts") |
| Email servers | Reading and sending mail (IMAP, SMTP) | You, in Ligações → Email | Stopped, unless the server is on this computer |
| Calendar links | Reading a calendar's ICS link | You give the link | Stopped |
| Feeds | Reading RSS and Atom feeds | You subscribe; never at startup | Stopped |
| Webhooks | One POST when a routine's run ends: its title and ids, how it ended and, for a verified run, the final answer (see "What a routine's webhook gets") | You give the address | Stopped (noted in the log), unless the address is on this computer |
| Chat platforms: `api.telegram.org`, `slack.com`, `discord.com` | Talking to Cortex from Telegram, Slack or Discord, and approvals from Telegram (see "What an approval in Telegram shows") | You, with a bot token | Stopped |
| Agent machines | Programs in an agent's machine, through the app's proxy, to the domains on that machine's list (its browser searches with DuckDuckGo); building its image pulls from `registry.fedoraproject.org` and Fedora's mirrors | You turn a machine's network on and list its domains | The proxy reaches nothing outside this computer, and no image is built; one already here works |
| Container images for code: `registry.fedoraproject.org`, or the registry of the image you named | The image that the commands of a code task run in, once, and preparing the isolated space for code | You, by running code tasks with Podman, or with "Prepare the space" | Nothing is downloaded or built, and the chat says so; an image already here works, else commands run under bubblewrap |
| Isolated code | Commands of a code task or a Code folder, and code an agent runs, to any address | You allow the network in the agent's or the code tasks' settings | No network, whatever those settings say, and the chat says so. A command you approve to run outside the isolation keeps this computer's network |
| Script tools | A WebAssembly tool's HTTP calls, to the hosts it declares and never to private addresses | You install the tool | Stopped: the tool runs without its hosts |
| Code task status (`task_status.rs`) | Git fetch of the default branch and PR heads via the configured forge CLI | Listing tasks in registered repositories, at most once every three minutes per repository | Remote checks stopped; local history stays available |
| Programs Cortex starts | A coding agent to its own service, `git` to a repository's remote, `git-lfs` to the same server when a push holds files it keeps (to another one only after you allow it), a local MCP server to its service. One started by a package runner (`npx`, `uvx`), as the catalog's Chrome DevTools is, also downloads its package from the npm or PyPI registry | You, by setting them up | A coding agent picked by name is refused; for the others the program decides, outside the gate |
| DNS | Every name above is looked up with the system's resolver | Follows the rows above | Follows the rows above |

## When a site's icon or a page's preview is fetched

A short link in an answer, the card over it, the Sources button and the Sources panel show a site's
icon. The card and the panel can also show a preview: the page's title, description and picture.
Cortex asks for them only when all of this holds:

- **The answer got something from there**: a result of its web search, a page that it opened or read,
  a video that it read, an item of a feed, or a passage or document of a library that was saved from a
  web page and shows its address (`webview/pages/app/chat/source-sites.ts`). In "Search everything",
  the web results on the page. For an icon the site is enough. For a preview it has to be that very
  page, as the rest of an address can carry something of yours. A link that the model only wrote, or
  that a worker or a connector named, is not enough.
- **It is not kept here already.** What is kept is shown without a request, and a site without an icon
  is not asked again for seven days.
- **Private is off.**
- **The address is not of this computer or its network.** Every address that the name leads to is
  checked, and the connection goes to those; a redirect and the picture of a preview are checked in the
  same way.
- **The system does not send the request through a proxy.** A proxy looks names up itself, so where
  they lead would not be known.

For an icon it asks the site for `/favicon.ico` and, if there is none, for its home page and the icon
named there, which can be at another address; the same again with `www.`. Each request ends after six
seconds, and reading stops at 200 KB for an icon and 256 KB for the page. A preview is read when the
pointer rests on the link, or when the panel opens with a source that has no description or only a
short title: each request ends after eight seconds, and reading stops at 512 KB for the page and
1.5 MB for the picture.

Any other link keeps the first letter of its site, its card shows the address, and it works as before.
In other places with links (documents, notes, a worker's report) nothing is asked.

## Confidential reads in chat turns

In both the window and CLI, once the model gate admits confidential or restricted content,
the turn treats subsequent model arguments as confidential, including summaries. The saved
chat flag carries this rule into later turns. The tool runner refuses email, MCP (including
read-only calls), web and vector searches, agent messages and other unlisted tools before
approval or execution. Project search uses local keywords without embedding or reranking
requests after a confidential read. Local chat, document, knowledge, memory, task-list and saved output
reads remain available under their usual permissions. A confidential memory or knowledge page goes
to a model elsewhere neither with the prompt, from a tool, in an answer from "Search everything", nor to
be improved. A model on this computer is told how many there are, and the
chat counts as confidential once it looks one up. A delegate can use the local parent
model instead of a remote model. It inherits the restriction. A worker or agent that reads
confidential material independently cannot return its answer to an unrestricted caller.

Tool hooks stop at the read: the result of the first confidential read already skips the
after-tool hook. A hook may have seen the initial request or tool arguments before the read.
The before-send hook also skips known confidential history and classified references detected
by routing. The window skips answer and turn-end hooks for a saved confidential conversation.

This boundary covers the turn engine. It does not recall calls already started, classify
arbitrary pasted text, isolate local model servers or control independent exports, app bridges,
connector discovery, local transcripts or other programs reading local files. A local model
means one classified as running here by the existing model policy.

## What a routine's webhook gets

A finished run makes at most one POST to the address on its routine. It follows no redirect and
is never repeated, and an address on this computer is reached without a proxy. Every notice has
the routine's id and title, the chat's id, the status and the time.

- **The final answer** goes only when the run was verified, no limit or failure ended it, the
  saved chat still ends with that same turn, the routine recorded that same run as its latest,
  and, for an agent, the report and every file it was to keep were published and read back.
  Tool calls, tool results, reasoning, the prompt and earlier messages are never included. An
  answer changed by your answer hook goes as changed; one the hook refused does not go.
- **Only how it ended** goes for any other run: failed, stopped at a limit, cancelled, steered
  while it ran, or followed by another message, and for a run where the model was kept from
  something confidential, since its answer may name it.
- **Nothing** goes when the chat is temporary or confidential, the run read confidential or
  restricted content, its results take such a classification, the results of an agent's run
  cannot be read back, or the run, the routine, its agent or its address is not the one that
  started (one of them was edited or removed meanwhile). Settings that cannot be read count as a
  reason not to send.

## What an approval in Telegram shows

With "Ask for approval through the messenger" on, a card for a step goes to the paired accounts
with the agent's name, the chat's title and the name of the tool, and never with what the step
would send. One card says more: a step of a chat that was started from Telegram, with "Allow
irreversible actions from the messenger" on too. It goes only to the chat that asked, with every
argument in full (for an email, who receives it, the subject and the text), because a yes needs
to know what it says yes to. The message carries no buttons and says to open the app when the
chat is confidential, when an argument holds a secret or characters that cannot be seen, or when
the text does not fit in one message.

## Links you open

These open in your browser when you click them. The app itself does not connect.

| Destination | Why |
|---|---|
| A provider's key page | "Where do I get a key?" in the welcome and in Settings |
| `myaccount.google.com`, `account.live.com`, `support.apple.com` | App password help in Email setup |
| `sheets.new` | Opening a table in a new online spreadsheet |
| `app.tavily.com`, `www.tavily.com` | Making a search key: "Open Tavily" and the price page, in Ligações → Web search. The test of a pasted key is the "Chosen web search" row |
| `osv.dev` | The page of one report about a package, from Código → Code packages with advanced options. The address has the report's number, not your project. The page itself compares on this computer and connects to nothing |
| An agent's sign-in window | "Open the browser" on the agent's page opens your browser with that agent's profile, for you to sign in to a site. You use this window yourself, so Privado does not stop it |
| Pull request pages: `github.com`, `bitbucket.org` and your other remotes | "Open a pull request" in Code |
| `github.com` (project pages) | About Cortex |

## What an allowed site or program can still do

Cortex checks what it can see before it acts. It does not see what happens afterwards.

- **A website you allow for a chat** is allowed for everything done on it in that chat. Cortex sees
  the address, the clicks and the text it types, not what the page does with them: a click can
  submit a form, buy something or lead to another page. The page's host is checked before each step
  and the rest stops on a site you did not allow, but the last step may already have reached it.
  When the chat reads something from anywhere else after you allowed the site (another page, a
  search, mail), its next step there asks once more. A web request that sends data asks each time.
- **An agent's machine that can reach the network** is allowed as a whole for a chat, on any site it
  may open. An action that says it sends or pays, or does not say what it does, still asks, and so
  does the next one after the chat reads something that is not on the machine's screen.
- **A command you let run without isolation** can do whatever you can on this computer: read other
  files, reach any address, start other programs. Cortex reads the text of the command and still
  asks about `git push`, a delete, `sudo`, credentials and a path outside the folder. It cannot see
  what a script or a program does inside. When the chat reads something from outside after you
  allowed it (a web page, mail, a connector, a library document), its next command asks once more.
- **An isolated command** changes only the chat's folder and has no network, unless you turned the
  network on for code tasks. With the network on, it can send what is in that folder. With Privado
  on it has no network either way.
- **`curl` to this computer** counts as any other command when every address in it is written as
  `localhost`, `127.0.0.0/8` or `[::1]` and nothing in it can lead elsewhere. The server that
  answers may itself reach other computers.

You take back a site, a machine or the permission to work without isolation under Settings →
Privacy & permissions → Allowed in chats. The next call asks again, and commands left running
without isolation stop.

## This computer and its network

| Destination | Why |
|---|---|
| `localhost`, `127.0.0.1` | Models on this computer (`llama-server`, Ollama, LM Studio), the local API, the agent's live screen, the browser extension and opt-in live speech (`voice/service.ts`, authenticated PCM WebSocket on IPv4 loopback) |
| `localhost` (IPv4 loopback only) | Opt-in Hex dictation (`audio/hex_http.rs`): authenticated model discovery and PCM WAV upload to the chosen port, without proxies, redirects or cloud fallback. |
| This computer's address on your network, port 8485 | Share links: others on your network open a page you shared, while it is shared. Privado does not stop a share you start: it is you sending the page |

The window itself reaches nothing outside the app: its Content-Security-Policy (`tauri.conf.json`)
allows the app's own pages and `127.0.0.1` only. Mini apps run with no network at all
(`canvas::APP_CSP`): Chart.js and D3 are built in and served by the app, and pages use the
system's fonts.

## Names that are not addresses

Some addresses in the code are never contacted.

| Destination | Why |
|---|---|
| `www.w3.org`, `json-schema.org`, `git-lfs.github.com` | Names of formats (XML namespaces, a JSON Schema version, the first line of a Git LFS pointer) |
| Example addresses | Placeholders in fields, such as `https://hooks.slack.com/…`, and examples in instructions to the model, such as `www.rust-lang.org` |

## Adding a destination

1. Add a row to the right table above. Name the service the way the app's settings do; for model
   providers, add to "Cloud model services" or the other generic rows rather than one row each.
2. Add each host the code names to `docs/network-hosts.txt`, with the first column of its row.
3. If a new file opens connections (an HTTP client, the shared one, a WebSocket, a socket, a
   package runner such as `npx` that downloads what it runs), add its
   path to `scripts/check-network-clients.txt`, and make it ask the egress gate
   (`crate::chat::egress::check_in` or `check`) with what the connection is for before it
   connects. Read something public with `support::http::following` and `egress::redirects`, which
   ask it for each redirect. A file that reaches only this computer says why after a `|` on its line instead.
4. Run `python3 scripts/check-network.py`.

Hosts reserved for examples (`.example`, `.test`, `.invalid`, `example.com`) and this computer
(`localhost`, `127.0.0.1`) need no line. Comments and tests are not checked.
