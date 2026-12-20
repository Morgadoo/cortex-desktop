## Context

The CLI bypasses desktop worktree preparation. Task commands use cortex-machines, separate from ordinary chat execution. Git replaces refs through sibling lock files.

## Goals / Non-Goals

Support offline tests and commits without mounting personal configuration or changing approval policy. Leave Podman images and ordinary chat alone.

## Decisions

- Share dependency seeding at toolkit layer 1. Copy only project-ignored dependencies, respect private exclusions and skip target. Respect a local repository preference in both entry points.
- Give each foreground command a private repository and read-only history. Transfer only the recorded branch through a clean Git repository with strict object checks. Verify connectivity and gitlinks before a checked ref update and rebuild the index on the host. Disable hooks, filesystem monitors and submodule inspection. Keep the original base for headless reports; remove the temporary branch with its worktree.
- On Linux expose only selected installed tools and caches read-only. Keep writable build output in the task and retain network isolation. Branch creation is portable; macOS and Windows retain their existing command backends.

## Risks / Trade-offs

Host review uses Git with `--attr-source` support. The original task base supplies project ignore rules; only validated commits supply attributes. Linked tasks ignore worktree cache tags. Linux commands use a private sibling of the mounted package cache, with a 256 MiB budget checked during execution and before import. Sampling can allow a transient overshoot. The Rust CI runner does not guarantee Bubblewrap or user namespaces; set `CORTEX_REQUIRE_BWRAP=1` when running on a capable host.

Full copies take space. Cached dependencies can be stale. Concurrent branch changes must cause a conflict rather than overwrite another writer.
