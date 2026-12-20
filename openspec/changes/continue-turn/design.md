# Design

## Context

`chat_send` reserves the conversation before queueing. That reservation expires when the run ends. The card sends only `resume: true`, so a delayed request cannot identify the original stop.

## Goals / Non-Goals

One attempt per stop across windows on Linux, macOS and Windows. Preserve ordinary resume actions, approval policy, sandbox, task checkpoints and monthly accounting. No new service or automatic retry.

## Decisions

- Derive the key from the saved conversation ID, stop index and full update timestamp. Pass it through the typed send request. A message index alone can recur after edits. Clearing the persisted stop consumes the key.
- Under the conversation reservation, validate the key against the saved stop in the turn layer before starting work. Persist consumption before any paid call. Reject stale or monthly stops and recheck available funds. Reuse the saved history and task worktree without resubmitting the original input.
- Use the engine's current limit calculation for the Chat preview. Distinguish warnings from binding caps and refresh after settings changes. Disable the card synchronously, show progress and restore it on rejected startup.

## Risks / Trade-offs

A crash after consumption must not silently replay a send. Keep existing interruption recovery. A later stop gets its own key even if the cause repeats. Test both concurrent admission and delayed retries.
