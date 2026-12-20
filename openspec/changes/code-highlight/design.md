## Context

Markdown rendering must stay synchronous and free of IPC on every platform.

## Goals / Non-Goals

Keep text and controls intact. No execution, file access or network access requires approval or sandbox changes.

## Decisions

Use a layer 3 command over a local Rust worker with bounded LRU. Compare grammar licences, latency and footprint before selection. Return token ranges so the UI layer can build text nodes without parsing HTML. Observe visibility separately from rendering.

## Risks / Trade-offs

Stale results could overwrite streaming updates. Check node identity and source before applying colours. Fall back to plain text on errors.
