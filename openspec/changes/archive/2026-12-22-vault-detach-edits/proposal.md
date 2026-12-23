## Why

R8.37 (Visão §5): removing the vault grant hides external edits from the project notebook. The notebook should keep those edits in its history.

## What Changes

Import changed managed pages before releasing access. Preserve prior versions and vault files, skip duplicates and stop on conflicts. Cache purging, unrelated notes and UI changes are out of scope.

## Capabilities

### New Capabilities

- `vault-detach-edits`: retain managed edits on detach.

## Impact

Project grants and notebook storage on Linux, macOS and Windows. All operations stay local.
