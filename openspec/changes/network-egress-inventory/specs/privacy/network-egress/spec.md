## ADDED Requirements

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
