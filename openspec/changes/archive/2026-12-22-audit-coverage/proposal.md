## Why

R6.11b (R6, review of 19 December, §5 item 13) needs a consistent answer to which service could receive media or vectors and why. A caller that requires a receipt must know when the encrypted log cannot accept one.

## What Changes

- Record one destination and policy decision per remote voice, image, video or vector operation, excluding content and sensitive address components.
- Require a sealed receipt before dispatching these remote operations. Report unavailability in the window and CLI and preserve local processing.
- Keep joint verification with R5.10b pending. Changes to turn routing, attachment consent, the Hex client and provider configuration are out of scope.

## Capabilities

### New Capabilities

### Modified Capabilities

- `permissions/activity-log`: cover media and vector decisions and enforce required receipts across clients.

## Impact

Rust audit storage, egress callers in multimedia and grounding, and localized error reporting on Linux, macOS and Windows. No new service, dependency or setting.
