## Why

In master CI run 656, only `The journeys` reported `Permission denied` removing an overlay work directory under a disposable home. Even a workbench version probe can initialise container storage. The Rust failure has a separate cause. This fix follows T5 (Tests) and V1.1.

## What Changes

- Isolate container CLI probes only for the Linux CI journey invocation. Keep test and cleanup failures visible.
- Leave application behaviour, existing storage, runner configuration and other platforms alone.

## Capabilities

### Modified Capabilities

- `quality/user-journeys`: isolate disposable journey profiles from container CLI probes.

## Impact

Only `The journeys` changes. The Rust job, interface strings and data formats stay unchanged.
