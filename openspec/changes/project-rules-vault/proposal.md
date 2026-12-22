# Proposal

## Why

R8.38a (Canonical Vision §3) closes a gap between R8.36 and R8.38: detaching project Notes currently leaves a second folder accessible to project agents.

## What Changes

Use the project's Notes attachment for the glossary, rule checks and decision conversion. Remove the Rules picker and its command. Keep existing files untouched.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `projects/project-vault`: bind rule operations to the same project attachment as Notes.

## Impact

Changes the Rust grounding and command layers, generated command lists, project interface and translations. Automatic hooks, changes to rule syntax and Library permissions are outside scope.
