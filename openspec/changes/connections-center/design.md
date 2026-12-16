# Design: connections-center

## Context

See proposal.md for why. Current behaviour, `master` at `a71190c` (R2.2 merged):

- `pages/connectors.ts` (`ConnectorsPage`, view `{ kind: 'page', page: 'connectors' }`) lists the connectors from `api.connectors()` with tabs Yours / Enabled / Catalog; the catalogue comes from `webview/shared/connector-catalog.json` (`builtin`, `featured`), which `src-tauri/src/tools/connectors/mcp/catalog.rs` also reads for the catalogue servers' URLs. Its "Add MCP server" button opens Settings → Connections → MCP servers.
- The advanced settings section `Connections` (`schema.rs`) holds seven settings drawn by cards in three settings modules: `web-search` (`models.ts` `searchCard`, registered in `providers.ts`), `mcp-servers`, `openapi-servers`, `calendars-and-contacts` (`permissions.ts`), `telegram`, `slack`, `discord` (`integrations.ts`, registered in `general.ts`). All are advanced; the basic level (15) does not include any.
- Entry points to connections: sidebar context pages and code mode's "Extensions" item, Ctrl+K "Connectors", the composer's "+ → Connectors → Manage connectors", the home view's connect banner and connector suggestions, the Libraries page's "Add one in Settings → Connectors", and help texts in Rust (bots' pairing replies naming "Settings → General → Telegram/Slack/Discord", OpenAPI's "refresh it in Settings").

## Goals / Non-Goals

**Goals:**
- One page sets up every connection; Settings sets up none, and a test keeps it so.
- Every place that sends the user to a connection opens that page, at the right group.
- The catalogue carries a "Hub" type now, so R10 adds an entry rather than a new kind of thing.

**Non-Goals:** see proposal, Out of scope.

## Decisions

### D1. The page and its groups (layer: `pages/`)

`pages/connectors.ts` is renamed `pages/connections.ts` (`ConnectionsPage`, title "Connections", "Ligações" in Portuguese). Its top-level tabs are the groups of report 04 §3.4, a closed set in `core/connections.ts`:

```ts
export type ConnectionGroup = 'apps' | 'web-search' | 'messengers' | 'custom';
```

| Group | Content |
|---|---|
| Apps | Search box and the filters Yours / Enabled / Catalog (today's tabs, unchanged), then "Calendars and contacts". The Catalog filter lists the featured servers by category and, last, the reserved Hub (D5) |
| Web search | The engine card (keyless by default, SearXNG, Brave, Tavily) |
| Messengers | Telegram, Slack, Discord cards |
| Custom | "MCP servers" (add a server by URL or command) and "API tool servers (OpenAPI)" |

Custom is advanced (report 04 §3.4, `openspec/config.yaml`: simple by default): its tab shows when `showAdvanced` is on or when the page was opened at Custom. The header's "Add MCP server" button, which every user has today, stays and opens Custom, so no path that works today disappears. Servers added from Custom or the catalogue appear in Apps → Yours, as today.

The moved cards keep their code and commands; they move from `settings/` into `pages/connections/` (`web-search.ts`, `calendars.ts`, `messengers.ts`, `custom.ts`), each opening with its `/** */` comment. `settings/integrations.ts` keeps only the local API card. The cards use `ui/ui.ts`'s `card()` as before; they no longer depend on the settings dialog's `Cards` registry.

### D2. Opening Ligações at a group (layers: `core/`, `shell/`)

`Page` `'connectors'` becomes `'connections'`, and the page view carries the group: `{ kind: 'page'; page: Page; group?: ConnectionGroup }` (read only by the Connections page). Back and forward keep the group. `core/connections.ts` (pure, no DOM) exports `connectionsView(group?)` and `openConnections(group?)`, which calls `navigate`; every entry point uses `openConnections`. When the page is already open, `main.ts` calls its `update()`, which switches to the view's group.

Entry points after this change:

| Where | Opens |
|---|---|
| Sidebar context pages ("Connections") and code mode's item (was "Extensions", now "Connections") | Apps |
| Ctrl+K: "Connections", "Web search engine", "Messengers (Telegram, Slack, Discord)", "Add MCP server" | Apps, Web search, Messengers, Custom |
| Composer "+ → Connectors → Manage connections" | Apps |
| Home view connect banner and connector suggestions | Apps |
| Libraries page, no connectors | Apps ("Add one in Connections") |
| Settings search for a connection word (D4) | that group |

### D3. The schema (layer: `src-tauri/src/settings/`, test-only module)

The `Connections` section and its seven settings are removed; the advanced sections become Tools and access, Search and documents, Agents and automation, Shortcuts and keyboard, Updates, Developer. The basic level is untouched: four sections, fifteen settings (the existing count test stays as is). The `reset` setting's keyword "connectors" stays: resetting is not configuring one.

A new Rust test `no_setting_configures_a_connection` fails when a setting's id or label names a connection (web search, MCP, OpenAPI/API tool server, calendar, contacts, Telegram, Slack, Discord, connector). `local-api` keeps "mcp" among its keywords: it is Cortex serving others, which is why the test checks ids and labels, not keywords.

A TypeScript test (`core/connections.test.ts`) scans `webview/pages/app` the way `roots-writers.test.ts` does: only `pages/connections.ts` and `pages/connections/` call the connection commands (`save_mcp_server`, `chat_*openapi_server*`, `chat_search_settings`, `chat_save_search_settings`, `chat_calendar_sources`, `chat_set_calendar_sources`, `chat_pick_calendar_file`, `chat_telegram`, `chat_slack`, `chat_discord` and their save/token commands); the settings registry `CARDS` has no connection id; nothing navigates to the old `'connectors'` page; and the entry-point files of D2 call `openConnections`.

### D4. The settings search points to Ligações

Someone used to the old cards types "mcp" or "telegram" in the settings search. `core/connections.ts` exports `connectionGroupFor(query)`: the group whose words (its labels and the moved settings' former keywords) contain every word typed, or `null`. When it returns a group, the dialog's search list ends with a "Connections" heading and one row, "Set up in Connections · <group>", which closes Settings and opens Ligações there. Pure, so unit-tested.

### D5. The reserved Hub type (layer: `webview/shared/`)

`connector-catalog.json` gains a `reserved` list with one entry:

```json
{ "id": "hub", "type": "hub", "category": "hub", "availability": "soon", "iconSrc": "images/connectors/hub.svg", "icon": "🗂️", "name": "Hub", "description": "…" }
```

`connector-catalog.ts` adds the category `hub` ("Hub"), the optional `type` (`'hub'` is the only value now; the others are implied by `builtin` and `featured`) and `availability: 'soon'`, and exports `RESERVED_CONNECTIONS`. The page draws reserved entries with a disabled "Coming soon" button and nothing that saves. The Rust catalogue reader ignores the new list (it reads only `builtin` and `featured` URLs; serde skips unknown fields), so the trust rule for catalogue servers is unchanged. The Hub's name and description are also constants in `pages/connections.ts` so the interface strings catalogue picks them up for translation (the shared JSON is not scanned); a test keeps the two equal.

### D6. Help texts

The bots' pairing replies say "Cortex → Connections → Messengers → Telegram" (and Slack, Discord); OpenAPI's missing-spec error says "refresh it in Connections". These are English replies sent to the chat platform or errors shown as is, as before.

### Approval and sandboxing

Nothing new runs. The cards call the same commands as before, MCP servers and OpenAPI tools keep their approval policies, and no network call is added: web search, calendars and bots fetch only what the user set up, as before.

### Platforms

Linux, macOS and Windows alike; nothing platform-specific (the calendar file picker is the existing one).

## Risks / Trade-offs

- **Custom hidden in simple mode** could hide where to add an MCP server → the header button stays for everyone and opens Custom; Ctrl+K's "Add MCP server" too.
- **Parallel R2.3** edits `plus-menu.ts` → this change touches one line there (the "Manage connections" entry); a conflict is a one-line merge.
- **Renaming `Page`** could miss a caller → `Page` is a closed union, so the type check finds each one, and the source-scan test rejects `'connectors'` as a page.
