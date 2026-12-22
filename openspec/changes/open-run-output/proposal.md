# Proposal

## Why

R6.20b (R6, 19 December review §5 item 19; report 09 §9.1 and §14) closes the path from Today to an exact result for the personal Linux release. Today and Activity can open the newest document for a task, while the agent page combines results by conversation; neither identifies the version the person chose.

## What Changes

- Keep Report as the primary action on a finished routine. Let people reveal just that invocation's files from Recent results, without having to search the Library.
- Use R6.20a's recorded identities on Today, Activity and the agent page. Show the report first by subtype and distinguish equal titles without revealing paths.
- Open the exact version beside its original chat. Restore the expanded row and keyboard focus on Back. Explain unavailable results instead of showing the current version or an unrelated item.
- Keep confidential results out of summaries and preserve ordinary chat artifacts and the agent's separate Results gallery.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `agents/run-outputs-bar`: exact version navigation, separation of invocations and keyboard return.
- `shell/today-home`: on-demand access to the files of an individual recent result.
- `agents/needs-you-list`: resolve the report action by the routine's recorded identity.

## Impact

Shared window components, local result metadata, canvas version identifiers, translations and private Linux journeys. No new dependencies, network access, settings, migration, changes to file collection, global gallery sorting or live-run controls. Packaging and the final timed walkthrough remain separate. Integrate after R6.20a and R6.22.
