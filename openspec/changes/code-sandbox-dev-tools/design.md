## Context

The CLI bypasses desktop worktree preparation. Task commands use cortex-machines, separate from ordinary chat execution. Git replaces refs through sibling lock files.

## Goals / Non-Goals

Support offline tests and commits without mounting personal configuration or changing approval policy. Leave Podman images and ordinary chat alone.

## Decisions

- Share dependency seeding at toolkit layer 1. Prefer clones, permit independent copies for dependencies, keep large target directories clone-only. Respect a local repository preference in both entry points.
- In cortex-machines, provide a read-only Git view with private writable metadata for the task branch. Publish with a checked ref update so Git lock files never need a writable shared heads directory. Disable host hooks. Keep the original base for headless reports.
- On Linux expose only selected installed tools and caches read-only. Keep writable build output in the task and retain network isolation. Branch creation is portable; macOS and Windows retain their existing command backends.

## Risks / Trade-offs

Full copies take space. Cached dependencies can be stale. Concurrent branch changes must cause a conflict rather than overwrite another writer.
