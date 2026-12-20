## Context

The picker only lists existing projects. The wizard closes before opening the editor and can reuse a draft after its source changes. Native summaries have several different markers.

## Goals / Non-Goals

Support Linux, macOS and Windows with the same webview. Keep R4.11 repository and role work separate.

## Decisions

Reuse the project save operation and the existing sharing confirmation. Store project identifiers with the agent in the automation layer. Present membership controls in pages. Links are organisational only. They grant no model, file or command access. Reuse local needs detection for suggestions and keep approval and sandbox boundaries intact. Retain the wizard behind the editor and invalidate stale drafts. Use native details and a shared UI stylesheet for keyboard operation, focus and direction.

## Risks / Trade-offs

Ignore deleted projects when showing memberships. Reconcile the agent fields with R4.11 before merging. Keep suggestions optional to avoid silently granting access.
