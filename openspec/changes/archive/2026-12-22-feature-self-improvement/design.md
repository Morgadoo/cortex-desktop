## Context

Stored switches alone cannot express which features a binary includes. The knowledge page also groups manual actions with automatic jobs.

## Goals / Non-Goals

Exclude autonomous work by default without changing manual actions, settings formats or the extension sandbox.

## Decisions

Use Cargo configuration in the chat layer rather than a runtime preference. Gate turn reflection, proposal dispatch and maintenance independently of saved preferences. Keep the IPC contract and expose availability through the existing webview feature list on all three platforms. Enabled builds retain independent review, approval, model routing and sandbox checks.

In layer 2, `automation/learning/enabled` and `automation/evals/nightly` hold the optional jobs. The shared learning settings command rejects requests in default builds without writing the profile. In enabled builds it updates only the switches, leaving both timestamps to the scheduler. `turn/engine/prompt` remains shared by both builds. Layer 1 excludes `toolkit/proposals` while keeping manual tool review available.

## Risks / Trade-offs

Feature-only paths can regress unnoticed. Exercise both configurations in CI, including the feature list and scheduled work. Run the kernel plan's evidence check with `self-improvement` so all cited tests exist, including the ones for proposals and scheduled maintenance.
