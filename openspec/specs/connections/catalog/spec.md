# connections/catalog Specification

## Purpose

Lists ready-made connector entries, such as Home Assistant, Gitea and Forgejo, that ask for a self-hosted server's address and token.

## Requirements

### Requirement: Catalog entries for Home Assistant, Gitea and Forgejo

The Ligações catalog SHALL offer Home Assistant (its built-in MCP Server integration over HTTP at `/api/mcp`, signed in with a long-lived access token), Gitea (the official `gitea-mcp` server run on this device) and Forgejo (the community `forgejo-mcp` server run on this device). Each entry's server, transport and sign-in SHALL match its project's own documentation, and the Forgejo entry SHALL say it is a community server.

#### Scenario: Home Assistant in the catalog
- **WHEN** the user opens Ligações → Catalog
- **THEN** Home Assistant is listed under Home, and Gitea and Forgejo under Developer tools

### Requirement: Adding a self-hosted server asks for its address and token

Adding a catalog entry that needs an address and a token SHALL open a dialog with the address pre-filled and editable and a token field. Confirming SHALL save the server with that address and send the token to the system keychain; the token SHALL NOT be written to the catalog or to the server's settings. A failed connection SHALL be shown in the dialog, which stays open, and the server SHALL NOT be kept, so the entry can be added again.

#### Scenario: Adding Home Assistant
- **WHEN** the user presses Add on Home Assistant, keeps `http://homeassistant.local:8123/api/mcp` and enters a token
- **THEN** an HTTP server is saved at that address with Bearer token sign-in, and the token is stored in the keychain

#### Scenario: Adding Gitea
- **WHEN** the user presses Add on Gitea and enters `http://localhost:3000` and a token
- **THEN** a local server `gitea-mcp -t stdio` is saved with `GITEA_HOST=http://localhost:3000`, and `GITEA_ACCESS_TOKEN` is kept in the keychain

#### Scenario: The server cannot be reached
- **WHEN** the connection fails after the user confirms
- **THEN** the dialog shows why and stays open, the server is not kept, and the entry's Add button is still available

#### Scenario: An address that is not a web address
- **WHEN** the user enters an address that is not an `http` or `https` URL
- **THEN** nothing is saved and the dialog asks for a valid address
