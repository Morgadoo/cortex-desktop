## Why

Roadmap phase **R13** (Arnês), package `harness-uplift-1`, covering part of rows R13.4 `harness-everywhere` and R13.7 `verify-before-done`. The pilot of `harness-bench` measured Cortex's code agent with a cheap model (GLM-5.3-Flash) well under the leaderboard's best harness on the same machine and model: half of ten Terminal-Bench tasks against eight, and no DeepSWE task. The owner's request: when the model alone cannot find the way, the harness must take that effort off it and steer it.

The trajectories of every failed run were read step by step and compared with the other harness's on the same task (`design.md`, section 1). The failures that were Cortex's own came from a small number of causes in the shared turn loop and tools, none of them specific to a benchmark: a turn that ended by accident on an empty or announcing reply; a run that called its work done with a field misnamed or a part left out; older tool results cut one per step, so the model read the same files again and again; a background server that stopped answering when the run ended; commands capped at two minutes with their output lost; and smaller losses (a write refused for a missing folder, a safety side-call per command where every answer is yes, three retries when the provider is down).

## What Changes

- **A coding turn does not end by accident.** An empty reply, or one that only announces a step, gets a note with the next request and the turn goes on. For coding sessions in the app and headless runs alike.
- **A run nobody watches checks its work once before it ends**: the task again, what to hold against it, and the state of git. Headless runs only.
- **Tool results are cut in batches.** Nothing is cut until the request outgrows its share of the window; then the oldest go together, and the cut point is kept with the conversation. The model keeps what it read for many more steps and the provider's cache holds between cuts. For every chat.
- **A line of notes before each tool call** in the coding rules: what the model keeps only in its reasoning does not come back to it.
- **Commands get time and keep their output.** `run` allows two minutes by default and thirty at most, returns the end of the output when it stops a command, and no longer waits on a job left in the background.
- **`fs_write` creates a new file's folders**, inside the allowed folders only.
- **Headless runs**: told that nobody is watching; seven attempts with a capped wait when the provider fails; in a disposable container, background commands outlive the run and the safety side-call is skipped.
- **Later rounds, by cost** (`design.md` §3.4): only tool results count toward the cut of old results; `fs_edit` takes a list of changes, all or none; a long turn folds its earlier steps into a note at a moment the model chooses, past 75 % of its room; the second reading of the task against the diff is streamed and asked for with `--review`.
- Earlier additions of this change are listed in `design.md` §2: the plain view of tool results, the test watch, the run's clock.

Nothing changes in the approval rules of the desktop app: Automático asks where it asked, and "everything allowed" stays behind `--unattended-container`, which only runs inside a container.

## Capabilities

### Modified Capabilities

- `chat/stop-reply`: a coding turn does not end on an empty or announcing reply.
- `code/headless-runs`: the check before a run ends, what the run is told, retries, background commands and the safety side-call in a container.
- `code/task-shell`: a command's time limits, output on timeout, jobs left in the background; `fs_write` creates folders; several edits in one call.
- `performance/turn`: older tool results are cut in batches; tool reports are read as plain text; a long turn folds its earlier steps.

## Impact

- Rust: `cortex-kernel` (new `finish.rs`, `clearing.rs`; `context.rs` takes the cut point), `cortex-store` (`Conversation.cleared_upto`), `chat/turn/engine/` (new `finish.rs`; `steps.rs`, `request.rs`, `prompt.rs`, `runner.rs`, `runner/background.rs`, `tool_output.rs`), `chat/toolkit/terminal.rs`, `chat/toolkit/code.rs`, `chat/cli/headless_code.rs`, `tools/connectors/bash.rs`, `tools/connectors/filesystem.rs` and `filesystem/operations.rs`.
- No change in the window, no new user-facing string, no new dependency, Tauri command, network destination or process-wide static.
- A saved conversation gains an optional `clearedUpto` number; older files read as 0.

## Out of scope

- A setting to run the same check in the app's code tasks, and running the repository's own test command before a turn closes (the rest of R13.7): the check is measured here on headless runs first.
- The stuck guard and the budget with "Continuar" in chats, agents and routines, condensing at an absolute size and on a window error, and short schemas with synonyms (the rest of R13.4).
- A map of the repository, and tool-call repair: no failure read here was traced to them with enough weight; see `design.md`, section 5.
