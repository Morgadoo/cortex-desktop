# Proposal

## Why

R13 (`loop-guard-v2`, R13.33) and R6 (`audit-coverage`, R6.11b) follow-up, from the owner's request of 21 December 2026 (`docs/visao-do-dono.md`, "Quando parece que o Chat parou"). When a chat creates an artifact and the save fails, the model tries again and the chat shows the same error over and over, sometimes with the whole document as the artifact's title and a loader that never ends. On a Linux system with no default keychain every save fails, and repairing the keychain has no effect until Cortex restarts.

## What Changes

- Stop the turn at the first save refused because the artifact store is locked, and after three attempts in a row that carry no content. Say the cause once and offer Continue once, with the stop card and stop key the turn limits already use.
- Name the cause with the texts provider settings already show: no default keychain, or a keychain that is locked or not answering.
- Try the keychain again on each explicit send, Continue or provider save. Continue asks the model nothing while the save would fail again. A repaired keychain works without a restart.
- Show an artifact as created only when its save is confirmed. A failed attempt the model made again stays in the activity list; the last one has a card. Never show content sent as a title.
- Tell the model which field was missing, and describe the title and content fields better.

Out of scope: retrying by itself, saving in the clear, replacing a key that existing data needs, other artifact makers (images, video, office import), a general retry policy for tools. No new setting and no migration.

## Capabilities

### New Capabilities

- `chat/artifact-recovery`: how a chat stops, explains and resumes when an artifact cannot be saved.

### Modified Capabilities

- `artifacts/store`: a key that could not be read is tried again without a restart.

## Impact

`cortex-store` (why the profile is locked, a `storage` stop reason), the app's keychain layer, the `canvas` tool and turn engine, `chat_send` and `chat_save_provider`, the chat's canvas and stop cards, five translations and a Linux journey. Linux is the only target for now (owner decision of 22 December 2026). The code has no platform branch; the macOS and Windows checks are deferred.
