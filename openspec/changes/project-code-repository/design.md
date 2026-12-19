## Context

The webview already lists repositories and routes to boards by ID on Linux, macOS and Windows.

## Goals / Non-Goals

Keep one shortcut across sessions. Leave the project sources and task stores independent.

## Decisions

Use a defaulted optional repository ID in cortex-store and the existing project save command. Resolve it in the webview against the current Código list. The board route uses that ID directly. No path, file access, command execution or model action is involved.

## Risks / Trade-offs

A removed repository leaves a stale ID. Show an unavailable selection until the user clears or replaces it, so a temporary loading delay cannot erase the link.
