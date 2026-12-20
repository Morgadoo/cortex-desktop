## Why

R5.18, from `harness-uplift-1` §§3.5 and 5: five of 32 DeepSWE runs stopped without edits, often citing a missing `main`. Retrying on summary wording alone scored worse.

## What Changes

Give Code the actual checkout facts, ask once about an unexplained empty diff, and bound model input from tools. Benchmark scoring and general retry policy are out of scope.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `code/task-shell`: shared desktop and headless task context and completion.

## Impact

Rust Code tools, turn engine and kernel result rendering. No new UI, dependencies or network destinations.
