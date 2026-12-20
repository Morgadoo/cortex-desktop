# Proposal

## Why

R7.15 addresses the owner's 20 December dictation report, sections 1 (no live words) and 2 (slow finish). Native recognition reloads weights for each preview and Stop decodes the entire recording again.

## What Changes

- Share one local speech model across warm-up, previews and final recognition. Show loading, readiness, actual device and finishing state. Add advanced startup and idle controls.
- Commit phrases at pauses and preview the open phrase at the caret. Preserve recording controls, other engines and surrounding edits.
- Enable native models by default and Vulkan on Linux, retaining an explicit lightweight build. Prefer Parakeet v3 int8 without a usable GPU and respect explicit choices.

## Capabilities

### New Capabilities

- `chat/live-dictation`: local speech readiness, recording feedback and phrase recognition.

### Modified Capabilities

- `models/local-runtime`: change the default feature policy while preserving feature gating.

## Impact

The app's models layer, Tauri commands and events, composer, voice settings, translations and build workflows change. The separate R7.13 service, new network access, new engines and changes to provider billing or submission policy are out of scope.
