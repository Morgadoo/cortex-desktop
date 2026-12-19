## Why

R13.32 (Código), owner decision of 19 December: a productive task stopped after nine minutes at USD 10. Interactive work should continue with visible spending warnings.

## What Changes

- Default interactive turns to Warn, with Stop available in advanced settings. Disable the default task timer.
- Warn at multiples of the limits and on repetitive calls. Bound steps and preserve hard budgets.

## Capabilities

### Modified Capabilities

- `code/tasks`: interactive turn limits and loop protection.

## Impact

Shared kernel, turn engine, task settings and translated webview on Linux, macOS and Windows.

## Out of scope

Changes to approvals, billing and scheduling.
