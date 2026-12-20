## Context

Project membership, agent hierarchy and permission to read a folder have separate meanings. A review must follow the actual transitions between them.

## Goals / Non-Goals

Trace one game interaction through research, review, execution and reuse. No implementation or platform-specific changes on Linux, macOS or Windows.

## Decisions

Use the project as the unit of review. Compare interface actions with backend context and permissions. Cite existing packages before estimating additions. Keep the first trial local and owner-directed so it can precede specialist tools.

## Risks / Trade-offs

Static inspection cannot establish runtime success. Give future packages observable failure cases and keep the analysis under review until merged.
