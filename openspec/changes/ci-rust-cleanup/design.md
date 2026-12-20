## Context

The journey harness removes each temporary home on exit. The Rust job's type exporter removes a temporary export directory. Both jobs run code that can discover programs on PATH. Workbench discovery tries a local CLI and, inside a container, two host bridges.

## Decisions

Prepend failing stand-ins from a fresh runner temporary directory before the Linux test steps. Keep the existing cleanup and exit statuses. No privileged operations or application modules are needed. Windows and macOS compile and lint only.
