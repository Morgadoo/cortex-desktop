## Context

Chat and Code share a composer. The engine emits Steered on consumption. Task agents already have a saved selection.

## Goals / Non-Goals

Keep controls and delivery visible across Linux, macOS and Windows. No changes to agent protocols.

## Decisions

Reuse the webview chat layer for controls and pending state, matching each acknowledgement once. Use the existing isolated preview in the presentation layer. The turn layer supplies action context to the local risk gate; deterministic security checks retain precedence. Keep task isolation as the default.

## Risks / Trade-offs

An acknowledgement can beat IPC completion; enqueue first. Offline HTML cannot depend on remote scripts. External agents retain their own permissions.
