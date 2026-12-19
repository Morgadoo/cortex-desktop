## Context

R3.10 runs one ACP process per turn. Its permission callback reduces three decisions to two and session load errors trigger a fresh session.

## Goals / Non-Goals

Support interactive ACP v1 on Linux, macOS and Windows. Keep existing agent IDs, session replay suppression and usage accounting. Registry installation and a sandbox are separate work.

## Decisions

- Layer 1 (`models/acp`) keeps the pending request, authenticates once on demand and retries it. Layer 2 (`turn/external_turn`) asks through the host. The agent handles credentials. Cortex continues to offer neither filesystem nor terminal access; the agent runs with its existing OS permissions.
- Render plan snapshots and unified diffs from supplied text in fenced blocks through the existing sanitised task transcript. Never open an agent-supplied path.
- Keep all three approval decisions and use revocable conversation grants scoped to the agent and action. Exclude transient call IDs. Never upgrade a single approval to a permanent one.

## Risks / Trade-offs

Agents can remember an ACP always option themselves. Revocation in Cortex controls only its own responses. Missing methods and repeated authentication errors must terminate without a retry loop.
