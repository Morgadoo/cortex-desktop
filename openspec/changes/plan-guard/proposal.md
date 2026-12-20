## Why

Section 1 of the December plan audit found that R1 and R8 collisions can hide distinct deliveries even when counts agree. This is cross-phase repository maintenance.

## What Changes

Add a standalone read-only check for repeated IDs, repeated slugs and detached rows. Leave reconciliation, totals, dependencies, CI and existing checks out of scope.

## Capabilities

### New Capabilities

- `plan-guard`: Locate conflicts in implementation plan detail tables.

## Impact

Python standard library tooling only. No app, UI strings or network access.
