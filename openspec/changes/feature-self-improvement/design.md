## Context

Stored switches alone cannot express which features a binary includes. The knowledge page also groups manual actions with automatic jobs.

## Goals / Non-Goals

Exclude autonomous work by default without changing manual actions, settings formats or the extension sandbox.

## Decisions

Use Cargo configuration in the chat layer rather than a runtime preference. Gate turn reflection, proposal dispatch and maintenance independently of saved preferences. Keep the IPC contract and expose availability through the existing webview feature list on all three platforms. Enabled builds retain independent review, approval, model routing and sandbox checks.

## Risks / Trade-offs

Feature-only paths can regress unnoticed. Exercise both configurations in CI, including the feature list and scheduled work.
