## Why

Roadmap phase **R3**, package R3.24 `worker-conversation-id`. Every worker the `delegate` tool started failed at once, with 0 steps, and reported "invalid conversation id" followed by its own id, `<chat>-worker-<32 hex>`. A worker runs in a temporary conversation of its own, named after its chat. Since the agent kernel (19/11) saved that conversation, a chat made by the window (a uuid, 36 characters) gave a worker id of 76 characters, and a conversation's id names its file, so the store takes at most 64. The save failed before the worker's first model call.

## What Changes

- **A worker's id fits.** `cortex-store` names a worker's conversation `<chat>-worker-<8 hex>`, always a valid conversation id; a chat id too long to carry the suffix gives `worker-<32 hex>`.
- **What a worker makes is its chat's.** `owner_chat` turns a worker's id back into its chat's, and an artifact's origin uses it, so a worker's artifact belongs to the chat that started it. The checks on ids that come from the window stay as they are.

## Capabilities

### New Capabilities

- `chat/delegate-workers`: a `delegate` worker runs in a conversation of its own that the store accepts, and what it makes belongs to its chat.

## Impact

- Rust: `cortex-store` `store.rs` (`worker_id`, `owner_chat`), `chat/turn/subagents.rs` (the worker's id), `chat/toolkit/canvas.rs` (`origin_of`).
- No new dependency, Tauri command, setting or window change.
