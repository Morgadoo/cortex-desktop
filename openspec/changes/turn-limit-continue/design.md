## Context

The engine already forces a summary and resume already starts a new budget. Temporary worker histories are discarded.

## Goals / Non-Goals

Preserve the stop cause and aggregate completed work on all desktop platforms. No new execution path or permissions.

## Decisions

Keep the indexed marker in the store and the reason on the last task run for restart. Capture the reason before the summary adds usage. Merge worker totals into the live turn without overwriting its context size. Reuse normal resume, approvals and sandbox rules.

## Risks / Trade-offs

Concurrent workers can overshoot before the next budget check. Preserve their task scope for file restrictions.
