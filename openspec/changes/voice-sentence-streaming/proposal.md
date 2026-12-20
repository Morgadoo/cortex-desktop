## Why

R7.1 (report 06 §§2 and 9.1, phase 0): voice waits for a full answer, gives no feedback during tool calls and can listen indefinitely to a silent device.

## What Changes

Speak complete sentences during generation, log first playback latency locally, show tool activity with one spoken acknowledgement, default the existing pause to 700 ms and offer a microphone picker after three seconds without signal.

## Out of scope

New engines, live recognition, composer meters and a diagnostics page.

## Capabilities

### New Capabilities

- `chat/voice-conversation`: hands-free turn feedback and recovery.

### Modified Capabilities

None.

## Impact

Shared webview voice, chat events, audio settings and five languages on Linux, macOS and Windows. Each sentence uses the configured speech service.
