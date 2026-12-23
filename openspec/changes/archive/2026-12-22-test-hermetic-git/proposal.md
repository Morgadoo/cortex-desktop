## Why

R3.38 follows the 20 December test leak report (Git worktrees and HOME). A plain temporary folder inside a checkout can resolve to the outer repository. Sandbox probes also depend on the contents of the developer's home.

## What Changes

Bound Git discovery and configuration in test processes, exercise nested fixtures and isolate home write probes.

## Capabilities

### New Capabilities

- `test-hermetic-git`: Git fixtures and sandbox probes leave the host untouched.

### Modified Capabilities

None.

## Impact

Rust tests, journey setup and contributor guidance. Production Git policy and cleanup of existing leaks are out of scope.
