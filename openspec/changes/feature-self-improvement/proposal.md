## Why

R8.5 (report 02 §5.4 f7, decision A4) keeps autonomous improvement out of the default desktop build.

## What Changes

- Require the opt-in Cargo feature `self-improvement` for automatic learning, proposals and pruning.
- Hide unavailable switches and test both builds. Manual evaluations, extensions and their sandbox remain in scope for the core build (docs/extensoes.md §2, Q-X1). Changing those facilities is out of scope.

## Capabilities

### New Capabilities

- `grounding/self-improvement`: control autonomous learning at build time.

## Impact

Chat turns, maintenance, knowledge settings and Rust CI on Linux, macOS and Windows. No new strings or network destinations.
