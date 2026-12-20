## Context

R6.26 intersects changed paths when Changes opens. The catalog generator sorts with localeCompare, so byte order cannot identify a valid catalog.

## Decisions

In layer 1 (`code/overlaps.rs`), filter only shared `.json` paths. Read the base blob through the existing Git wrapper and regular files within the two task roots. This local review on Linux, macOS and Windows grants no new command or model access and writes nothing.

Compare top-level values including absence. Equal outcomes are compatible. For unique string arrays, treat strings as keys only if surviving base entries retain their order. This accommodates different sorting locales.

## Risks

When a common base or safe comparison is unavailable, keep the note. Semantic compatibility does not guarantee a clean line-based Git merge.
