# Proposal

## Why

The owner brought R8.18 (report 07 §9) forward so people can share one Markdown folder with Obsidian without importing it or losing plugin data.

## What Changes

This branch delivers V-N1 and V-N2: local indexing, watching and conflict-safe edits. V-N3 through V-N7 add Notes in the Library, panels, daily notes, templates, assistant tools and project search in later branches.

## Capabilities

### New Capabilities

- `notes/vault-format`: original bytes and settings.
- `notes/vault-index`: local link graph.
- `notes/vault-files`: safe edits and monitoring.
- `notes/vault-editor`: source editor, panels and daily workflow.
- `notes/vault-assistant`: permissioned tools.
- `projects/project-vault`: scoped attachments and search.

### Modified Capabilities

None.

## Impact

Add a window-independent Rust crate. Defer IPC until the editor needs it. Sync, plugin execution, Pages migration, JSON Canvas and R8.20 drawings are outside phase one.
