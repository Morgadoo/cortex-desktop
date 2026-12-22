## Context

The main IIFE includes inactive pages. Sidebar counters and agent actions share their modules.

## Goals / Non-Goals

Reduce initial work on all desktop platforms without changing routes or adding permissions.

## Decisions

Split only the main window with esbuild ESM. Keep shared helpers available to the shell and load page constructors by local dynamic import. Retain the existing state notifications and await model readiness for setup decisions. No new commands, file access or model actions.

## Risks / Trade-offs

First navigation pays local import latency. Guard against stale navigation, measure the entire initial graph and test packaged routes on Linux. Native macOS and Windows smoke tests require their respective hosts.
