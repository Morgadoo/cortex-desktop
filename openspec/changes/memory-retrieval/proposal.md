## Why

R13.5 extends R4 project memory (report 08 §3.B). The current store evicts facts at 200 and an unlimited number of important facts can fill the prompt.

## What Changes

Keep a small core, retrieve related facts locally, expose `recall`, and preserve the source of corrections. Migrate existing memories as required by R13.5. Automatic learning and remote indexing are out of scope.

## Capabilities

### New Capabilities

- `grounding/memory-retrieval`: bounded scoped recall and traceable replacements.

### Modified Capabilities

None.

## Impact

Sealed memory data, prompt selection, built-in tools and the Knowledge page on Linux, Windows and macOS.
