## Context

The engine already classifies announcement-only answers and saves a limit at the final message. Only tool failures reach the kernel guard today.

## Goals / Non-Goals

Catch loops independently of budget enforcement. Keep normal answers final and leave the approval gate and sandbox intact.

## Decisions

- Keep fingerprints of recent calls and results and seen resources in one kernel guard per turn. Trim string arguments recursively. Growing terminal output counts as new information.
- Feed the existing announcement classifier into the guard when an answer has no calls. Code and unattended turns can continue after announcements. Ordinary chat retains its unverified finish. The layer 2 `steps/loops.rs` adapter uses normal turn limits for Continue and local trace signals for nudges.
- Compare the existing task snapshots before and after potentially mutating tool batches using the same local Git capture as verification. Count a batch change once. Where snapshots are unavailable use successful edit and write outcomes. No new model permissions or network requests.

## Risks / Trade-offs

A legitimate repeated action may hit the threshold. Give the model a chance to change course and the person a way to resume.
