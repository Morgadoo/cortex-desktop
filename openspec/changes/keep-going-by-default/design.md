## Context

R13.4c shares remaining time and money across a worker batch. R3.28 depends on the saved LimitStop.

## Goals / Non-Goals

Keep productive interactive turns running without changing approvals, sandboxing or external access on Linux, macOS or Windows.

## Decisions

- Layer 1 task settings default missing policy to Warn. Layer 2 separates warning thresholds from hard limits. Chats retain their 24-step interval and no task money or time limits. Explicit step overrides and unattended runs retain Stop.
- Keep the original bounds for delegated work. Exhausting the shared budget ends the parent too. Monthly limits apply independently of warnings.
- Record notices through the existing conversation and event path. Extend the kernel guard's ordered call tracking independently of identical errors.
- Preserve zero in saved settings. For tasks with no step threshold, use only the 1000-step ceiling in either mode. Continue already starts a fresh turn, so read the current settings there and link the stop card directly to the advanced limits. Monthly stops link to the agent budget.

## Risks / Trade-offs

Interactive spending can exceed the displayed threshold. Show actual spend, how to cancel and the advanced Stop option. Preserve the final tools-off step at the hard ceiling.
