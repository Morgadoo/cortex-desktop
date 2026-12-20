## Context

R13.4a counts a worker's usage when its batch ends and forces a summary step after a cap. Each worker ran its own turn under the task's cap, so N workers could spend N caps before the parent noticed.

## Goals / Non-Goals

Keep a turn's spend within its cap plus the calls already in flight, one per worker, and make the stop free. No prediction of a call's price.

## Decisions

- `SharedBudget` is made per tool batch from what the parent has left (cap minus spent, and its deadline). The worker's host carries it; a worker's turn takes it in place of the task's own caps (its agent's month still applies).
- Workers already report their totals after each call; the worker host records them in the shared sum and emits the parent's total live. Every worker's budget check reads the sum, so a worker whose sibling exhausted it ends at its next step.
- The reserve is a check, not an estimate: no call starts when what is left is zero or less. The summary call cannot be priced in advance, so with the money gone the turn ends with a fixed translated answer (no threshold to tune); the saved work and Continue carry on from there. With money left (time or step limit) the summary stays.
- A worker stopped this way reports `Failed` without its retry for a report.
- The 80% notice uses the existing notice path, once per turn, below the cap only (past it the limit notice speaks).

## Risks / Trade-offs

A single-agent cost stop no longer gets a model-written summary; the fixed answer and notice replace it. Calls in flight when the sum is reached still complete and are counted.
