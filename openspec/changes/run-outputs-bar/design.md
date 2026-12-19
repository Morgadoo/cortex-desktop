## Context

Agentes treats one chat as one run. The conversation model changes on later turns, and Activity's fallback rules use mutable task and agent settings.

## Goals / Non-Goals

Keep the starting details stable and every output reachable on Linux, macOS and Windows. Leave Activity and the definition of a run unchanged.

## Decisions

- At the first turn's existing save, the turn engine records the routed model and speed and the execution context (worktree, machine or computer). The store exposes the optional snapshot through the index. Missing data stays absent, including when a person continues an older chat.
- The webview uses only this snapshot for historical details. Filter by chat and agent before splitting the report-first list at four. A native button reveals the remainder and moves focus to the first newly available result. Each result still opens beside its chat.
- These changes reuse local conversation storage and existing artifact access. They introduce no new commands, file access, model actions, approvals or sandbox exceptions.

## Risks / Trade-offs

Older rows may show only results. This avoids attributing today's configuration to a past run. The snapshot describes the start, even if a later reply uses another model.
