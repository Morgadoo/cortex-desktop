## Why

Roadmap phase **R8 (Emagrecer)**, package R8.12, from report 07 §9 (rows "Git / GitHub / Gitea / Forgejo" and "Home Assistant"; quick win n.º 2 "Home Assistant e Gitea/Forgejo (só catálogo, ganho rápido)"). The report cited the servers from memory and asked for their addresses to be confirmed before they go into the catalog; this change confirms them from each project's own pages and adds them.

## What Changes

- Three new entries in the Ligações catalog (`webview/shared/connector-catalog.json`):
  - **Home Assistant**: Home Assistant's own *Model Context Protocol Server* integration, over HTTP at `<your Home Assistant>/api/mcp`, signed in with a long-lived access token.
  - **Gitea**: Gitea's official `gitea-mcp` server, run on this device (`gitea-mcp -t stdio`), with the Gitea address and an access token.
  - **Forgejo**: the community `forgejo-mcp` server (no official one exists), run on this device (`forgejo-mcp --transport stdio`), with the Forgejo address and an access token.
- A catalog entry can now ask for the **server's address and a token** when it is added. **Add** opens a small dialog with the address pre-filled (`http://homeassistant.local:8123/api/mcp`, `https://gitea.com`, `https://codeberg.org`) and a token field; the token goes to the system keychain, never into the catalog or the settings file.
- A new catalog category, **Home**, for Home Assistant.
- New strings in the five languages.

## Capabilities

### New Capabilities

- `connections/catalog`: what a catalog entry that needs an address and a token asks for when it is added, and where the token is kept.

### Modified Capabilities

None.

## Impact

- `webview/shared/connector-catalog.json`, `webview/shared/connector-catalog.ts` (entry type, category), `webview/pages/app/pages/connections.ts` (Add opens the dialog), a new `webview/pages/app/pages/connections/catalog-setup.ts` (+ test), connector icons in `webview/images/connectors/`.
- `src-tauri/i18n/*.json`; plan row R8.12 and `track.md`.
- No Rust change: the MCP connector already supports a Bearer token for HTTP servers (`HttpAuth::Token`) and keychain-held environment variables for local servers (`secret_env`).

## Out of scope

- Installing `gitea-mcp` or `forgejo-mcp`: the entries say where to get them, as the Chrome DevTools and Grafana entries do.
- Home Assistant's OAuth sign-in: it uses OAuth Client ID Metadata Documents, not the dynamic registration the connector implements.
- The `tea`/`fj` command-line support in `pull_requests.rs` that report 07 also lists (a Código change, not a catalog entry).
- Settings or data migrations (none needed).
