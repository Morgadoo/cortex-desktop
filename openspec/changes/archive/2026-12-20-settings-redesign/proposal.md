## Why

R2.30 addresses the owner's 20 December Settings review, items 22–27. Uneven navigation and long lists hide local options. Typing model IDs makes first setup error-prone.

## What Changes

Align navigation, show local and OpenAI-compatible choices first, group third parties, and offer model checkboxes on request. Discovery belongs in basic setup because beginners need it to avoid typing IDs. Group and search downloads, shorten instructions and show Whisper progress in a ring.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `settings/levels`: compact model setup and navigation within the existing levels.

## Impact

Shared webview, provider IPC, Rust provider client and translations on Linux, macOS and Windows. No changes to inference, storage formats, or profile routing.
