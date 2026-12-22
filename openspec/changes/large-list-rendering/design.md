## Context

Activity replaces its sections on every update. Projects serializes the whole result, including hidden fields, before replacing all buttons. The audit includes navigation and IPC.

## Goals / Non-Goals

Refresh 200 rows in under 40 ms on the audit fixture. Keep existing page models, timers, controls and navigation on all three desktop platforms. No persistent cache or backend changes.

## Decisions

Use a shared webview UI helper keyed by Activity key or project ID. Compare snapshots of display and action inputs, reconcile siblings in model order and discard absent keys. Keep group containers across updates within a layout. Build related-record maps per model pass so replacing or mutating input records cannot leave stale indexes.

## Risks / Trade-offs

Moving nodes can blur a focused control. Preserve the active row or action across moves and replacements. Include locale, related records and time in invalidation. Measure mounted updates separately from navigation so setup costs remain visible.
