## Context

Parallel merges reused IDs and left multiple summaries in the plan.

## Goals / Non-Goals

Preserve each delivery and outstanding check across Linux, macOS and Windows. No application layers, permissions or UI strings change.

## Decisions

Match by package name and first-parent history before assigning IDs. Count only attached detail rows, including suffixes, conditional phases and three unsized preparation rows. Separate G from R2, omit G2 and count R8.27 once. Keep the unconfirmed P size visible. Link the tracker to the totals.

## Risks / Trade-offs

A concurrent merge can invalidate the counts. Compare the local upstream ref again and repeat the recount if it advances. Keep incomplete evidence explicit even after a merge.
