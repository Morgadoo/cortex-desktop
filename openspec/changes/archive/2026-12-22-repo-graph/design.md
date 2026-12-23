## Context

Code already registers repositories and binds new tasks to their own conversations.

## Goals / Non-Goals

Support Linux, macOS and Windows. Provide useful references without a language server or persistent database.

## Decisions

Resolve an ID against registration and approved folders in the Code toolkit. Use local Git ignore rules and reject links and private paths before bounded source reads. Extract identifiers and module names heuristically. Keep the command layer thin and run blocking work off the UI thread. The chat webview searches in memory and inserts only a chosen reference. Sending still requires the normal user action.

## Risks / Trade-offs

Line-based recognition misses multiline syntax. Show truncation and keep the path available even without recognized symbols.
