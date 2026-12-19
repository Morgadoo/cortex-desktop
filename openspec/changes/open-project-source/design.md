## Context

R4.5 returns a heading or decision ID. A heading can be reused, and background retraction can lag behind a search.

## Goals / Non-Goals

Follow exact citations on Linux, macOS and Windows. Preserve existing readable tags and personal project content.

## Decisions

- In grounding, use the notebook ownership record and decision sources to filter search and turn context at read time. Keep saved history unchanged.
- Bind search results to their project and check the cited section against the current content. In the webview, resolve a unique target in the requested tab and flash it after rendering. Never choose by proximity or prefix.
- Use existing local project reads and Markdown sanitisation. No new tool, file permission or model action.

## Risks / Trade-offs

Older heading-only citations cannot prove historical identity. Reject duplicates and missing headings; a changed section with verifiable search evidence can require a new search.
