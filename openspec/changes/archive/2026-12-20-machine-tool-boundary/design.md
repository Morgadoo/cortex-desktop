## Context

The machine screen already runs in the guest. The browser, search and filesystem implementations run on the desktop.

## Decisions

Keep the policy in toolkit/machines (layer 1). In the shared turn engine remove host tools before deferral and delegation. Reject attempts to invoke them even with approval. Derive the decision from the persisted machine configuration on every turn, independent of engine availability. This works on Linux, macOS and Windows without starting a guest or changing the proxy.

## Risks / Trade-offs

Until guest connectors exist the agent must use its machine screen. Explain this in the agent interface and keep ordinary chats unchanged.
