# Design

## Context

The owner decision of 21 December 2026 scopes R13.38a to independent measurement under R6 Agents. The earlier pilot remains separate. The Harbor and container workflow in `e2e/harness-bench/` and the real app journeys have different prerequisites. This suite measures submitted results only.

## Goals / Non-Goals

- Give every solver the same visible problem and grade answers later in a fresh process.
- Make failures reproducible offline with a fixed denominator and a clear reason per case.
- Exclude solver invocation, interactive environments, rendering, live research, timing, cost, ranking and changes to Cortex.

## Decisions

### Keep the entire tool in the developer test layer

Under `e2e/cortex-benchmark/`, the CLI, fixture loader and exporter, answer parser, six domain verifiers, report writer and tests all belong to the external e2e test layer. They have no dependencies on the production layers in `docs/architecture.md`. Use Python 3 standard library modules including pathlib, json and unittest. Resolve bundled files relative to the tool and use UTF-8 with explicit LF output across Linux, macOS and Windows. No shell, display, GPU or installed app is required.

### Use a versioned public contract

A trusted manifest enumerates exactly one stable ID per domain and level. Reject duplicate IDs, missing combinations and inconsistent fixtures before export. Change the suite version whenever inputs or grading semantics change. Export writes one JSON document to stdout with the version and ordered public cases. Each specifies inputs, units, coordinate conventions, tie rules, mandatory constraints and answer shape. Keep controls and reference data separate. A developer can give just the export to an independent solver.

Grade reads a version and an object keyed by case ID from stdin. It reloads trusted fixtures, ignoring any submission as a source of grading rules. The two operations share no mutable state. A single stream avoids candidate-controlled filenames and directory traversal.

### Increase difficulty within each domain

| Domain | Level 1 | Level 2 | Level 3 | Independent check |
| --- | --- | --- | --- | --- |
| 2D pixels | Filled rectangle | Reflected motif | Overlapping colours with cutouts | Rasterize each visible colour on the fixed grid |
| 3D voxels | Solid block | Stepped tower | Hollow structure with doorway | Construct occupied cell sets per material |
| Robot grid | Open route | Wall detour | Ordered checkpoints | Compute the shortest legal move list with a published direction priority |
| Animation | Linear segment | Multiple segments | Two tracks with holds | Compute integer positions at every requested tick |
| Data | Sum rows | Filter and group | Group and rank with ties | Recompute integer totals and apply the published secondary key |
| Sources | One matching record | Superseded claim | Conflicting dated records | Select ordered supporting IDs by stated authority, cutoff and tie rules over bundled fictional facts |

Use explicit visible shape dimensions, axis order, palette or material IDs and bounds. Require nonempty reference masks. Validate complete dimensions and legal values before comparing occupied sets. For each required mask, ten times the intersection size must equal or exceed nine times the union size. A missing mask fails. Never average scores. Enforce required anchors, clear openings, forbidden cells and other stated constraints even at high overlap. For the other domains compare exact JSON types and values, ignoring object key order and preserving array order. Choose animation ticks with integral results. Verify independently of candidate claims and of test controls.

### Limit authority and account for every case

Explicit developer invocation authorizes reading bundled fixtures and the supplied stream and writing results to stdout. The boundary is data-only processing with ordinary user permissions. No OS sandbox is assumed. Never evaluate strings, import submissions, spawn commands, open submitted paths or URLs, inspect credentials, call models or transmit data. Bound input bytes, nesting, numeric sizes and collection lengths before expensive work. Reject duplicate keys, non-finite numbers and boolean substitutions for integers.

Iterate the manifest even for empty input. An unreadable, oversized or ambiguous envelope, unknown ID or version mismatch yields 18 failures. A missing, incomplete, mistyped or otherwise invalid individual value fails only its case. Extra fields cannot override checks. Emit canonical JSON with suite version, ordered IDs, domain, level, pass boolean, fixed reason code and passed/total counts overall, by domain and by level. Exclude timestamps, paths, answer text and exception details. Keep reports local and leave persistence to the developer.

## Risks / Trade-offs

- Public fixtures can be memorized. Treat scores as evidence for this version only and distribute only the public export for independent runs.
- A verifier bug can reward a wrong result. Hand-check positive examples and plausible wrong answers separately from verifier construction, then test threshold and constraint failures.
- A damaged JSON document prevents reliable recovery of individual answers. Preserve the full denominator and distinguish document errors from individual failures in the report.
