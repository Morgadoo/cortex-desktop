## Context

A code task's tools get a `SessionScope` whose only root is the task's worktree (R1.4, R3.2). The Shell's `run` in a task runs in the task's sandbox: a Podman container, or bubblewrap with the computer's programs (R6.9, R3.17). The model can also start a background command with `terminal_start` (R3.5). That tool runs `sh -c` in the worktree on this computer, with no sandbox, under a gate of its own in `turn/engine/runner.rs`: Plan refuses, Ask asks, Auto ("Faz tudo") asks the Decisor and the Auto check, and Autonomous runs it.

## Goals / Non-Goals

**Goals:** a model in a code task cannot use a background command to reach outside the worktree without the user seeing a card that says so. Tests that pin R1.4's four properties without a model.

**Non-Goals:** sandboxing background commands, and offering `run` with the Shell off. Both are in R3.18.

## Decisions

**D1. The background command of a code task counts as "hard to undo".** `risk_here(...)` gains `OUTSIDE_SANDBOX` when the scope has a worktree root. The existing `start_gate` then does the rest, with no new branch. Ask and Auto show a card. Autonomous, and an unattended run (paused or not), refuse with "nobody is watching" (R6.4). Plan refuses.
*Alternative:* a new `StartGate` state for tasks. Rejected: it would repeat the rules `start_gate` already has for hard-to-undo calls.

**D2. The card says why.** The Ask branch now calls `approve_why` with `Why { always: risky }`, so the card shows "Pergunta mesmo no modo atual: {reason}". For other hard-to-undo commands the card now says why too; before, it showed no reason. The sentence lives in `cortex-kernel` beside `PROTECTED`, so the window's test that every kernel reason is translated covers it.

**D3. No setting.** Asking before something runs outside the sandbox is not a matter of taste, and R3.18 removes the cause. The owner's rule (a setting where options are equally valid) does not apply.

**D4. Tests call the turn's own path.** `isolation_tests.rs` creates two repositories and a task in each with the app's own functions. It builds each chat's scope with `scope_for` and calls `execute_with` with the real filesystem and Shell connectors. The worktrees sit under a protected app-data folder, as in the app. The sandbox part is skipped where neither Podman nor bubblewrap can run.

## Approval and sandbox

Nothing new runs. A background command in a code task now always has a card, and the card names the risk. Unattended runs never start one.

## Platforms

Same on Linux, macOS and Windows: the gate is platform-independent. The sandbox part of the tests runs on Linux with bubblewrap or Podman, and is skipped elsewhere.

## Layers

`cortex-kernel` (kernel) gains a constant. The change in `chat/turn/engine` stays in the chat layer. `check-layers.py` is unchanged.
