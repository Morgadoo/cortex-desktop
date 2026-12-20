## Context

The app already follows terminal records. Each CLI turn owns its ChatState and its cancellation handle.

## Goals / Non-Goals

Support Linux, macOS and Windows using the same profile files. Keep existing tool allowlists and sandbox gates. No network listener, agent integration or process signals.

## Decisions

Automation owns a versioned append-only control channel and a registry courier. A CLI host polls complete lines every 300 ms, routes stop and steer through ChatState, and queues literal chat messages. The base approval layer arbitrates one request at a time and records the deciding surface. Print mode opts in with --ask. The window uses the existing run view and an advanced preference.

## Risks / Trade-offs

The profile trusts the OS user. Validate live identity, sequence and request IDs, seal lines, omit confidential arguments and never persist grants. Timeout denies. Polling adds a short delay; acknowledgements record refusals.
