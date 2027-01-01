## Why

A list that was damaged on one device, empty or cut short, was sent to the others as a change. In a test over 17 kinds of synced files, the good copy of the other device was replaced in 48 of 51 cases, with no message on either device. Roadmap phase: R8 (robustness), maintenance of the sync between devices. Found while testing `memories-and-pages-have-a-class`.

## What Changes

- A file that cannot be what it should be is never sent and never replaces a good one. The rest syncs.
- When the sync folder has a good copy, it takes the place of the damaged file, which is set aside and not deleted.
- Without a good copy, the damaged file is left as it is, and Settings says in plain words which one it is.
- A damaged file that an earlier Cortex sent is not taken. A device with a good copy sends its own again.

## Capabilities

### Modified Capabilities
- `settings/device-sync`: what a damaged file does.

## Impact

`storage/sync`, `cortex-store::artifacts` (one check of a stored file), putting back an earlier version of the memories and pages, the sync card in Settings with five texts in five languages. `sync.json` has two more lists; an earlier Cortex ignores them. No new network call.

## Out of scope

- Repairing a damaged file by what is left of it.
- Damaged files that are not synced.
