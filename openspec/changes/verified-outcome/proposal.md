## Why

R13.7a: a model can end a turn by announcing work or printing a tool call. A code task can also reach review with failing or missing tests.

## What Changes

Check the final answer and this turn's edits and test results. Show what is missing on the task and in routine results.

## Capabilities

### Modified Capabilities

- `code/tasks`: require evidence before showing completion or review.
- `agents/run-artifacts`: explain unverified outcomes in run reports.

## Impact

Shared Rust engine, persisted run reasons, generated types and five interface translations on Linux, macOS and Windows. No new permissions or network access.

## Out of scope

Running tests automatically or judging whether they cover the requested change.
