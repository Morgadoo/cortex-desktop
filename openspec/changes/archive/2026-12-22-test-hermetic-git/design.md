## Context

The negative worktree test deliberately passes a directory without Git metadata. Isolating fixture initialization alone leaves that call exposed.

## Decisions

Use command-local environment settings in the existing machines layer for test Git processes on Linux, macOS and Windows. Include commands issued by the code under test. Journey children inherit the temporary profile boundary. Compare outer refs and worktrees before and after each nested operation.

Linux sandbox probes require an isolated backend and a private home target. No model actions, approvals, network calls or production sandbox changes are needed.

## Risks

Removing personal configuration can expose implicit commit identities. Supply fixture identities explicitly and keep sandbox denial assertions.
