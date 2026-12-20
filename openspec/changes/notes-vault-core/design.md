# Design

## Context

Obsidian and Cortex can both change a selected folder. Plugin syntax and formatting belong to its owner.

## Goals / Non-Goals

Support Linux, macOS and Windows. Keep plain files authoritative. Never run plugins, contact a server or import notes into artifacts.

## Decisions

The core layer owns parsing, resolution, indexing and file access in cortex-vault. The caller grants an existing folder and a separate trusted Cortex data directory. Reject hidden paths and symlinks. Read four settings files as JSON only. Pulldown offsets refer to original UTF-8 bytes; YAML is a projection for inspection, never a save format. Cache parsed records by content hash, resolve against current names and coalesce notify events. Prefer exact paths, then unique suffixes and aliases; surface ties because duplicate-name behaviour is undocumented.

Stage a patch beside its target, sync, recheck the disk version and rename. A later grounding adapter owns grants and delivers conflicts to the Library page. The webview isolates CodeMirror 6 and sanitises previews. Model actions follow existing approval and privacy gates.

## Risks / Trade-offs

Portable rename cannot prevent a non-cooperating external writer in the interval after the final check. Watch queues can overflow; reconcile from disk on rescan. The local cache contains personal metadata and must stay in private app storage.
