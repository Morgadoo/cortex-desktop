# privacy/network-egress Specification

## Purpose

Every place the app can reach the network is listed and checked, and Privado keeps every connection on this computer.

## Requirements

### Requirement: Every network destination is in the inventory
`docs/network.md` SHALL list every place the app can reach the network: the destination, why, who sets it up, and whether Privado stops it. A check run in CI SHALL fail when shipped code names a URL whose host is not in the inventory, or when a file opens network connections itself without being listed beside it. Comments, tests and hosts reserved for examples or this computer SHALL NOT make it fail.

#### Scenario: A new destination
- **WHEN** a change adds `https://new-service.net/api` to the app's code without adding it to the inventory
- **THEN** `scripts/check-network.py` fails and names the host and the file

#### Scenario: A URL in a comment or a test
- **WHEN** a change adds a URL only in a comment or a test module
- **THEN** the check passes

#### Scenario: A new connecting file
- **WHEN** a change makes a new file build an HTTP client
- **THEN** the check fails until the file is listed

### Requirement: Privado keeps every connection on this computer
With Privado on, the app SHALL NOT connect to any destination outside this computer. Every file that opens connections SHALL ask one egress gate first, with what the connection is for. The gate SHALL let through only this computer (`localhost` and loopback addresses), the download of a built-in model, and web search as the next requirement allows.

#### Scenario: Web search in Privado
- **WHEN** Privado is on, internet search is not allowed, and the assistant searches the web with the keyless engines or a SearXNG on another machine
- **THEN** no request is sent

#### Scenario: A search engine on this computer
- **WHEN** Privado is on and the chosen engine is a SearXNG at `http://127.0.0.1:8888`
- **THEN** the search is sent to it

#### Scenario: Speech, connectors and updates in Privado
- **WHEN** Privado is on and the person dictates with a cloud service, uses an MCP server elsewhere, or starts the app with automatic update checks on
- **THEN** nothing is sent, and the update check does not run

### Requirement: One setting allows web search in Privado
The advanced setting "In Private, allow internet search" SHALL let web search reach the chosen engine while Privado is on, and nothing else. It SHALL be off by default, and while it is on the composer's Private mark SHALL say so.

#### Scenario: The setting allows only search
- **WHEN** Privado is on and "In Private, allow internet search" is on
- **THEN** web search reaches the chosen engine, and reading a page, a site's icon, a link's preview, speech and connectors stay blocked

### Requirement: A blocked action says why
An action Privado blocks SHALL say why in one sentence that begins "Blocked by Private:", with a link to the setting. It SHALL NOT fail silently.

#### Scenario: A blocked tool or command
- **WHEN** Privado blocks a web search, a dictation or a connector
- **THEN** the tool's result and the window say "Blocked by Private: …", and the window links to the setting

#### Scenario: Sources in Privado
- **WHEN** Privado is on and an answer shows its sources
- **THEN** no icon or preview is fetched; each source keeps its letter, and its card says why there is no preview, with a link to the setting

### Requirement: The check keeps every connection behind the gate
The network check SHALL fail when a file that connects never asks the egress gate, unless its line in the clients list says why it need not.

#### Scenario: A file that connects without the gate
- **WHEN** a change makes a listed file connect without asking the gate and without a reason on its line
- **THEN** `scripts/check-network.py` fails and names the file
