## Context

`cortex-store` synchronizes summaries and protected transcript files lazily. The first query pays for both synchronization and matching.

## Goals / Non-Goals

Reduce first-query cost on Linux, macOS and Windows without changing the search API or who may search a chat.

## Decisions

Keep FTS5 in the storage layer, scoped to the existing profile cache. Use in-memory SQLite over the versioned protected transcript files to avoid plaintext database or journal files. Index lowercase trigrams so substring queries can select candidates. Verify with the original matcher; scan for short terms and unsupported queries. Only app-owned files are read, with no new command, approval or model access.

Update summaries and text on write. Reconcile external changes with file metadata. Build missing candidates off the search thread and discard stale builds if history changes.

## Risks / Trade-offs

Indexing adds save work and memory. Measure the first and five subsequent queries. Incomplete builds and SQLite failures must leave the scan available.
