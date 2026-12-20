## Context

Code home receives the same activity events as the board. Its cards and quick session live in the webview chat layer.

## Goals / Non-Goals

Make decisions visible first on Linux, macOS and Windows. Keep existing task commands, sandbox, approvals and confirmations. No network or storage migration.

## Decisions

Group by live activity in a pure Code model. Keep queued work distinct from running via a clock, and finished work distinct from actual merges. Refresh counts on events. Use named icon buttons, native disclosures and the existing popover.

Automatic uses a separate worktree for registered repositories and the selected folder otherwise. Keep explicit on/off preferences.

## Risks / Trade-offs

Folded history can hide cleanup; its count stays visible. Never retry a failed worktree creation in the main checkout.
