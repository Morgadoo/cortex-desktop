## Context

Both clients use the Code prompt and turn engine. Git status alone would mistake a successful commit for an empty task.

## Goals / Non-Goals

Recover once when a checkout remains unchanged. Keep existing step and time limits and tool permissions.

## Decisions

Use the toolkit layer's hardened local Git helper on Linux, macOS and Windows. Resolve refs without fetching. In the turn layer compare the starting HEAD and final status at acceptance, and use the existing temporary model note and done-check switch. Bound command output in the kernel view and reuse filesystem line ranges. No additional approval or sandbox access is granted.

## Risks / Trade-offs

Skip uncertain Git state and dirty endings to avoid asking for redundant edits. A short explicit explanation lets read-only tasks finish. A smaller page can cost another read.
