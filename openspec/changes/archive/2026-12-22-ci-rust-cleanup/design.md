## Context

The journey harness removes each disposable home on exit. The debug app checks PATH for container CLIs and, inside a container, two host bridges. It has no test-only switch that disables these probes.

## Decisions

Use the journey fixtures' PATH approach. Prepend failing stand-ins for Podman, Docker and both host bridges only to `run.sh ci`. Do not write to `GITHUB_PATH`. Leave the Rust job, cleanup trap and failure artifact step unchanged.
