## Context

The sealed publication manifest maps headings to page hashes. Loading the live notebook can publish a newer head, so detach needs a read-only path.

## Goals / Non-Goals

Keep managed edits and make retries safe. Leave caches, unrelated files and the interface unchanged.

## Decisions

In grounding, hold the project grant lock across import and release. Use the existing picker grant and Vault reads on Linux, macOS and Windows. Compare hashes before saving, preserve authorship metadata, and append directly to the artifact without republishing. Verify the snapshot before releasing the grant.

## Risks / Trade-offs

External editors do not take the lock. Reject detected races and keep the original files. A failed release after saving must allow a retry without another version.
