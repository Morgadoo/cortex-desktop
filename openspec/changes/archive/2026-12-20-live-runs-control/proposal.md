## Why

R13.13 (Agentes), from `docs/execucoes-partilhadas.md` §2.5, lets someone following a terminal run intervene without returning to that terminal.

## What Changes

Add local stop, guidance, chat queue and single-use approval controls, an advanced approval preference and a system alert. Enable bounded interactive approval for print runs by explicit request. External agents, handoff and durable delivery receipts are out of scope.

## Capabilities

### New Capabilities

- `agents/live-runs-control`: commands and human decisions for recorded terminal runs.

### Modified Capabilities

None.

## Impact

The registry, CLI hosts, audit, IPC and run view share the existing local profile. No new service or network access.
