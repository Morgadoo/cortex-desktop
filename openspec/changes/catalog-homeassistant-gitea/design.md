## Context

The Ligações catalog (`webview/shared/connector-catalog.json`, read by `connector-catalog.ts` and by `tools/connectors/mcp/catalog.rs`) lists MCP servers the app offers. Pressing **Add** on an entry (`connections.ts`, `catalogCard`) saves the server at once: an HTTP entry with OAuth or no auth, or a local (stdio) command with fixed arguments. Nothing in the flow asks for an address or a token, so a self-hosted server whose address differs per user, or that signs in with a token, cannot be offered today.

The MCP connector already supports both: HTTP servers with `auth: { type: 'token', scheme: 'Bearer' }` (the token in the keychain, sent as `Authorization: Bearer`), and stdio servers whose `secret_env` names variables kept in the keychain and laid over `env` at start. `connect_connector` takes `{ token }` or `{ env: { NAME: value } }` and stores them before connecting.

## Goals / Non-Goals

**Goals:** catalog entries for Home Assistant, Gitea and Forgejo, each confirmed against its project's own pages; Add asks for the address and the token those servers need and fills the server settings from the entry; the token stays in the keychain.

**Non-Goals:** installing the local servers; Home Assistant OAuth; `tea`/`fj` in Código; a general "fields" schema for catalog entries.

## Decisions

### D1. The servers, confirmed 2026-12-17

| Entry | Server | How it runs | Sign-in | Sources |
|---|---|---|---|---|
| Home Assistant | Home Assistant's built-in *Model Context Protocol Server* integration (HA 2025.2 or later) | HTTP (Streamable HTTP) at `/api/mcp` on the user's Home Assistant, e.g. `http://homeassistant.local:8123/api/mcp` | Long-lived access token as `Authorization: Bearer`, created under the user's Profile → Security | https://www.home-assistant.io/integrations/mcp_server/ ; https://www.home-assistant.io/docs/authentication/ ; https://developers.home-assistant.io/docs/api/rest/ ; source `homeassistant/components/mcp_server/http.py` (views use Home Assistant's normal authentication, which accepts access tokens) |
| Gitea | `gitea-mcp`, "Gitea's official MCP Server", v1.14.0 (2026-12-16) | On this device: `gitea-mcp -t stdio`; `GITEA_HOST` = the instance | `GITEA_ACCESS_TOKEN` (keychain) | https://gitea.com/gitea/gitea-mcp |
| Forgejo | `forgejo-mcp` by goern and contributors, v3.7.1 (2026-12-07); community, not run by the Forgejo project; packaged in nixpkgs and the AUR, signed releases | On this device: `forgejo-mcp --transport stdio`; `FORGEJO_URL` = the instance | `FORGEJO_ACCESS_TOKEN` (keychain) | https://git.b4mad.industries/agentic-forges/forgejo-mcp (development), mirror https://github.com/goern/forgejo-mcp |

Forgejo has no official MCP server. `forgejo-mcp` is kept because it is actively maintained (several releases a month, signed builds, distribution packages) and is what report 07 §9 anticipated ("servidor MCP da comunidade"); its description says it is a community server. `gitea-mcp` does not claim Forgejo support, so the Forgejo entry does not reuse it.

**Home Assistant's OAuth is not used.** Its page documents OAuth 2.0 with PKCE through *Client ID Metadata Documents* and says clients that need RFC 7591 dynamic registration cannot register; the connector's OAuth registers dynamically. A long-lived token works with the connector as it is, needs no internet access to Home Assistant, and is what Home Assistant offers "so scripts and apps can securely interact with Home Assistant".

The local servers are started by command name, as the Chrome DevTools entry starts `npx`: the description says to install the program first. The app downloads nothing.

### D2. Entries that ask for an address and a token

`ConnectorCatalogEntry` gains `setup`:

```ts
setup?: {
  address: string;      // pre-filled, editable: the MCP endpoint (HTTP) or the instance (stdio)
  addressEnv?: string;  // stdio: the variable that receives the address
  tokenEnv?: string;    // stdio: the variable that receives the token (secret_env)
  tokenHint: string;    // one sentence: where the user creates the token
}
```

and `auth` gains `'token'` (Bearer). The catalog keeps holding display data only: variable names and a default address, no secret, header or client id, as its header comment requires.

An entry with `setup` has no `url`, so `catalog.rs` does not count it as a catalog server: the address is the user's, and its tools' read-only hints are treated like those of a server added by hand.

### D3. The dialog

**Add** on an entry with `setup` opens a small dialog (`connections/catalog-setup.ts`, page layer): the entry's description, **Server address** (pre-filled), **Access token** (password field, "Kept in the system keychain." plus the entry's hint), **Cancel** and **Add and connect**. `connections/catalog-servers.ts` (page layer, no DOM, so it is unit-tested) holds `serverFor(entry, address)`, which builds the saved server: HTTP with `{ type: 'token', scheme: 'Bearer' }` at the address, or stdio with `env: { [addressEnv]: address }` and `secret_env: [tokenEnv]`; `credentialsFor(entry, token)` builds `{ token }` or `{ env: { [tokenEnv]: token } }`. The dialog saves the server, then connects with the credentials so the token goes to the keychain; a failed connection (server unreachable, program not installed, token refused) shows the error in the dialog, which stays open, and the server is removed again. The connector forgets credentials that did not connect (`registry.rs`, `connect_attempt`), so a server kept after a failure would have no token and no way to enter one from its row; removing it keeps the entry's Add available. Entries without `setup` keep today's one-click Add, which now builds its server through `serverFor` too.

The address must parse as an `http:` or `https:` URL. No setting is added: there is one sensible behaviour, and the address and token are what the user types.

### D4. Category

A new category **Home** (`home`) holds Home Assistant; Gitea and Forgejo go in **Developer tools**.

### Layers, platforms, safety

`catalog-setup.ts` and `catalog-servers.ts` are in the page layer and import only `ui/`, `core/` and `shared/`. Nothing runs until the user presses **Add and connect**; then the app connects to the address the user typed, or starts the program they installed, as any MCP server they add by hand. Each tool call goes through the normal approval gate. Linux, macOS and Windows alike (the local servers publish builds for all three).

## Risks / Trade-offs

- `homeassistant.local` resolves only where mDNS works. Mitigation: the address is editable and the hint names where to copy the URL (Settings → System → AI).
- A community Forgejo server could stop being maintained. Mitigation: it is marked as community in its description; it is easy to remove.
- Verification: a local Gitea or Forgejo test instance is only useful with the `gitea-mcp`/`forgejo-mcp` program running on the computer that runs the app. Where that program may not be run, the check is that each entry fills the form and saves the expected server, and that a failed connection is reported in the dialog.
- The icons are simple drawings in each project's colour, not the projects' logos, to avoid logo licensing questions.
