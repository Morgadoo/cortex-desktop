## Context

The store depends on the kernel, which depends on traces. The registry cannot open the store directly.

## Goals / Non-Goals

Use the same head for single and list reads on Linux, macOS and Windows. Keep lifecycle keys, approval checks and sandbox permissions unchanged.

## Decisions

Supply manifest lookup from the existing layer 0 storage adapter after the SQLite query. Resolve script tools through the item index and skills by title, oldest first as on save. Read the count, head ID and full content hash together. Save the first signed tool state through the existing item writer.

## Risks / Trade-offs

Listing skills requires reading local manifests. Share one scan per list. A missing manifest leaves measurements available without inventing a version. No commands run and no new permissions are needed.
