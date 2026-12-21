## Why

R7.2 (report 06 §9.3): the first playback log misses the pause after speech and cannot show which stage causes long waits.

## What Changes

Measure observable hands-free stages locally and show sample counts, median and p95 with reset under Advanced voice diagnostics on Linux, macOS and Windows.

## Out of scope

New engines, future routing and delegation events, recording, persistence and telemetry.

## Capabilities

### Modified Capabilities

- `chat/voice-conversation`: add local latency diagnostics.

## Impact

Webview voice callbacks, audio settings and five translations. No new IPC or permissions.
