## Why

R3.16 (DECISOES F6) names the native agent Cortex. People who use a different agent in one repository currently have to choose it for every new task.

## What Changes

- Let users set or reset a local default from repository actions and preselect it in New task when available.
- Keep explicit task choices and existing tasks independent. Leave project delegation, direct chat sends and model defaults unchanged.

## Capabilities

### Modified Capabilities

- `code/external-agents`: repository defaults and the native runner label.

## Impact

Code webview, local preferences and five translations on Linux, macOS and Windows. No new service or permission.
