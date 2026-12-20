## Context

The local vault already indexes links and tags and reads Obsidian settings. CodeMirror holds the unsaved draft.

## Goals / Non-Goals

Support navigation and common note workflows across Linux, macOS and Windows. Leave complex YAML and plugin syntax to the source editor.

## Decisions

Use the cortex-vault library for checked paths and mention matching, the command layer for session-scoped data and the webview pages layer for panels, YAML source ranges and local calendar formatting. Only the picker-approved folder is accessible. Explicit actions create notes exclusively and patch against a known hash. No network or model access.

## Risks / Trade-offs

Unlinked mentions require reading local Markdown on demand. Keep this off the UI thread. Parse YAML ranges instead of rewriting the document to preserve comments and line endings. Default to English Moment names and week numbering.
