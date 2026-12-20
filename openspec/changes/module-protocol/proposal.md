## Why

R8.41, following reports 02 §1.6, 07 §1.3–4, 09 §6.7 and 10 §4.11, addresses a question from the owner: how can two projects use the same skill and agent while keeping different access rights? The skill envelope records origin and the tool registry governs calls. Neither identifies a project's chosen combination.

## What Changes

- Document the existing boundaries, compare standards and propose a local contract for reuse, including failure and rollback cases.
- Separate the first read-only adapters from later opt-in execution and event projections. The delta specifies the proposed contract for review; each implementation package needs its own change.
- Out of scope: implementation, UI, new transports, package distribution, storage changes and replacement of any existing feature.

## Capabilities

### New Capabilities

- `modules/composition`: identify and bind local providers, constrain their calls and correlate their outcomes across projects without sharing authority.

## Impact

Documentation, roadmap and OpenSpec only. Linux, macOS and Windows share the same proposed behavior. No dependencies, network access or changes to running clients.
