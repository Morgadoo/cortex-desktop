## Why

A reply that is being written is saved beside its chat so that closing Cortex does not lose it. It was saved only when new words arrived more than a second after the last save, so words followed by a silence (a model that writes a line and then spends minutes on its next step) were lost. Temporary chats were saved the same way and their files were never removed. A chat whose reply had failed, opened again, offered only to continue with the same model.

## What Changes

- What a reply has written is saved within a second even when the model then goes silent.
- A temporary chat's reply is never saved, and startup removes what earlier versions left for one.
- The card of a failed reply, in a chat opened again, offers "Use another model" with the same picker and rules as during the session. The models the turn gave up on are kept with the failure.

## Capabilities

### New Capabilities

- `chat/unfinished-replies`: what survives a reply that did not finish.

### Modified Capabilities

None.

## Impact

`src-tauri/src/chat/turn/engine/`, `cortex-store` (the saved failure gains an optional list), `resume-card.ts`. Older chats load unchanged.
