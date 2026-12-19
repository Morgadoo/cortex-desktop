## Why

R2.23, owner request of 19 December 2026: several worktrees can run side by side with the same “Cortex” title. The user needs to identify the running build at a glance.

## What Changes

- Show the package version in the main window title and a selectable copy in About Cortex.
- Identify development builds by short commit and mark local changes when Git is available.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `ui/appearance`: identify the running build in the window and About.

## Impact

Tauri build script, main window and webview shell on Linux, macOS and Windows. Auxiliary window titles, update channels and version numbering are out of scope.
