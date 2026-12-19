## Why

R6.27b (19 December review §§5, 11, D5). A machine agent can bypass its machine's filesystem and approved domains by calling the desktop's Files and Web tools.

## What Changes

- Withhold host Web and Files tools from machine turns and explain their absence.
- Enforce the same restriction after reopening the app, even when the machine cannot start.

## Capabilities

### Modified Capabilities

- `agents/machine-lifecycle`: tool availability for machine agents.
- `agents/create-wizard`: supersede R6.27's description of desktop access.

## Impact

Shared Rust turn engine and translated agent interface on Linux, macOS and Windows. No new connections or stored settings.

## Out of scope

Implementing guest connectors, changing machine networking or sandboxing unrelated integrations.
