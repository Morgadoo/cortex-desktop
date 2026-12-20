## Why

Master CI run 654 reported permission denied removing an overlay work directory under a temporary home. This R0 maintenance fix follows the implementation plan's T5 (Tests) and V1.1. Even a workbench version probe can initialise container storage.

## What Changes

- Make container commands unavailable during Linux Rust tests and user journeys. Keep test and cleanup failures visible.
- Leave application behaviour, existing storage, runner configuration and other platforms alone.

## Capabilities

### Modified Capabilities

- `quality/user-journeys`: isolate the Linux test profile from container commands.

## Impact

Only the Linux CI test environment changes. No interface strings or data formats change.
