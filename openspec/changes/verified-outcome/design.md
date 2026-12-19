## Context

The engine sees tool results before truncation. The board counts changes since the task base, which can include earlier turns. Routine reports already use the saved run problem.

## Goals / Non-Goals

Use the same decision on Linux, macOS and Windows. Preserve limits, cancellations, tool failures and older records. Do not execute model text.

## Decisions

Collect the last recognised test exit from actual shell results. Compare the task worktree at the turn boundaries. Pass the reason to the existing task and routine recording paths. Keep the cumulative diff for review and use Needs you for unverified tasks.

Live runs keep an optional reason alongside the stopped state. Headless reports use `unverified` and exit code 4. Routine history retains its existing unsuccessful status with a structured problem. Older records omit the reason.

## Risks / Trade-offs

Announcement and test command recognition are heuristic. Prefer a narrow match to rejecting answers that explain a tool. A simultaneous edit in the same worktree may also count.
