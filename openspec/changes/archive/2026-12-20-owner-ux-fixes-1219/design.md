## Context

Chat and Projects use separate sidebar lists. The history searches for draggable and dragstart found no earlier sidebar handler. Project.icon accepts legacy emoji and defaults to empty.

## Goals / Non-Goals

Make moves and identity visible across all desktop platforms. Leave permissions, repository records and project membership rules alone.

## Decisions

Keep separate device preferences for the two navigation groups. Order all pillars before filtering hidden Código so its position survives. Use the same drag targets and Alt+Arrow shortcuts in both sidebar layouts, keep New Chat fixed, and reset both groups from either navigation context menu. Both Tauri builders that load the app page disable native drop handling for HTML5 drag events.

Use the webview shell for local order preferences and temporary project targets, and the existing chat update command for moves. Record the first eligible banner impression. In the webview UI layer, encode a validated glyph and palette key in the existing icon string. Match project folder sources to checkout paths and derive fallback labels locally from remote metadata.

## Risks / Trade-offs

Ambiguous folder ownership could mislabel a checkout; fall back to repository identity. Preserve legacy icons as text. No commands, file access or model actions are added.
