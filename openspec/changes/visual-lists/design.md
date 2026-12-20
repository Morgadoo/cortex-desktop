## Context

Home and project summaries share ActivityDays. The webview already owns work state, local preferences and a glyph picker.

## Goals / Non-Goals

Keep navigation and actions available at every density on Linux, macOS and Windows. No commands, file access, network or model actions are added.

## Decisions

Keep seven fluid columns and sibling details. UI modules render status, view controls and avatars. Pages derive project counts and board columns from existing state. Use the existing avatar field for validated glyph choices and core preferences for independent layout choices. Review belongs with decisions waiting for the person.

## Risks / Trade-offs

Project recency depends on timestamps available locally. Avoid exposing confidential titles. Allow horizontal scrolling on a narrow board.
