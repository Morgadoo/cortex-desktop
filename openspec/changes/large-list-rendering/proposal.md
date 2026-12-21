## Why

R1.14 addresses rows 9 and 10 of the December 20 performance audit. Opening 200 rows took 179 ms in Activity and 274 ms in Projects; refreshing either page can recreate every row for a single change.

## What Changes

- Reuse unchanged rows across refreshes and index Activity records by ID.
- Preserve ordering, groups, keyboard focus, actions, layout choices and live time labels.
- Measure both pages with the audit data, targeting under 40 ms per 200-row refresh.

## Capabilities

### New Capabilities

- `performance/list-refresh`: incremental updates to Activity and Projects.

### Modified Capabilities

None.

## Impact

Shared webview on Linux, macOS and Windows. No changes to storage, IPC, user-facing text or navigation. Virtual scrolling and other pages are out of scope.
