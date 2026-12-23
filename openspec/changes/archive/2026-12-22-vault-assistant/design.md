## Context
Notes uses a native picker and cortex-vault snapshots. Project search already combines ranked sources.

## Goals / Non-Goals
Share retrieval and keep grants separate on Linux, macOS and Windows. Leave daily notes and side panels unchanged.

## Decisions
Use picker-selected roots and relative Markdown paths checked by cortex-vault. Grounding (layer 1) owns scope and search. Turn built-ins (layer 2) use normal approval for mutations and restrict project calls to the project's root. Commands (layer 3) expose attachment and user-only undo. Keep prior bytes locally and check the written hash before restoring. Use BM25 and only local semantic ranking. Cite a source identifier, path and line.

## Risks / Trade-offs
External edits can invalidate citations and undo. Refuse stale writes and resolve citations only within the original grant.
