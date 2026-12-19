## Why

R3 (Código), following report 08 §5.5 and the 19 December dogfood run: offline commands cannot see linked Git metadata, installed tools or dependencies on another filesystem.

## What Changes

Give headless tasks a named branch, share dependency preparation with the window, and let Linux task commands use Git and installed development tools offline. Network approvals and container images are out of scope.

## Capabilities

### New Capabilities

### Modified Capabilities

- `code/environment`: prepare independent dependencies and expose a restricted build environment.

## Impact

Task shell, headless CLI, project preferences, security notes and tests. No network service or migration.
