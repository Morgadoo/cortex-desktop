## Why

R6.30 (Orca analysis, 19 December, file handoff) lets people choose an agent for a file and review the recipient before anything runs.

## What Changes

Drop files on an agent or choose Use with… from a project reference file by keyboard. Show a removable attachment in that agent's new chat. A visible keyboard action is essential for people who cannot drag.

## Out of scope

Routine execution, folder sharing, persistent file copies and new permissions.

## Capabilities

### New Capabilities

- `agents/file-drafts`: stage files by recipient until explicit send.

### Modified Capabilities

None.

## Impact

Agents, project files and the shared webview composer on Linux, macOS and Windows. No new IPC.
