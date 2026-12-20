## Why

R5.16 (canonical vision §10, decision F1): Decider Flash v1.3 got 57 of 68 cases right against 52 for the local chat reader. Its separate 3.8 GB download and memory cost justify an advanced choice.

## What Changes

- Offer the measured community conversion on request and use it locally when ready.
- Keep the chat reader as default and fallback. Changes to composer actions, routing policy and automatic installation are out of scope.

## Capabilities

### Modified Capabilities

- `models/local-catalog`: offer the pinned decision weights.
- `models/decisor`: select Flash under advanced settings and recover from failed reads.

## Impact

The Rust catalogue, local reader, settings and generated interface types change along with the webview and five translations. No new service or dependency.
