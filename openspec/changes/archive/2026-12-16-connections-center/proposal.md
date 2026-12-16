# Proposal: connections-center

## Why

Roadmap phase **R2 (Simples e avançado)**, package R2.8. Report 04 M5 and §3.4 (the "Ligações" hub: one page with Apps, Web search, Messengers and Custom), report 10 §6.2 (R2 row: reserve a "Hub" connection type in Ligações), and the canonical vision: "Ligações: o único sítio para conectores (MCP, OpenAPI, email, calendário, Git, Podman/Docker, plataformas de chat)". R2's "Feito quando" asks that there are no connectors outside Ligações.

Today the Connectors page lists the connectors and the MCP catalogue, but adding a custom MCP server sends the user to Settings, and web search, calendars and contacts, OpenAPI tool servers and the Telegram, Slack and Discord bots are cards of the advanced "Connections" section of Settings, which R2.2 (`settings-basic-advanced`) created as a holding place until this package. Connections are set up in two places with two names.

## What Changes

- **One "Connections" page (Ligações)**, the existing Connectors page grown into four groups shown as tabs: **Apps** (your connectors, the catalogue of ready-made servers, calendars and contacts), **Web search** (the engine), **Messengers** (Telegram, Slack, Discord) and **Custom** (add an MCP server, OpenAPI tool servers). Custom is advanced (report 04 §3.4): its tab shows with "Show advanced options" on, or when a link asks for it. It is reached as the Connectors page is today (sidebar, Ctrl+K, composer); R2.6 places it finally in the sidebar.
- **Settings no longer configures any connection.** The "Connections" section and its seven settings (web search, MCP servers, API tool servers, calendars and contacts, Telegram, Slack, Discord) leave the schema; their cards move out of the settings modules into the page. The basic level is unchanged: four sections, fifteen settings.
- **Every entry point opens Ligações**: Ctrl+K ("Connections", and one action per group), the composer's "+ → Connectors → Manage connections", the home view's connect banner and suggestions, the Libraries page's empty connectors menu, and the help texts that named Settings (the bots' pairing replies, the OpenAPI refresh error). The Settings search, asked for a connection ("mcp", "telegram", "web search"…), offers to open Ligações at that group.
- **A reserved "Hub" connection type** in the shared catalogue (`connector-catalog.json`), shown in Apps as "Coming soon" and disabled, so the team Hub (R10) arrives as one more connection.
- Strings in five languages (European Portuguese with "tu"; "Ligações" per the canonical vision).

## Capabilities

### New Capabilities

- `connections/center`: the Ligações page as the only place to set up connections, its groups, the reserved Hub type, and the entry points that open it.

### Modified Capabilities

- `settings/schema`: the advanced sections no longer include Connections, and no setting of the schema configures a connection.

## Impact

- `src-tauri/src/settings/schema.rs` (the `Connections` section and seven settings removed; a test that no setting configures a connection) and the generated `core/generated/{ipc,settings}.ts`.
- `webview/pages/app/pages/connectors.ts` becomes `pages/connections.ts`; new `pages/connections/` holding the moved cards (`web-search.ts`, `calendars.ts`, `messengers.ts`, `custom.ts`); new pure `core/connections.ts` (groups, the settings-search hint, the view to open).
- `settings/permissions.ts`, `settings/integrations.ts`, `settings/models.ts`, `settings/providers.ts`, `settings/general.ts` lose the moved cards; `settings/index.ts` gains the hint in its search.
- `core/state.ts` (`Page` `connectors` → `connections`, the page view carries an optional group), `shell/main.ts`, `shell/sidebar.ts`, `shell/search.ts`, `chat/composer/plus-menu.ts`, `chat/home-view.ts`, `pages/libraries.ts`.
- `webview/shared/connector-catalog.{json,ts}` (reserved Hub entry and category), `webview/static/images/connectors/hub.svg`.
- Rust help texts in `chat/integrations/{telegram,slack,discord}.rs` and `chat/toolkit/openapi.rs`.
- `src-tauri/i18n/{pt,es,fr,de,ar}.json` and `catalog.json`.
- All three desktop platforms alike; nothing platform-specific. No new network call: the moved cards call the same commands as before.

## Out of scope

- The final place of Ligações in the sidebar and the error indicator there (R2.6), and per-connection state badges beyond today's "Ready / Needs setup / Sign-in needed".
- The local API server and widget (`local-api`) and ACP agents: Cortex serving others, not a connection it uses; they stay in Settings → Developer.
- Folders, the terminal and computer use stay in Settings (Privacy & permissions, Tools and access): they are permissions over this computer, not connections to a service.
- Building the Hub connection itself (R10) and the Email connector's own setup dialog (unchanged, already on the page).
- Translating the catalogue's per-server descriptions (they live in shared JSON, as today).
- Settings migrations: none; stored settings of each connection are unchanged.
