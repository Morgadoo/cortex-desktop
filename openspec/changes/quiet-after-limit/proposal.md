## Why

The R3.28 review of turn limits (R13.4a/R13.4c) found that a completed turn can still spend money after hitting a limit. The page sends the next queued message or asks the model for suggested questions.

## What Changes

- Use the saved limit stop to leave queued messages available for manual sending and skip suggestions.
- Return no suggestions from the Rust command for a stopped conversation, before contacting a model.

## Impact

- Chat on Linux, macOS and Windows. Normal turns, limit calculations and the existing limit card stay unchanged.
