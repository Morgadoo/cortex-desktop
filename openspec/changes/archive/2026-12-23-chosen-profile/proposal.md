## Why

R8.49 (continuous interface rounds, from the owner's request of 22 December recorded in `docs/visao-do-dono.md`). A person who chooses Balanced, or lets Cortex choose for each message, finds a model's technical name in the composer when they open the chat again: the turn stores the model the profile resolved to, and the choice is lost. The next message then runs on that fixed model, also when it was picked for a simple question. Besides this, the composer shows "Automatic" twice, for the approvals and for the model, with two meanings.

## What Changes

- A chat keeps the profile the person chose, next to the model that answered, and the composer shows the choice again.
- The choice that picks a profile for each message is called "Adaptive" (pt "Adaptável"). "Automatic" stays the name of the approval mode, as the owner chose.

## Out of scope

- How a profile resolves to a model, and how a profile is picked for a message.
- The model shown under each reply, which stays the one that answered.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `models/profiles`: the chat records the choice next to the concrete model.
- `models/automatic`: the name the interface uses.

## Impact

`cortex-store` (one optional field in a chat), the turn engine, the chat list the page reads and the composer, on Linux, macOS and Windows alike. Renamed strings in five languages. No permission or network change.
