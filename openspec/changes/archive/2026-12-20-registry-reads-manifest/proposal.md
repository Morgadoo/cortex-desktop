## Why

R8.9b (R8, report 09 §6.7) completes R8.9. Counting changes to a script or skill body in traces misses changes to the rest of the saved artifact and leaves a second hash in an unsealed database.

## What Changes

- Record the first script tool save in the store and resolve registry versions from tool and skill manifests on every read.
- Keep lifecycle measurements and status in SQLite. Report missing version information when the manifest is unavailable.

## Capabilities

### Modified Capabilities

- `artifacts/store`: version identity for registered script tools and skills.

## Impact

Shared Rust registry, storage adapter and save paths on Linux, macOS and Windows. No new interface strings or network access.

## Out of scope

Data migration, changes to approval pins or signatures, and redesigning the skill editor's history.
