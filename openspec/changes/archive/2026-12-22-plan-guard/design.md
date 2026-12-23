## Context

Preparation rows have IDs only. Package rows pair an ID with a backticked slug. Summary and history tables reuse references.

## Goals / Non-Goals

Check detail identity and attachment only. No Markdown renderer or automatic repair.

## Decisions

Use a manually invoked Python script in the tooling layer on Linux, macOS and Windows. Read only the UTF-8 plan. Recognize headers and separators, track contiguous rows and retain detail context across breaks until another section or table. Index first lines independently by exact ID and slug.

## Risks / Trade-offs

Header changes can invalidate recognition. Fail visibly if no detail rows are found.
