# Proposal

## Why

R6.20a (19 December review §5, item 18; report 09 §9.1 and §14, R6) is a prerequisite for opening the right result in the personal Linux release. A rerun can share both the original chat and the artifact, but the birth record describes only the first run and the latest version may belong to another run or a manual edit.

## What Changes

- Record the starting model, effort and execution place of each routine invocation separately, including follow-ups in an existing chat.
- Bind each saved report and opted-in file to the exact content version, including when identical bytes reuse a version. Preserve the artifact's original creator and existing content history.
- Resolve results locally by recorded identity after restart or expiry of recent activity. Return an explicit unavailable result instead of guessing when evidence is missing or ambiguous.
- Preserve the stricter classification across reruns and avoid copying confidential details to activity indexes.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `agents/run-artifacts`: keep invocation-specific execution facts and resolve that invocation's outputs.
- `artifacts/envelope`: define and validate the optional relationship between runs and versions in the v1 manifest.

## Impact

The scheduled turn, run result writer, artifact types, published schema, local store and generated TypeScript bindings change together. No new dependencies, remote services, settings, file collection, migration or history reconstruction. The fifth-result keyboard flow and changes to Today, Activity and Library navigation belong to R6.20b, not this change.
