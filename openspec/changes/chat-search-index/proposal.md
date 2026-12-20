## Why

R1.12 addresses the December performance audit’s Search section. The first query took 245.94 ms for 1,000 chats because it also built the text cache and scanned every transcript.

## What Changes

- Maintain searchable text and a local SQLite FTS5 candidate index as chats change. Rebuild in the background with scan fallback.
- Preserve existing visibility, substring matches, snippets and ordering. Target under 30 ms on the audit fixture.

## Capabilities

### New Capabilities

- `chat/search-index`: incremental candidate selection for cross-chat search.

## Impact

The storage crate reuses bundled SQLite. Changes to ranking, the interface, vault search and remote services are out of scope.
