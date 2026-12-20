# Proposal

## Why

R13.4b (19 December review §5 item 2, following R3.6) protects a stopped turn from duplicate work and charges when two windows or retries choose Continue.

## What Changes

- Accept one continuation per saved stop and preserve the conversation and worktree.
- Show the renewed ceiling and immediate progress in Chat. Keep exhausted monthly budgets blocked.

## Out of scope

Changing budget policy, replaying tools, or changing recovery from ordinary cancellations.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `code/tasks`: single-use continuation after a limit.

## Impact

Rust turn admission and saved stop, send IPC types, Chat card, five translations and regression tests on Linux, macOS and Windows. No new services.
