## Context

Each sealed artifact version holds Markdown and JSON ownership data. A project grant identifies a picker-approved local root.

## Goals / Non-Goals

Keep editing, consolidation, restoration and scoped retrieval. Do not grant additional folders or introduce network access.

## Decisions

In grounding, map the preamble and level-two sections to portable Markdown names in Caderno. Convert local anchors to wikilinks. Preserve complete versions in history notes and retain the sealed artifact. Record verified paths locally per project and root. Use cortex-vault path checks and exclusive creation; reject conflicting changes. Read current pages for context on each turn. In the webview, route notebook navigation to project Notes once attached. The picker authorizes local publication on Linux, macOS and Windows.

## Risks / Trade-offs

Markdown is readable outside Cortex. Explain publication before selection. A failed transfer must be retryable. Detaching leaves notes in place and preserves access to the artifact.
