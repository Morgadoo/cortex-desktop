## Context

Task creation returns a bound conversation before the lists refresh. The shared composer still belongs to the previous view during that wait. Worker activity arrives as free text. Rust tool discovery overrides the task environment.

## Goals / Non-Goals

Keep replies, builds and reviews scoped to the task. Preserve existing approval and network rules on Linux, macOS and Windows. No new sandbox backend.

## Decisions

- Navigate synchronously using the returned conversation before refreshing. Preserve the destination across asynchronous preparation.
- Translate worker labels at their source and counts in the webview. Keep tool details intact.
- Use the existing per-task cache key in the shared shell environment and remove the tool override. Filter build paths at untracked enumeration, preserving indexed files and Git exclusions. Use existing layer 1 code and cortex-machines.
- Pin the CLI as a devDependency. The existing seed copies node_modules and exposes its binaries without granting access to a host npm cache. Prefer the installed CLI in the wrapper and retain the pinned fallback for fresh checkouts. No additional mount, permission or network request in seeded tasks.

## Risks / Trade-offs

The CLI adds transitive development dependencies; check the lockfile and advisories. Existing checkouts need a dependency refresh. Tasks with seeding disabled need dependencies supplied separately.
