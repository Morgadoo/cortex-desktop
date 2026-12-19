## Why

R13.4c, part three of R13.4 (Código). On 19 December a code task with a USD 0.30 cap ran three parallel `delegate` workers and ended at USD 1.69: each worker had a cap of its own, and the parent counted what they spent only when the whole batch ended. The forced last step was also a paid call, so the stop itself could go past the cap.

## What Changes

- The workers of a batch share what the parent turn has left, in money and time. Each worker call adds to one running sum as it completes; the window shows the parent's total live.
- No model call starts once the money is gone, the summary included. The turn ends with a fixed, translated answer and the existing limit notice and Continue. A time or step stop with money left keeps its summary.
- One translated notice the first time a turn passes 80% of its cost cap.
- The cost notice states what was really spent when that went past the cap.

## Capabilities

### Modified Capabilities

- `code/tasks`: turn accounting and limits.

## Impact

Shared Rust engine (`chat/turn/engine/`, `chat/turn/subagents.rs`, a new `chat/turn/shared_budget.rs`) and translations on Linux, macOS and Windows. No IPC types, permissions or network access change.

## Out of scope

Predicting a call's cost before it starts, a reserve per worker, the Continue double-click (R13.4b), and budgets for chats and routines without a code task's cap (R13.4).
